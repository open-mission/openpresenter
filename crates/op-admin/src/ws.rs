use axum::{
    Router,
    extract::{
        ConnectInfo, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::HeaderMap,
    response::IntoResponse,
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use op_core::WsMessage;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::{debug, error, info, warn};

use crate::state::AppState;

static NEXT_CONN_ID: AtomicU64 = AtomicU64::new(1);

pub fn create_ws_router(state: AppState) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .with_state(state)
}

#[derive(serde::Deserialize)]
struct WsOptions {
    compact_timer: Option<String>,
}

async fn ws_handler(
    axum::extract::Query(options): axum::extract::Query<WsOptions>,
    State(state): State<AppState>,
    headers: HeaderMap,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    let client_ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_else(|| addr.ip().to_string());

    ws.on_upgrade(move |socket| {
        handle_socket(
            socket,
            state,
            client_ip,
            options.compact_timer.as_deref() == Some("1"),
        )
    })
}

async fn snapshot(state: &AppState) -> [WsMessage; 2] {
    let presentation = state.presentation.read().await.clone();
    let media_items = state.media_items.read().await.clone();
    [
        WsMessage::SyncState {
            presentation,
            media_items,
        },
        WsMessage::ConnectionsUpdated {
            connections: state.get_connections().await,
        },
    ]
}

pub(crate) async fn deliver(
    delivery: AppState,
    compact_timer: bool,
    mut sender: impl futures_util::Sink<Message> + Unpin,
    mut replies: tokio::sync::mpsc::Receiver<()>,
) {
    let mut events = delivery.broadcast_tx.subscribe();
    let mut sync = true;
    loop {
        if sync {
            for msg in snapshot(&delivery).await {
                let Ok(json) = serde_json::to_string(&msg) else {
                    return;
                };
                if sender.send(Message::Text(json.into())).await.is_err() {
                    return;
                }
            }
            sync = false;
        }
        let text = tokio::select! {
            reply = replies.recv() => {
                if reply.is_none() { return; }
                let Ok(json) = serde_json::to_string(&WsMessage::Pong) else { return };
                json.into()
            }
            event = events.recv() => match event {
                Ok(frame) => match frame.text(compact_timer) {
                    Some(text) => text,
                    None => continue,
                },
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    warn!("Cliente atrasado em {skipped} eventos, reenviando estado");
                    events = events.resubscribe();
                    sync = true;
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        };
        if sender.send(Message::Text(text)).await.is_err() {
            return;
        }
    }
}

async fn handle_socket(socket: WebSocket, state: AppState, client_ip: String, compact_timer: bool) {
    let (sender, mut receiver) = socket.split();
    let conn_id = format!("conn-{}", NEXT_CONN_ID.fetch_add(1, Ordering::Relaxed));

    let (pong, replies) = tokio::sync::mpsc::channel::<()>(1);
    let mut send_task = tokio::spawn(deliver(state.clone(), compact_timer, sender, replies));

    let mut client_identity: Option<String> = None;
    let state_for_cleanup = state.clone();
    let conn_id_for_cleanup = conn_id.clone();

    // Loop de leitura de mensagens enviadas pelo cliente
    loop {
        let result = tokio::select! {
            _ = &mut send_task => break,
            result = receiver.next() => match result { Some(result) => result, None => break },
        };
        match result {
            Ok(Message::Text(text)) => {
                debug!("Mensagem WebSocket recebida: {text}");
                match serde_json::from_str::<WsMessage>(&text) {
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
                        let conn_info = state.get_connection_info(&conn_id).await;
                        let details = format!(
                            "Slide {} selecionado na mídia '{}'",
                            slide_index + 1,
                            media_id
                        );
                        state.select_slide(media_id, slide_index).await;
                        state
                            .queue_live_action(
                                "slide_change",
                                "presentation",
                                &details,
                                conn_info.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::SetDisplayMode { mode }) => {
                        let conn_info = state.get_connection_info(&conn_id).await;
                        let mode_label = match mode {
                            op_core::DisplayMode::Live => "Ao Vivo",
                            op_core::DisplayMode::Blackout => "Blackout (Tela Preta)",
                            op_core::DisplayMode::ClearText => "Texto Oculto (Papel de Parede)",
                        };
                        let details = format!("Modo de exibição alterado para {}", mode_label);
                        state.set_display_mode(mode).await;
                        state
                            .queue_live_action(
                                "display_mode_change",
                                "presentation",
                                &details,
                                conn_info.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::StopPresentation) => {
                        let conn_info = state.get_connection_info(&conn_id).await;
                        state.stop_presentation().await;
                        state
                            .queue_live_action(
                                "presentation_stop",
                                "presentation",
                                "Apresentação parada",
                                conn_info.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::SetWallpaper { path, mode }) => {
                        state.set_wallpaper(path, mode).await;
                    }
                    Ok(WsMessage::StartTimer) => {
                        let conn_info = state.get_connection_info(&conn_id).await;
                        state.start_timer().await;
                        state
                            .queue_live_action(
                                "timer_start",
                                "timer",
                                "Cronômetro iniciado",
                                conn_info.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::PauseTimer) => {
                        let conn_info = state.get_connection_info(&conn_id).await;
                        state.pause_timer().await;
                        state
                            .queue_live_action(
                                "timer_pause",
                                "timer",
                                "Cronômetro pausado",
                                conn_info.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::ResetTimer) => {
                        let conn_info = state.get_connection_info(&conn_id).await;
                        state.reset_timer().await;
                        state
                            .queue_live_action(
                                "timer_reset",
                                "timer",
                                "Cronômetro reiniciado",
                                conn_info.as_ref(),
                            )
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
                        let conn_info = state.get_connection_info(&conn_id).await;
                        let category = match item.kind {
                            op_core::MediaKind::Scripture => "bibles",
                            _ => "presentation",
                        };
                        let details = format!(
                            "Apresentação rápida de '{}' (slide {})",
                            item.title,
                            slide_index.unwrap_or(0) + 1
                        );
                        state
                            .quick_present_media_with_slide(item, slide_index.unwrap_or(0))
                            .await;
                        state
                            .queue_live_action(
                                "quick_present_start",
                                category,
                                &details,
                                conn_info.as_ref(),
                            )
                            .await;
                    }
                    Ok(WsMessage::SetStageMessage { message }) => {
                        let conn_info = state.get_connection_info(&conn_id).await;
                        let details = match &message {
                            Some(m) if !m.trim().is_empty() => {
                                format!("Mensagem para o palco definida: '{}'", m)
                            }
                            _ => "Mensagem para o palco removida".to_string(),
                        };
                        state.set_stage_message(message).await;
                        state
                            .queue_live_action(
                                "stage_message_change",
                                "presentation",
                                &details,
                                conn_info.as_ref(),
                            )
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
                        if pong.send(()).await.is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(err) => {
                        warn!("Falha ao deserializar WsMessage: {err} (conteúdo: {text})");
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

    // Limpeza de conexão
    state_for_cleanup
        .remove_connection(&conn_id_for_cleanup)
        .await;
    if let Some(ident) = client_identity {
        info!("Cliente '{ident}' desconectado do WebSocket");
        state_for_cleanup.set_connection(&ident, false).await;
    }
}
