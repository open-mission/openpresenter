use crate::live::LiveCommand;
use axum::{
    Router,
    extract::{
        ConnectInfo, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use op_core::WsMessage;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::{error, info, warn};

use crate::state::AppState;

static NEXT_CONN_ID: AtomicU64 = AtomicU64::new(1);

pub fn create_ws_router(state: AppState) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .with_state(state)
}

async fn ws_handler(
    State(state): State<AppState>,
    axum::Extension(access): axum::Extension<crate::access::Access>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    let client_ip = addr.ip().to_string();
    ws.on_upgrade(move |socket| handle_socket(socket, state, client_ip, access))
}

/// Assina durante a leitura do estado. Nenhuma trava permanece durante o envio.
pub(crate) async fn subscribe_snapshot(
    state: &AppState,
) -> (tokio::sync::broadcast::Receiver<WsMessage>, [WsMessage; 2]) {
    let presentation = state.presentation.read().await;
    let media = state.media_items.read().await;
    let connections = state.connections.read().await;
    (
        state.broadcast_tx.subscribe(),
        [
            WsMessage::SyncState {
                presentation: presentation.clone(),
                media_items: media.clone(),
            },
            WsMessage::ConnectionsUpdated {
                connections: connections.clone(),
            },
        ],
    )
}

async fn send_message(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    message: WsMessage,
) -> bool {
    let Ok(json) = serde_json::to_string(&message) else {
        return false;
    };
    sender.send(Message::Text(json.into())).await.is_ok()
}

async fn handle_socket(
    socket: WebSocket,
    state: AppState,
    client_ip: String,
    access: crate::access::Access,
) {
    let (mut sender, mut receiver) = socket.split();
    let conn_id = format!("conn-{}", NEXT_CONN_ID.fetch_add(1, Ordering::Relaxed));

    let (reply_tx, mut replies) = tokio::sync::mpsc::channel(8);
    let outgoing = state.clone();
    let recipient = access.clone();
    let mut send_task = tokio::spawn(async move {
        let mut expiry = tokio::time::interval(std::time::Duration::from_secs(2));
        'sync: loop {
            let (mut events, initial) = subscribe_snapshot(&outgoing).await;
            for message in initial {
                if !recipient.valid(&outgoing).await {
                    return;
                }
                if recipient.receives(&message) && !send_message(&mut sender, message).await {
                    return;
                }
            }
            loop {
                let message = tokio::select! {
                    _=expiry.tick()=>{if !recipient.valid(&outgoing).await{return;}continue;},
                    reply=replies.recv()=>match reply { Some(message)=>message,None=>return },
                    event=events.recv()=>match event {
                        Ok(message)=>message,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>continue 'sync,
                        Err(tokio::sync::broadcast::error::RecvError::Closed)=>return,
                    }
                };
                if !recipient.valid(&outgoing).await {
                    return;
                }
                if recipient.receives(&message) && !send_message(&mut sender, message).await {
                    return;
                }
            }
        }
    });

    let mut client_identity: Option<String> = None;
    let state_for_cleanup = state.clone();
    let conn_id_for_cleanup = conn_id.clone();

    // 4. Loop de leitura de mensagens enviadas pelo cliente
    while let Some(result) = tokio::select! {
        result=receiver.next()=>result,
        _=&mut send_task=>None,
    } {
        match result {
            Ok(Message::Text(text)) => {
                if !access.valid(&state).await {
                    break;
                }
                match serde_json::from_str::<WsMessage>(&text) {
                    Ok(ref msg) if !access.accepts(msg) => continue,
                    Ok(WsMessage::Identify {
                        client_type,
                        route,
                        instance_id,
                        device_info,
                    }) => {
                        let active_route = route.unwrap_or_else(|| match client_type.as_str() {
                            "public" => "/public".to_string(),
                            "stage" => "/stage".to_string(),
                            "remote" => "/remote".to_string(),
                            "lower-third" | "lower" | "obs" => "/lower-third".to_string(),
                            _ => "/".to_string(),
                        });
                        info!(
                            "Cliente WebSocket identificado como '{client_type}' rota '{active_route}' ip '{client_ip}' aparelho '{:?}'",
                            device_info
                        );
                        state.set_connection(&client_type, true).await;
                        state
                            .add_or_update_connection(
                                &conn_id,
                                &client_ip,
                                &active_route,
                                &client_type,
                                instance_id,
                                device_info,
                            )
                            .await;
                        client_identity = Some(client_type);
                    }
                    Ok(WsMessage::SelectSlide {
                        media_id,
                        slide_index,
                    }) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(
                                LiveCommand::Slide(media_id, slide_index),
                                origin.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::SetDisplayMode { mode }) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(LiveCommand::Mode(mode), origin.as_ref())
                            .await;
                    }
                    Ok(WsMessage::StopPresentation) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state.execute_live(LiveCommand::Stop, origin.as_ref()).await;
                    }
                    Ok(WsMessage::SetWallpaper { path, mode }) => {
                        state.set_wallpaper(path, mode).await;
                    }
                    Ok(WsMessage::StartTimer) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(LiveCommand::StartTimer, origin.as_ref())
                            .await;
                    }
                    Ok(WsMessage::PauseTimer) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(LiveCommand::PauseTimer, origin.as_ref())
                            .await;
                    }
                    Ok(WsMessage::ResetTimer) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(LiveCommand::ResetTimer, origin.as_ref())
                            .await;
                    }
                    Ok(WsMessage::SetTimer {
                        duration_seconds,
                        label,
                        allow_overtime,
                    }) => {
                        state
                            .set_timer(duration_seconds, label, allow_overtime)
                            .await;
                    }
                    Ok(WsMessage::SetTimerOvertime { allow_overtime }) => {
                        state.set_timer_overtime(allow_overtime).await;
                    }
                    Ok(WsMessage::QuickPresentMedia { item, slide_index }) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(
                                LiveCommand::Quick(item, slide_index.unwrap_or(0)),
                                origin.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::SetStageMessage { message }) => {
                        let origin = state.get_connection_info(&conn_id).await;
                        state
                            .execute_live(LiveCommand::Stage(message), origin.as_ref())
                            .await;
                    }
                    Ok(WsMessage::UpdateAudioPlayback {
                        is_playing,
                        current_time_seconds,
                        duration_seconds,
                        title,
                        artist_or_ref,
                    }) => {
                        state
                            .update_audio_playback(
                                is_playing,
                                current_time_seconds,
                                duration_seconds,
                                title,
                                artist_or_ref,
                            )
                            .await;
                    }
                    Ok(WsMessage::ClearAudioPlayback) => {
                        state.clear_audio_playback().await;
                    }
                    Ok(WsMessage::ControlAudioPlayback {
                        action,
                        url,
                        title,
                        artist_or_ref,
                        seek_seconds,
                    }) => {
                        let _ = state.broadcast_tx.send(WsMessage::ControlAudioPlayback {
                            action,
                            url,
                            title,
                            artist_or_ref,
                            seek_seconds,
                        });
                    }
                    Ok(WsMessage::ReloadClients { target }) => {
                        let _ = state.broadcast_tx.send(WsMessage::ReloadClients { target });
                    }
                    Ok(WsMessage::Ping) => {
                        if reply_tx.send(WsMessage::Pong).await.is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(err) => {
                        warn!("Falha ao deserializar WsMessage: {err}");
                    }
                }
            }
            Ok(Message::Close(_)) => {
                break;
            }
            Ok(Message::Ping(_data)) => {
                // Axum responde pong automaticamente
            }
            Ok(Message::Pong(_)) => {}
            Ok(Message::Binary(_)) => {}
            Err(err) => {
                error!("Erro na conexão WebSocket: {err}");
                break;
            }
        }
    }

    // Cancelar tarefa de envio
    send_task.abort();

    // 5. Limpeza de conexão
    state_for_cleanup
        .remove_connection(&conn_id_for_cleanup)
        .await;
    if let Some(ident) = client_identity {
        info!("Cliente '{ident}' desconectado do WebSocket");
        state_for_cleanup.set_connection(&ident, false).await;
    }
}
