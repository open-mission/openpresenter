//! Binário principal do servidor OpenPresenter (Rust + Axum).

mod api_docs;
mod api_error;
pub mod backup;
mod live;
pub mod metrics;
mod online_lyrics;
pub mod process;
mod routes;
mod session;
mod state;
mod static_files;
#[cfg(feature = "tray")]
mod tray;
mod updater;
mod ws;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{Router, extract::DefaultBodyLimit};
#[cfg(feature = "tray")]
use muda::MenuEvent;
use op_core::OutputsConfig;
#[cfg(feature = "tray")]
use tao::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoopBuilder},
};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::{info, warn};
#[cfg(feature = "tray")]
use tray_icon::TrayIconEvent;

#[cfg(feature = "tray")]
use crate::tray::{init_tray, prompt_change_port, show_native_alert};
use crate::{
    routes::{cors_header_middleware, create_routes},
    session::load_session,
    state::AppState,
    static_files::static_fallback_handler,
    ws::create_ws_router,
};

#[cfg(feature = "tray")]
#[derive(Debug)]
enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut sigterm = match signal(SignalKind::terminate()) {
            Ok(s) => Some(s),
            Err(e) => {
                warn!("Não foi possível registrar handler de SIGTERM: {}", e);
                None
            }
        };

        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                info!("Sinal de interrupção (Ctrl+C / SIGINT) recebido. Encerrando servidor.");
            }
            _ = async {
                if let Some(ref mut s) = sigterm {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {
                info!("Sinal de terminação (SIGTERM) recebido. Encerrando servidor de forma graciosa.");
            }
        }
    }

    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        info!("Sinal de interrupção recebido. Encerrando servidor.");
    }
}

fn resolve_server_port(db_opt: Option<&Arc<tokio::sync::Mutex<op_db::Database>>>) -> u16 {
    // 1. Variável de ambiente PORT
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        // 2. Configuração salva no banco SQLite
        .or_else(|| {
            db_opt.and_then(|db_mutex| {
                db_mutex
                    .try_lock()
                    .ok()?
                    .get_setting("server_port")
                    .ok()?
                    .and_then(|s| s.parse::<u16>().ok())
            })
        })
        // 3. Porta padrão exclusiva para evitar conflitos (18080)
        .unwrap_or(18080)
}

fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .merge(create_routes(state.clone()))
        .merge(create_ws_router(state))
        .fallback(static_fallback_handler)
        .layer(axum::middleware::from_fn(cors_header_middleware))
        .layer(cors)
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
}

fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    setup_macos_app_icon();

    // Inicializa logs estruturados
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "open_presenter=info,tower_http=info".into()),
        )
        .init();

    info!("Iniciando {} v{}", op_core::APP_NAME, op_core::VERSION);

    // Inicializa runtime Tokio multithread e entra no seu contexto
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?,
    );
    let _guard = rt.enter();

    // Carrega a sessão e a conexão SQLite
    let session = load_session();
    let outputs = if let Some(ref db) = session.db {
        db.load_outputs().unwrap_or_default()
    } else {
        OutputsConfig::default()
    };

    let state = AppState::new(session.view, outputs, session.db)?;
    let db_ref = state.db.clone();
    let port = resolve_server_port(db_ref.as_ref());
    #[cfg(feature = "tray")]
    let args: Vec<String> = std::env::args().collect();
    #[cfg(feature = "tray")]
    let is_headless = args.iter().any(|a| a == "--headless" || a == "-h")
        || std::env::var("OPENPRESENTER_HEADLESS").is_ok();

    // Inicia o servidor Axum em background no runtime Tokio
    let state_for_server = state.clone();
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    let server_rt = rt.clone();
    server_rt.spawn(async move {
        let app = build_router(state_for_server);

        let host_ip: std::net::IpAddr = std::env::var("HOST")
            .ok()
            .and_then(|h| h.parse().ok())
            .unwrap_or_else(|| std::net::IpAddr::V4(std::net::Ipv4Addr::new(0, 0, 0, 0)));
        let addr = SocketAddr::new(host_ip, port);
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                let local_ip = routes::get_local_ip();
                let display_host = if local_ip != "127.0.0.1" {
                    local_ip.as_str()
                } else {
                    "localhost"
                };

                println!(
                    "\n╔═════════════════════════════════════════════════════════════════════╗"
                );
                println!(
                    "║       OpenPresenter Minimal v{:<5} — Servidor Web Ativo             ║",
                    op_core::VERSION
                );
                println!("╠═════════════════════════════════════════════════════════════════════╣");
                println!(
                    "║  • {:<16} {:<45} ║",
                    "Acesso Local:",
                    format!("http://localhost:{port}")
                );
                if local_ip != "127.0.0.1" {
                    println!(
                        "║  • {:<16} {:<45} ║",
                        "Rede Local (LAN):",
                        format!("http://{local_ip}:{port}")
                    );
                }
                println!("╠─────────────────────────────────────────────────────────────────────╣");
                println!(
                    "║  • {:<16} {:<45} ║",
                    "Painel Admin:",
                    format!("http://{display_host}:{port}")
                );
                println!(
                    "║  • {:<16} {:<45} ║",
                    "Tela Pública:",
                    format!("http://{display_host}:{port}/public")
                );
                println!(
                    "║  • {:<16} {:<45} ║",
                    "Tela do Palco:",
                    format!("http://{display_host}:{port}/stage")
                );
                println!(
                    "║  • {:<16} {:<45} ║",
                    "Controle Remoto:",
                    format!("http://{display_host}:{port}/remote")
                );
                println!(
                    "║  • {:<16} {:<45} ║",
                    "Lower Third OBS:",
                    format!("http://{display_host}:{port}/lower-third")
                );
                println!(
                    "║  • {:<16} {:<45} ║",
                    "WebSocket:",
                    format!("ws://{display_host}:{port}/ws")
                );
                println!(
                    "╚═════════════════════════════════════════════════════════════════════╝\n"
                );

                let _ = axum::serve(
                    listener,
                    app.into_make_service_with_connect_info::<SocketAddr>(),
                )
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.await;
                })
                .await;
            }
            Err(e) => {
                eprintln!("Erro ao vincular listener na porta {}: {}", port, e);
            }
        }
    });

    #[cfg(feature = "tray")]
    {
        if is_headless {
            info!("Modo headless ativo. Pressione Ctrl+C para encerrar.");
            rt.block_on(wait_for_shutdown_signal());
            let _ = shutdown_tx.send(());
            rt.block_on(state.flush_audit());
            return Ok(());
        }

        // Modo Desktop com System Tray (Menu Bar / Bandeja do Sistema)
        let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

        let proxy_tray = event_loop.create_proxy();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = proxy_tray.send_event(UserEvent::Tray(event));
        }));

        let proxy_menu = event_loop.create_proxy();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = proxy_menu.send_event(UserEvent::Menu(event));
        }));

        let mut tray_holder = None;
        let mut opened_browser_on_start = false;
        let mut shutdown_tx_opt = Some(shutdown_tx);

        event_loop.run(move |event, _, control_flow| {
            *control_flow = ControlFlow::Wait;

            match event {
                Event::NewEvents(StartCause::Init) => {
                    match init_tray(port) {
                        Ok(state) => {
                            tray_holder = Some(state);
                            info!("System Tray inicializado com sucesso.");
                        }
                        Err(e) => {
                            warn!("Não foi possível inicializar o System Tray: {}", e);
                        }
                    }

                    if !opened_browser_on_start {
                        opened_browser_on_start = true;
                        let url = format!("http://localhost:{}", port);
                        let _ = open::that(&url);
                    }
                }

                Event::UserEvent(UserEvent::Menu(menu_event)) => {
                    if let Some(ref tray_st) = tray_holder {
                        let ids = &tray_st.menu_ids;

                        if menu_event.id == ids.open_admin {
                            let _ = open::that(format!("http://localhost:{}", port));
                        } else if menu_event.id == ids.open_public {
                            let _ = open::that(format!("http://localhost:{}/public", port));
                        } else if menu_event.id == ids.open_stage {
                            let _ = open::that(format!("http://localhost:{}/stage", port));
                        } else if menu_event.id == ids.open_remote {
                            let _ = open::that(format!("http://localhost:{}/remote", port));
                        } else if menu_event.id == ids.open_lower_third {
                            let _ = open::that(format!("http://localhost:{}/lower-third", port));
                        } else if menu_event.id == ids.change_port {
                            if let Some(new_p) = prompt_change_port(port).filter(|&p| p != port) {
                                if let Some(db) = db_ref.as_ref().and_then(|m| m.try_lock().ok()) {
                                    let _ = db.set_setting("server_port", &new_p.to_string());
                                }
                                show_native_alert(
                                    "Porta Configurada",
                                    &format!(
                                        "A porta {} foi salva com sucesso. Reinicie o OpenPresenter para aplicar a nova porta.",
                                        new_p
                                    ),
                                );
                            }
                        } else if menu_event.id == ids.restart {
                            info!("Reiniciando OpenPresenter via menu do System Tray.");
                            if let Err(e) = tray::restart_application() {
                                warn!("Falha ao spawnar novo processo para reinicialização: {}", e);
                            }
                            if let Some(tx) = shutdown_tx_opt.take() {
                                let _ = tx.send(());
                                rt.block_on(state.flush_audit());
                            }
                            *control_flow = ControlFlow::Exit;
                        } else if menu_event.id == ids.quit {
                            info!("Encerrando OpenPresenter via menu do System Tray.");
                            if let Some(tx) = shutdown_tx_opt.take() {
                                let _ = tx.send(());
                                rt.block_on(state.flush_audit());
                            }
                            *control_flow = ControlFlow::Exit;
                        }
                    }
                }

                Event::UserEvent(UserEvent::Tray(_tray_event)) => {
                    // Eventos de interação ou foco no ícone da bandeja não reabrem o navegador;
                    // a abertura sob demanda é feita pelo menu do tray ("Abrir Painel de Controle")
                    // ou automaticamente apenas uma única vez na inicialização da aplicação.
                }

                _ => {}
            }
        });
    }

    #[cfg(not(feature = "tray"))]
    {
        info!(
            "OpenPresenter em modo servidor headless puro (sem System Tray). Pressione Ctrl+C para encerrar."
        );
        rt.block_on(wait_for_shutdown_signal());
        let _ = shutdown_tx.send(());
        rt.block_on(state.flush_audit());
        Ok(())
    }
}

/// No macOS, atribui o ícone oficial da marca do OpenPresenter ao arquivo executável
/// no Finder e define o ícone de exibição no Dock / Cocoa do sistema operacional.
#[cfg(target_os = "macos")]
fn setup_macos_app_icon() {
    std::thread::spawn(|| {
        const ICON_BYTES: &[u8] =
            include_bytes!("../../../assets/branding/open-presenter-app-icon-256.png");
        let temp_icon = std::env::temp_dir().join("open-presenter-app-icon.png");
        if let (Ok(()), Ok(exe_path)) = (
            std::fs::write(&temp_icon, ICON_BYTES),
            std::env::current_exe(),
        ) {
            let script = format!(
                "use framework \"Cocoa\"\n\
                 set img to (current application's NSImage's alloc()'s initWithContentsOfFile:\"{}\")\n\
                 if img is not missing value then\n\
                     (current application's NSWorkspace's sharedWorkspace()'s setIcon:img forFile:\"{}\" options:0)\n\
                     (current application's NSApp's setApplicationIconImage:img)\n\
                 end if",
                temp_icon.to_string_lossy(),
                exe_path.to_string_lossy()
            );
            let _ = std::process::Command::new("osascript")
                .arg("-e")
                .arg(script)
                .output();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    fn mock_state() -> AppState {
        let dummy_view = session::SessionView {
            app_version: op_core::VERSION.into(),
            tagline: "Projeção".into(),
            stack: "Rust + Axum".into(),
            db_path: ":memory:".into(),
            media_path: "/dummy/media".into(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 5,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        AppState::new(dummy_view, OutputsConfig::default(), None).unwrap()
    }

    #[tokio::test]
    async fn startup_preserves_existing_setlists_and_rejects_broken_items() {
        let mut view = mock_state().session.clone();
        view.is_first_run = false;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let db = op_db::Database::open(&path).unwrap();
        let state = AppState::new(view.clone(), OutputsConfig::default(), Some(db)).unwrap();
        assert!(state.media_items.read().await.is_empty());
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute("UPDATE setlists SET id='old',is_active=0", [])
            .unwrap();
        let open = || {
            AppState::new(
                view.clone(),
                OutputsConfig::default(),
                Some(op_db::Database::open(&path).unwrap()),
            )
        };
        assert_eq!(
            open()
                .unwrap()
                .presentation
                .read()
                .await
                .active_setlist_id
                .as_deref(),
            Some("old")
        );
        conn.execute("UPDATE setlists SET items_json='['", [])
            .unwrap();
        assert!(open().is_err());
        let rows: (i64, String) = conn
            .query_row("SELECT COUNT(*),items_json FROM setlists", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(rows, (1, "[".into()));
    }

    #[tokio::test]
    async fn failed_setlist_write_does_not_publish_or_change_items() {
        let (state, _dir) = mock_state_with_db();
        let before = state.media_items.read().await.clone();
        let mut events = state.broadcast_tx.subscribe();
        let conn = rusqlite::Connection::open(&state.session.db_path).unwrap();
        conn.execute_batch("CREATE TRIGGER reject_write BEFORE UPDATE ON setlists BEGIN SELECT RAISE(ABORT,'rejected'); END;").unwrap();
        assert!(state.clear_active_setlist_items().await.is_err());
        assert_eq!(*state.media_items.read().await, before);
        assert_eq!(
            state.active_setlist.read().await.as_ref().unwrap().items,
            before
        );
        assert!(matches!(
            events.try_recv(),
            Err(tokio::sync::broadcast::error::TryRecvError::Empty)
        ));
    }

    #[tokio::test]
    async fn switching_before_queued_edit_protects_successor() {
        let (state, _dir) = mock_state_with_db();
        let mut next = state.active_setlist.read().await.clone().unwrap();
        next.id = "next".into();
        next.is_active = false;
        state.save_setlist(next.clone()).await.unwrap();
        let guard = state.db.as_ref().unwrap().lock().await;
        let (switch, edit, ()) = tokio::join!(biased;
            state.switch_active_setlist("next"),
            state.clear_active_setlist_items(),
            async {drop(guard)}
        );
        assert_eq!(switch.unwrap().id, "next");
        assert!(matches!(edit, Err(state::SetlistError::Conflict)));
        assert_eq!(*state.media_items.read().await, next.items);
        let reopened = op_db::Database::open(std::path::Path::new(&state.session.db_path)).unwrap();
        assert_eq!(
            reopened.get_active_setlist().unwrap().unwrap().items,
            next.items
        );
    }

    #[tokio::test]
    async fn setlist_router_protects_last_and_selects_successor() {
        let (state, _dir) = mock_state_with_db();
        let app = build_router(state.clone());
        let request = |method: &str, path: &str| {
            app.clone().oneshot(
                axum::http::Request::builder()
                    .method(method)
                    .uri(path)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
        };
        assert_eq!(
            request("POST", "/api/setlists/missing/active")
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        let path = "/api/setlists/setlist-default";
        assert_eq!(
            request("DELETE", path).await.unwrap().status(),
            StatusCode::CONFLICT
        );
        let mut other = state.active_setlist.read().await.clone().unwrap();
        other.id = "other".into();
        other.is_active = false;
        state.save_setlist(other).await.unwrap();
        assert_eq!(
            request("DELETE", path).await.unwrap().status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            state.presentation.read().await.active_setlist_id.as_deref(),
            Some("other")
        );
        assert_eq!(
            request("DELETE", path).await.unwrap().status(),
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn setlist_api_distinguishes_unavailable_empty_and_corrupt() {
        async fn list(state: AppState) -> (StatusCode, serde_json::Value) {
            let res = build_router(state)
                .oneshot(
                    axum::http::Request::builder()
                        .uri("/api/setlists")
                        .body(axum::body::Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), 65536).await.unwrap();
            (status, serde_json::from_slice(&bytes).unwrap())
        }
        let (status, error) = list(mock_state()).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(error["code"], "database_unavailable");
        let (state, _dir) = mock_state_with_db();
        let conn = rusqlite::Connection::open(&state.session.db_path).unwrap();
        conn.execute("UPDATE setlists SET items_json='private-data'", [])
            .unwrap();
        let (status, error) = list(state.clone()).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(error["code"], "setlist_read_failed");
        assert!(error["request_id"].is_u64());
        assert!(!error.to_string().contains("private-data"));
        assert!(!error.to_string().contains(&state.session.db_path));
        conn.execute("DELETE FROM setlists", []).unwrap();
        assert_eq!(list(state).await, (StatusCode::OK, serde_json::json!([])));
    }

    #[tokio::test]
    async fn status_endpoint_returns_json() {
        let state = mock_state();
        let app = build_router(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/status")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn media_endpoint_returns_sample_media() {
        let state = mock_state();
        let app = create_routes(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/media")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn live_slide_selection_and_blackout_work() {
        let state = mock_state();
        let app = create_routes(state.clone());

        // Dispara slide
        let payload = serde_json::to_string(&routes::SelectSlideRequest {
            media_id: "song-1".into(),
            slide_index: 1,
        })
        .unwrap();

        let response = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/presentation/live")
                    .body(axum::body::Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let pres = state.presentation.read().await;
        assert_eq!(pres.active_media_id, Some("song-1".into()));
        assert_eq!(pres.active_slide_index, Some(1));
        assert_eq!(pres.display_mode, op_core::DisplayMode::Live);
        drop(pres);

        // Alterna blackout
        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/presentation/blackout")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let pres = state.presentation.read().await;
        assert_eq!(pres.display_mode, op_core::DisplayMode::Blackout);
    }

    #[tokio::test]
    async fn websocket_snapshot_recovers_after_lag_and_keeps_next_event() {
        use op_core::WsMessage;
        let state = mock_state();
        let (mut slow, _) = ws::subscribe_snapshot(&state).await;
        for _ in 0..300 {
            state.broadcast_tx.send(WsMessage::Ping).unwrap();
        }
        state.select_slide("song-1".into(), 1).await;
        assert!(matches!(
            slow.recv().await,
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_))
        ));
        let (mut events, [snapshot, _]) = ws::subscribe_snapshot(&state).await;
        state.stop_presentation().await;
        assert!(
            matches!(snapshot,WsMessage::SyncState{presentation,..} if presentation.active_slide_index==Some(1))
        );
        assert!(
            matches!(events.recv().await,Ok(WsMessage::StateUpdated{presentation}) if presentation.active_media_id.is_none())
        );
    }

    #[tokio::test]
    async fn production_router_upgrades_websocket() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = build_router(mock_state());
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let response = reqwest::Client::new()
            .get(format!("http://{addr}/ws"))
            .header("connection", "Upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
            .unwrap();
        server.abort();
        assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
    }

    #[tokio::test]
    async fn fallback_serves_spa_routes() {
        let resp = build_router(mock_state())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/public")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .map(|v| v.to_str().unwrap()),
            Some("*")
        );
    }

    #[tokio::test]
    async fn test_cors_headers_on_static_and_media_routes() {
        // A rota /media resolve o diretório de dados global; serializa com os
        // testes que alteram OPENPRESENTER_DATA_DIR e fixa um diretório próprio.
        let _env_guard = ENV_LOCK.lock().await;
        let (state, dir) = mock_state_with_db();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }
        let app = create_routes(state.clone());

        // 1. Testa rota de mídia /media/dark-ambient.svg sem header Origin (ex: curl -I)
        let media_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/media/dark-ambient.svg")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(media_resp.status(), StatusCode::OK);
        assert_eq!(
            media_resp
                .headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .map(|v| v.to_str().unwrap()),
            Some("*")
        );

        // 2. Testa rota de status da API com header CORS
        let status_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/status")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(status_resp.status(), StatusCode::OK);
        assert_eq!(
            status_resp
                .headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .map(|v| v.to_str().unwrap()),
            Some("*")
        );

        // 3. Testa static_fallback_handler servindo assets estáticos e rotas SPA com cabeçalhos CORS
        let asset_uri: axum::http::Uri = "/assets/sample.css".parse().unwrap();
        let asset_resp = static_fallback_handler(asset_uri).await;
        assert_eq!(
            asset_resp
                .headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .map(|v| v.to_str().unwrap()),
            Some("*")
        );
        assert_eq!(
            asset_resp
                .headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_METHODS)
                .map(|v| v.to_str().unwrap()),
            Some("GET, HEAD, OPTIONS")
        );

        // 4. Testa rota com query string ?view=public
        let view_uri: axum::http::Uri = "/?view=public".parse().unwrap();
        let view_resp = static_fallback_handler(view_uri).await;
        assert_eq!(view_resp.status(), StatusCode::OK);
        assert_eq!(
            view_resp
                .headers()
                .get(axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .map(|v| v.to_str().unwrap()),
            Some("*")
        );
    }

    #[tokio::test]
    async fn live_http_commands_apply_in_order_without_waiting_for_writes() {
        let (state, _dir) = mock_state_with_db();
        let app = build_router(state.clone());
        let db = state.db.as_ref().unwrap();
        let guard = db.lock().await;
        let mut events = state.broadcast_tx.subscribe();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            for (path, payload) in [
                ("live", r#"{"media_id":"song-1","slide_index":1}"#),
                ("wallpaper", r#"{"path":"test.svg","mode":"contain"}"#),
                ("stop", ""),
            ] {
                let response = app
                    .clone()
                    .oneshot(
                        axum::http::Request::builder()
                            .method("POST")
                            .uri(format!("/api/presentation/{path}"))
                            .header("content-type", "application/json")
                            .body(axum::body::Body::from(payload))
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::OK);
                assert!(matches!(
                    events.recv().await.unwrap(),
                    op_core::WsMessage::StateUpdated { .. }
                ));
            }
        })
        .await
        .unwrap();
        assert!(state.presentation.read().await.active_media_id.is_none());
        drop(guard);
        state.flush_audit().await;
        assert_eq!(
            db.lock()
                .await
                .get_setting("lyrics_background_path")
                .unwrap()
                .as_deref(),
            Some("test.svg")
        );
        let logs = state.get_action_logs(10, 0, Some("presentation")).await;
        assert_eq!(
            logs.iter()
                .map(|log| log.action.as_str())
                .collect::<Vec<_>>(),
            ["presentation_stop", "slide_change"]
        );
    }

    #[tokio::test]
    async fn live_audit_does_not_wait_for_sqlite() {
        let (state, _dir) = mock_state_with_db();
        let guard = state.db.as_ref().unwrap().lock().await;
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            for action in ["slide_change", "display_mode_change"] {
                state
                    .queue_live_action(action, "presentation", "", None)
                    .await;
            }
        })
        .await
        .unwrap();
        drop(guard);
        state.flush_audit().await;
        let logs = state.get_action_logs(2, 0, Some("presentation")).await;
        assert_eq!(logs[0].action, "display_mode_change");
        assert_eq!(logs[1].action, "slide_change");
    }

    fn mock_state_with_db() -> (AppState, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let db = op_db::Database::open(&db_path).unwrap();
        let _ = db
            .begin_session(op_core::VERSION, chrono::Utc::now())
            .unwrap();

        let dummy_view = session::SessionView {
            app_version: op_core::VERSION.into(),
            tagline: "Projeção".into(),
            stack: "Rust + Axum".into(),
            db_path: db_path.display().to_string(),
            media_path: dir.path().join("media").display().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 5,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        (
            AppState::new(dummy_view, OutputsConfig::default(), Some(db)).unwrap(),
            dir,
        )
    }

    #[tokio::test]
    async fn save_song_and_search_endpoints_work() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state.clone());

        let song = op_core::Song {
            id: "song-test-1".into(),
            title: "Manso e Suave".into(),
            artist: "Will Thompson".into(),
            album: None,
            composer: None,
            song_key: Some("Ab".into()),
            bpm: Some(72),
            sections: vec![],
            lyrics_raw: "## Verso 1\nManso e suave Jesus tá chamando\n\n## Refrão\nVem já, vem já"
                .into(),
            tags: vec!["Hinos".into()],
            audio_url: None,
        };

        let payload = serde_json::to_string(&routes::SaveSongPayload {
            song: song.clone(),
            add_to_setlist: true,
        })
        .unwrap();

        let save_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/songs")
                    .body(axum::body::Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(save_resp.status(), StatusCode::CREATED);

        // Verifica se foi adicionado ao setlist
        let items = state.media_items.read().await;
        assert!(items.iter().any(|m| m.id == "song-test-1"));
        drop(items);

        // Busca via FTS5
        let search_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/songs?q=suave")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(search_resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(search_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let results: Vec<op_core::SongSummary> = serde_json::from_slice(&body).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Manso e Suave");
        assert_eq!(results[0].tags, vec!["Hinos"]);

        // Busca por tag
        let tag_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/songs?tag=Hinos")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tag_resp.status(), StatusCode::OK);
        let tag_body = axum::body::to_bytes(tag_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let tag_results: Vec<op_core::SongSummary> = serde_json::from_slice(&tag_body).unwrap();
        assert_eq!(tag_results.len(), 1);

        // Busca com limite
        let limit_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/songs?limit=1")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(limit_resp.status(), StatusCode::OK);
        let limit_body = axum::body::to_bytes(limit_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let limit_results: Vec<op_core::SongSummary> = serde_json::from_slice(&limit_body).unwrap();
        assert_eq!(limit_results.len(), 1);

        // Lista tags
        let tags_list_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/songs/tags")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tags_list_resp.status(), StatusCode::OK);
        let tags_body = axum::body::to_bytes(tags_list_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let all_tags: Vec<String> = serde_json::from_slice(&tags_body).unwrap();
        assert_eq!(all_tags, vec!["Hinos"]);

        // Exclui música via DELETE /api/songs/{id}
        let delete_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/songs/song-test-1")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete_resp.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn song_import_and_harpa_installation_endpoints_work() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state);

        // 1. Testa importação de música via texto/markdown
        let text_content = "# Graça Sublime\nArtist: Chris Tomlin\nTom: G\nTags: Louvor, Adoração\n\nGraça sublime, quão doce o som\nQue salvou um pecador como eu\n\nEu cego estava, mas agora vejo\nPerdido fui, mas me achou";
        let import_payload = serde_json::json!({
            "content": text_content,
            "filename": "graca.md",
            "lines_per_slide": 2
        });

        let import_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/songs/import")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&import_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(import_resp.status(), StatusCode::OK);
        let import_body = axum::body::to_bytes(import_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let import_data: serde_json::Value = serde_json::from_slice(&import_body).unwrap();
        assert_eq!(import_data["success"], true);
        assert_eq!(import_data["imported_count"], 1);

        // 2. Testa instalação da Harpa Cristã (usa assets/songs/harpa-crista.json se presente)
        let harpa_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/songs/harpa/install")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(harpa_resp.status(), StatusCode::OK);
        let harpa_body = axum::body::to_bytes(harpa_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let harpa_data: serde_json::Value = serde_json::from_slice(&harpa_body).unwrap();
        assert_eq!(harpa_data["success"], true);
        assert!(harpa_data["installed_count"].as_u64().unwrap() >= 540);
    }

    #[tokio::test]
    async fn system_paths_and_media_folders_work() {
        let _env_guard = ENV_LOCK.lock().await;
        let data_dir = tempfile::tempdir().unwrap();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", data_dir.path());
        }
        let (state, dir) = mock_state_with_db();
        let app = create_routes(state.clone());

        // Testa GET /api/system/paths
        let paths_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/system/paths")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(paths_resp.status(), StatusCode::OK);

        // Testa GET /api/media/folders
        let folders_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/folders")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(folders_resp.status(), StatusCode::OK);

        // Testa POST /api/media/folders com diretório do tempdir
        let sample_dir = dir.path().join("imagens-culto");
        let sub_dir = sample_dir.join("avisos");
        std::fs::create_dir_all(&sub_dir).unwrap();
        std::fs::write(sub_dir.join("slide1.png"), b"fake-png-data").unwrap();

        let post_folder_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/media/folders")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "name": "Culto Teste",
                            "path": sample_dir.display().to_string(),
                            "kind": "images"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post_folder_resp.status(), StatusCode::OK);

        // Verifica se sub-pastas e imagens aninhadas são descobertas
        let folders_list_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/folders")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let folders_bytes = axum::body::to_bytes(folders_list_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let folders_json: Vec<op_core::MediaFolder> =
            serde_json::from_slice(&folders_bytes).unwrap();
        assert_eq!(folders_json.len(), 1);
        assert_eq!(folders_json[0].subfolders.len(), 1);
        assert_eq!(folders_json[0].subfolders[0].name, "avisos");
        assert_eq!(folders_json[0].subfolders[0].count, 1);

        // Testa GET /api/media/images com imagem na sub-pasta
        let images_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/images")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(images_resp.status(), StatusCode::OK);
        let img_bytes = axum::body::to_bytes(images_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let img_json: serde_json::Value = serde_json::from_slice(&img_bytes).unwrap();
        let arr = img_json.as_array().unwrap();
        let found = arr.iter().find(|i| i["name"] == "slide1.png");
        assert!(found.is_some());
        assert_eq!(found.unwrap()["subfolder"], "avisos");

        // Testa POST /api/system/open-path com caminho inexistente (retorna 404)
        let open_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/system/open-path")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "path": "/caminho/completamente/invalido/para/teste"
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(open_resp.status(), StatusCode::NOT_FOUND);

        // Testa POST /api/system/open-path com caminho existente
        let open_valid_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/system/open-path")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&serde_json::json!({
                            "path": sample_dir.display().to_string()
                        }))
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(open_valid_resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_create_media_directory_and_app_subfolders() {
        let _env_guard = ENV_LOCK.lock().await;
        let data_dir = tempfile::tempdir().unwrap();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", data_dir.path());
        }
        let state = mock_state();
        let app = create_routes(state.clone());

        // 1. Cria subpasta na Pasta do App de imagens
        let payload = serde_json::json!({
            "kind": "images",
            "folder_id": "app",
            "name": "Cultos Especiais"
        });
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/media/folders/create-dir")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 2. Cria sub-subpasta dentro de "Cultos Especiais"
        let sub_payload = serde_json::json!({
            "kind": "images",
            "folder_id": "app",
            "parent_subfolder": "Cultos Especiais",
            "name": "Manha"
        });
        let sub_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/media/folders/create-dir")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&sub_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sub_resp.status(), StatusCode::OK);

        // 3. Consulta subpastas do app (deve listar mesmo estando vazias)
        let list_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/app-subfolders?kind=images")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_resp.status(), StatusCode::OK);
        let list_bytes = axum::body::to_bytes(list_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let list_json: Vec<op_core::MediaSubfolder> = serde_json::from_slice(&list_bytes).unwrap();
        assert!(list_json.iter().any(|s| s.name == "Cultos Especiais"));
        assert!(list_json.iter().any(|s| s.name == "Manha"));

        // 4. Faz upload de imagem dentro da subpasta "Cultos Especiais/Manha"
        let upload_payload = serde_json::json!({
            "filename": "banner.png",
            "content_base64": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
            "folder_id": "app",
            "subfolder": "Cultos Especiais/Manha"
        });
        let upload_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/media/images/upload")
                    .body(axum::body::Body::from(
                        serde_json::to_string(&upload_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upload_resp.status(), StatusCode::OK);

        // 5. Verifica se a imagem aparece com subfolder correto
        let images_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/images")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let images_bytes = axum::body::to_bytes(images_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let images_json: Vec<routes::ImageMediaItem> =
            serde_json::from_slice(&images_bytes).unwrap();
        let uploaded = images_json
            .iter()
            .find(|i| i.name == "banner.png")
            .expect("banner.png encontrado");
        assert_eq!(
            uploaded.subfolder.as_deref(),
            Some("Cultos Especiais/Manha")
        );
    }

    #[tokio::test]
    async fn stop_presentation_and_set_wallpaper_work() {
        let state = mock_state();
        let app = create_routes(state.clone());

        // Inicia slide
        let payload = serde_json::to_string(&routes::SelectSlideRequest {
            media_id: "song-1".into(),
            slide_index: 0,
        })
        .unwrap();

        let _ = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/presentation/live")
                    .body(axum::body::Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(
            state.presentation.read().await.active_media_id,
            Some("song-1".into())
        );

        // Altera wallpaper
        let wall_payload = serde_json::to_string(&serde_json::json!({
            "path": "linear-gradient(135deg, #1e1b4b, #0f172a)",
            "mode": "cover"
        }))
        .unwrap();

        let wall_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/presentation/wallpaper")
                    .body(axum::body::Body::from(wall_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wall_resp.status(), StatusCode::OK);
        assert_eq!(
            state.presentation.read().await.wallpaper_path,
            Some("linear-gradient(135deg, #1e1b4b, #0f172a)".into())
        );

        // Para a apresentação
        let stop_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/presentation/stop")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stop_resp.status(), StatusCode::OK);

        let pres = state.presentation.read().await;
        assert_eq!(pres.active_media_id, None);
        assert_eq!(pres.active_slide_index, None);
        // Ao parar, o wallpaper deve retornar para o setlist_wallpaper_path (repouso)
        assert_eq!(pres.wallpaper_path, pres.setlist_wallpaper_path);
        assert!(!pres.timer.running);
    }

    #[tokio::test]
    async fn test_timer_presentation_reset_and_stop_behavior() {
        let (state, _dir) = mock_state_with_db();
        let mut slide = op_core::Slide::new("s1", "Timer 3m", "180");
        slide.lower_content = Some("O culto começará em instantes".into());
        let timer_item = op_core::MediaItem {
            id: "timer-culto".into(),
            title: "Contagem Regressiva".into(),
            artist_or_ref: None,
            kind: op_core::MediaKind::Timer,
            slides: vec![slide],
            align_v: None,
            align_h: None,
            lower_image_url: None,
            audio_url: None,
        };
        state.add_media_item(timer_item).await.unwrap();

        // 1. Ao selecionar/apresentar o timer, inicia contagem, reseta tempo e define a mensagem de palco
        state.select_slide("timer-culto".into(), 0).await;
        {
            let pres = state.presentation.read().await;
            assert_eq!(pres.active_media_id, Some("timer-culto".into()));
            assert_eq!(pres.timer.duration_seconds, 180);
            assert_eq!(pres.timer.remaining_seconds, 180);
            assert_eq!(
                pres.timer.stage_message.as_deref(),
                Some("O culto começará em instantes")
            );
            assert!(pres.timer.running);
            assert!(!pres.timer.allow_overtime);
        }

        // 2. Decrementa 1 segundo
        state.tick_timer().await;
        {
            let pres = state.presentation.read().await;
            assert_eq!(pres.timer.remaining_seconds, 179);
            assert_eq!(
                pres.timer.stage_message.as_deref(),
                Some("O culto começará em instantes")
            );
        }

        // 3. Ao cancelar/parar apresentação (ESC ou botão Parar), a mídia ao vivo é limpa,
        // mas o timer continua rodando no palco/painel (não para nem reseta involuntariamente)
        state.stop_presentation().await;
        {
            let pres = state.presentation.read().await;
            assert_eq!(pres.active_media_id, None);
            assert_eq!(pres.active_slide_index, None);
            assert!(pres.timer.running);
            assert_eq!(pres.timer.remaining_seconds, 179);
            assert_eq!(
                pres.timer.stage_message.as_deref(),
                Some("O culto começará em instantes")
            );
        }

        // Paradas repetidas de apresentação (ex: apertar ESC duas vezes) também não afetam o timer
        state.stop_presentation().await;
        {
            let pres = state.presentation.read().await;
            assert!(pres.timer.running);
            assert_eq!(pres.timer.remaining_seconds, 179);
        }

        // 4. Parar e resetar o timer é feito explicitamente pelos controles do painel de timer
        state.pause_timer().await;
        {
            let pres = state.presentation.read().await;
            assert!(!pres.timer.running);
        }
        state.reset_timer().await;
        {
            let pres = state.presentation.read().await;
            assert_eq!(pres.timer.remaining_seconds, 180);
        }

        // 5. Ao selecionar o timer novamente, reseta aos 180s, redefine mensagem e volta a rodar
        state.select_slide("timer-culto".into(), 0).await;
        {
            let pres = state.presentation.read().await;
            assert_eq!(pres.active_media_id, Some("timer-culto".into()));
            assert!(pres.timer.running);
            assert_eq!(pres.timer.remaining_seconds, 180);
            assert_eq!(
                pres.timer.stage_message.as_deref(),
                Some("O culto começará em instantes")
            );
        }

        // 6. Ao atingir o final da contagem sem overtime, crava em 0, para e limpa a mensagem de retorno
        {
            let mut pres = state.presentation.write().await;
            pres.timer.remaining_seconds = 1;
        }
        state.tick_timer().await;
        {
            let pres = state.presentation.read().await;
            assert_eq!(pres.timer.remaining_seconds, 0);
            assert!(!pres.timer.running);
            assert_eq!(pres.timer.stage_message, None);
        }
    }

    #[tokio::test]
    async fn timer_and_app_settings_endpoints_work() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state.clone());

        // GET /api/timer
        let timer_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/timer")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(timer_resp.status(), StatusCode::OK);

        // POST /api/timer/set
        let set_timer_payload = serde_json::to_string(&serde_json::json!({
            "duration_seconds": 300,
            "label": "Pregação"
        }))
        .unwrap();

        let set_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/timer/set")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(set_timer_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_resp.status(), StatusCode::OK);
        assert_eq!(state.presentation.read().await.timer.duration_seconds, 300);

        // POST /api/timer/start
        let start_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/timer/start")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(start_resp.status(), StatusCode::OK);
        assert!(state.presentation.read().await.timer.running);

        // POST /api/timer/pause
        let pause_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/timer/pause")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pause_resp.status(), StatusCode::OK);
        assert!(!state.presentation.read().await.timer.running);

        // POST /api/settings/public_display
        let setting_payload = serde_json::to_string(&serde_json::json!({
            "value": "{\"fill_space\": true, \"word_wrap\": false}"
        }))
        .unwrap();

        let save_setting_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/settings/public_display")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(setting_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(save_setting_resp.status(), StatusCode::OK);

        // GET /api/settings/public_display
        let get_setting_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/settings/public_display")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_setting_resp.status(), StatusCode::OK);

        // GET /api/system/network-info
        let net_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/system/network-info")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(net_resp.status(), StatusCode::OK);
        let net_body = axum::body::to_bytes(net_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let network: routes::NetworkInfoResponse =
            serde_json::from_slice(&net_body).expect("network-info deve desserializar");

        assert!(network.port > 0);
        assert!(!network.local_ip.is_empty());
        assert_eq!(
            network.public_url,
            format!("http://{}:{}/public", network.local_ip, network.port)
        );
        assert_eq!(
            network.remote_url,
            format!("http://{}:{}/remote", network.local_ip, network.port)
        );

        let kinds: Vec<&str> = network
            .interfaces
            .iter()
            .map(|interface| interface.kind.as_str())
            .collect();
        assert!(
            kinds
                .iter()
                .all(|kind| matches!(*kind, "lan" | "tailscale" | "external" | "localhost")),
            "kinds inesperados: {kinds:?}"
        );

        let ranks: Vec<u8> = network
            .interfaces
            .iter()
            .map(|interface| match interface.kind.as_str() {
                "lan" => 0,
                "tailscale" => 1,
                "external" => 2,
                _ => 3,
            })
            .collect();
        assert!(
            ranks.windows(2).all(|pair| pair[0] <= pair[1]),
            "interfaces devem vir ordenadas (LAN, Tailscale, Externo): {kinds:?}"
        );

        let first_ip_of = |kind: &str| {
            network
                .interfaces
                .iter()
                .find(|interface| interface.kind == kind)
                .map(|interface| interface.ip.clone())
        };
        assert_eq!(first_ip_of("lan"), network.lan_ip);
        assert_eq!(first_ip_of("tailscale"), network.tailscale_ip);
        assert_eq!(first_ip_of("external"), network.external_ip);

        let expected_local_ip = network
            .lan_ip
            .clone()
            .or_else(|| network.tailscale_ip.clone())
            .or_else(|| network.external_ip.clone())
            .unwrap_or_else(|| "127.0.0.1".to_string());
        assert_eq!(network.local_ip, expected_local_ip);

        let mut interface_ids = std::collections::HashSet::new();
        for interface in &network.interfaces {
            assert!(!interface.ip.starts_with("127."));
            assert!(!interface.ip.starts_with("169.254."));
            assert!(interface_ids.insert(interface.id.clone()));
            assert!(interface.label.contains(&interface.ip));
            assert_eq!(
                interface.remote_url,
                format!("http://{}:{}/remote", interface.ip, network.port)
            );
        }

        // POST /api/outputs/reload
        let mut rx = state.broadcast_tx.subscribe();
        let reload_payload = serde_json::to_string(&serde_json::json!({
            "target": "public"
        }))
        .unwrap();

        let reload_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/outputs/reload")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(reload_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reload_resp.status(), StatusCode::OK);

        let ws_msg = rx.recv().await.unwrap();
        assert_eq!(
            ws_msg,
            op_core::WsMessage::ReloadClients {
                target: Some("public".into())
            }
        );

        // POST /api/presentation/quick-media
        let quick_payload = serde_json::to_string(&serde_json::json!({
            "item": {
                "id": "quick-img-1",
                "title": "Imagem de Teste",
                "kind": "image",
                "slides": [{
                    "id": "s-1",
                    "label": "Slide 1",
                    "content": "/media/images/teste.jpg"
                }]
            }
        }))
        .unwrap();

        let quick_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/presentation/quick-media")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(quick_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(quick_resp.status(), StatusCode::OK);
        assert_eq!(
            state.presentation.read().await.active_media_id.as_deref(),
            Some("quick-img-1")
        );

        // Timer Stop at Zero
        state.set_stage_message(Some("Aviso Zero".into())).await;
        state
            .set_timer(1, Some("Teste Zero".into()), Some(false))
            .await;
        state.start_timer().await;
        assert!(state.presentation.read().await.timer.running);
        assert_eq!(
            state
                .presentation
                .read()
                .await
                .timer
                .stage_message
                .as_deref(),
            Some("Aviso Zero")
        );
        state.tick_timer().await;
        let pres = state.presentation.read().await;
        assert_eq!(pres.timer.remaining_seconds, 0);
        assert!(!pres.timer.running); // Parou no zero!
        assert_eq!(pres.timer.stage_message, None); // Limpou a mensagem de retorno!
    }

    static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[tokio::test]
    async fn bibles_endpoints_and_parse_work() {
        let _env_guard = ENV_LOCK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("open-presenter.db");
        let db = op_db::Database::open(&db_path).unwrap();

        // Cria arquivo de bíblia SQLite de teste
        let test_bible_path = dir.path().join("ARA.sqlite");
        {
            let conn = rusqlite::Connection::open(&test_bible_path).unwrap();
            conn.execute_batch(
                r#"
                CREATE TABLE metadata (key VARCHAR(255) PRIMARY KEY, value VARCHAR(255));
                INSERT INTO metadata VALUES ('name', 'Almeida Revista e Atualizada');
                CREATE TABLE book (id INTEGER PRIMARY KEY, book_reference_id INTEGER, testament_reference_id INTEGER, name VARCHAR(50));
                INSERT INTO book VALUES (43, 43, 2, 'João');
                CREATE TABLE verse (id INTEGER PRIMARY KEY, book_id INTEGER, chapter INTEGER, verse INTEGER, text TEXT);
                INSERT INTO verse VALUES (1, 43, 3, 16, 'Porque Deus amou o mundo');
                "#,
            )
            .unwrap();
        }

        let dummy_view = crate::session::SessionView {
            app_version: op_core::VERSION.to_string(),
            tagline: op_core::TAGLINE.to_string(),
            stack: op_core::STACK.to_string(),
            db_path: db_path.to_string_lossy().to_string(),
            media_path: dir.path().join("media").to_string_lossy().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }

        let state = AppState::new(dummy_view, OutputsConfig::default(), Some(db)).unwrap();
        let app = create_routes(state);

        // GET /api/bibles (inicialmente vazio)
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/bibles")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // POST /api/bibles/import com source_path
        let import_payload = serde_json::to_string(&serde_json::json!({
            "name": "Almeida Revista e Atualizada",
            "abbreviation": "ARA",
            "source_path": test_bible_path.to_string_lossy().to_string(),
            "filename": "ARA.sqlite"
        }))
        .unwrap();

        let import_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/bibles/import")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(import_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(import_resp.status(), StatusCode::OK);

        let body_bytes = axum::body::to_bytes(import_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let imported: op_core::BibleVersionSummary = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(imported.abbreviation, "ARA");
        assert!(imported.is_default);

        // GET /api/bibles/:id/books
        let books_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/bibles/{}/books", imported.id))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(books_resp.status(), StatusCode::OK);

        // GET /api/bibles/parse-reference?q=joao+3.16
        let parse_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/bibles/parse-reference?q=joao+3.16")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(parse_resp.status(), StatusCode::OK);

        // GET /api/bibles/parse-reference?q=Salmos+91+ARA (com versão)
        let parse_v_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/bibles/parse-reference?q=Salmos+91+ARA")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(parse_v_resp.status(), StatusCode::OK);
        let parse_v_bytes = axum::body::to_bytes(parse_v_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let parsed_ref: Option<op_core::ParsedReference> =
            serde_json::from_slice(&parse_v_bytes).unwrap();
        assert_eq!(parsed_ref.unwrap().version, Some("ARA".to_string()));

        // GET /api/bibles/:id/search?q="amou" (busca com aspas)
        let search_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/bibles/{}/search?q=%22amou%22", imported.id))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(search_resp.status(), StatusCode::OK);
        let search_bytes = axum::body::to_bytes(search_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let search_hits: Vec<op_core::BibleSearchResult> =
            serde_json::from_slice(&search_bytes).unwrap();
        assert_eq!(search_hits.len(), 1);
        assert_eq!(search_hits[0].verse, 16);
    }

    fn encode_base64_test(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0];
            let b1 = chunk.get(1).copied().unwrap_or(0);
            let b2 = chunk.get(2).copied().unwrap_or(0);
            out.push(TABLE[(b0 >> 2) as usize] as char);
            out.push(TABLE[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[(((b1 & 15) << 2) | (b2 >> 6)) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[(b2 & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }

    #[tokio::test]
    async fn large_bible_base64_import_works_exceeding_default_2mb_limit() {
        let _env_guard = ENV_LOCK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test_large_bible.db");
        let db = op_db::Database::open(&db_path).unwrap();
        let _ = db
            .begin_session(op_core::VERSION, chrono::Utc::now())
            .unwrap();

        let dummy_view = session::SessionView {
            app_version: op_core::VERSION.into(),
            tagline: "Projeção".into(),
            stack: "Rust + Axum".into(),
            db_path: db_path.to_string_lossy().to_string(),
            media_path: dir.path().join("media").to_string_lossy().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "2026-10-29T10:00:00.000Z".into(),
            last_run_at: "2026-10-29T10:00:00.000Z".into(),
            is_first_run: true,
        };

        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }

        let state = AppState::new(dummy_view, OutputsConfig::default(), Some(db)).unwrap();
        let app = create_routes(state);

        let test_bible_path = dir.path().join("Large_Bible.sqlite");

        // Se o arquivo de teste real do usuário estiver presente, usamos ele diretamente (4.5MB)
        let bytes = if let Ok(real_bytes) =
            std::fs::read("/Users/claudio/Downloads/bibles_ARA.sqlite")
        {
            real_bytes
        } else {
            let conn = rusqlite::Connection::open(&test_bible_path).unwrap();
            conn.execute_batch(
                    r#"
                    CREATE TABLE metadata (key VARCHAR(50) PRIMARY KEY, value TEXT);
                    INSERT INTO metadata VALUES ('name', 'Bíblia de Teste Grande');
                    CREATE TABLE book (id INTEGER PRIMARY KEY, book_reference_id INTEGER, testament_reference_id INTEGER, name VARCHAR(50));
                    INSERT INTO book VALUES (1, 1, 1, 'Gênesis');
                    CREATE TABLE verse (id INTEGER PRIMARY KEY, book_id INTEGER, chapter INTEGER, verse INTEGER, text TEXT);
                    INSERT INTO verse VALUES (1, 1, 1, 1, 'No princípio...');
                    CREATE TABLE padding (id INTEGER PRIMARY KEY, content TEXT);
                    "#,
                )
                .unwrap();
            let chunk = "A".repeat(100_000);
            for i in 0..26 {
                conn.execute(
                    "INSERT INTO padding (id, content) VALUES (?1, ?2)",
                    rusqlite::params![i, chunk],
                )
                .unwrap();
            }
            drop(conn);
            std::fs::read(&test_bible_path).unwrap()
        };

        assert!(
            bytes.len() > 2_500_000,
            "Arquivo deve ter mais de 2.5MB para testar limite do Axum"
        );
        let b64 = encode_base64_test(&bytes);

        let import_payload = serde_json::to_string(&serde_json::json!({
            "name": "Bíblia Grande Importada",
            "abbreviation": "BGI",
            "content_base64": b64,
            "filename": "Large_Bible.sqlite"
        }))
        .unwrap();

        let import_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/bibles/import")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(import_payload))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(import_resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn clear_setlist_items_works() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state.clone());

        let initial_len = state.media_items.read().await.len();
        assert!(initial_len > 0);

        // Adiciona um item na setlist
        let item = op_core::MediaItem {
            id: "item-to-clear".into(),
            title: "Hino da Vitória".into(),
            artist_or_ref: None,
            kind: op_core::MediaKind::Song,
            slides: vec![op_core::Slide {
                id: "slide-1".into(),
                label: "Verso 1".into(),
                content: "Quem é que pode impedir".into(),
                align_h: None,
                align_v: None,
                lower_content: None,
            }],
            align_h: None,
            align_v: None,
            lower_image_url: None,
            audio_url: None,
        };
        state.add_media_item(item).await.unwrap();
        assert_eq!(state.media_items.read().await.len(), initial_len + 1);

        // Dispara live do item
        state.select_slide("item-to-clear".into(), 0).await;
        assert_eq!(
            state.presentation.read().await.active_media_id.as_deref(),
            Some("item-to-clear")
        );

        // Chama POST /api/setlists/items/clear
        let clear_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/setlists/items/clear")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(clear_resp.status(), StatusCode::OK);
        assert_eq!(state.media_items.read().await.len(), 0);
        assert!(state.presentation.read().await.active_media_id.is_none());
    }

    #[tokio::test]
    async fn test_updater_endpoints_work() {
        let dummy_view = crate::session::SessionView {
            app_version: op_core::VERSION.to_string(),
            tagline: op_core::TAGLINE.to_string(),
            stack: op_core::STACK.to_string(),
            db_path: ":memory:".into(),
            media_path: "/tmp/media".into(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        let state = AppState::new(dummy_view, OutputsConfig::default(), None).unwrap();
        let app = create_routes(state.clone());

        // 1. GET /api/updater/status inicial deve ser Idle
        let status_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/updater/status")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(status_resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(status_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status_json["stage"]["type"], "Idle");

        // 2. POST /api/updater/install sem asset_name e download_url deve retornar 400 Bad Request
        let install_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/updater/install")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(r#"{}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(install_resp.status(), StatusCode::BAD_REQUEST);

        // 3. Atualizando o estado do updater em memória
        {
            let mut st = state.updater.write().await;
            st.stage = crate::updater::UpdateStage::ReadyToRestart {
                new_version: "0.6.4".into(),
            };
        }

        let updated_resp = create_routes(state.clone())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/updater/status")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(updated_resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(updated_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let status_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status_json["stage"]["type"], "ReadyToRestart");
        assert_eq!(status_json["stage"]["new_version"], "0.6.4");
    }

    #[tokio::test]
    async fn test_connections_endpoint_and_state_work() {
        let dummy_view = crate::session::SessionView {
            app_version: op_core::VERSION.to_string(),
            tagline: op_core::TAGLINE.to_string(),
            stack: op_core::STACK.to_string(),
            db_path: ":memory:".into(),
            media_path: "/tmp/media".into(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        let state = AppState::new(dummy_view, OutputsConfig::default(), None).unwrap();
        let app = create_routes(state.clone());

        // Inicialmente vazio
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/connections")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let conns: Vec<op_core::ClientConnection> = serde_json::from_slice(&body).unwrap();
        assert!(conns.is_empty());

        // Adiciona conexões
        state
            .add_or_update_connection("c1", "192.168.1.50", "/public", "public", None, None)
            .await;
        state
            .add_or_update_connection("c2", "192.168.1.55", "/stage", "stage", None, None)
            .await;

        let resp2 = create_routes(state.clone())
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/connections")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        let body2 = axum::body::to_bytes(resp2.into_body(), usize::MAX)
            .await
            .unwrap();
        let conns2: Vec<op_core::ClientConnection> = serde_json::from_slice(&body2).unwrap();
        assert_eq!(conns2.len(), 2);
        assert_eq!(conns2[0].client_type, "public");
        assert_eq!(conns2[0].ip, "192.168.1.50");
        assert_eq!(conns2[0].route, "/public");

        // Remove c1
        state.remove_connection("c1").await;
        let remaining = state.get_connections().await;
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, "c2");
    }

    #[tokio::test]
    async fn test_action_logs_endpoints_and_history_work() {
        let (state, _dir) = mock_state_with_db();

        // Dispara uma ação
        state
            .log_action_custom(op_core::CreateActionLog {
                action: "presentation_start".to_string(),
                category: "presentation".to_string(),
                details: "Iniciou apresentação de 'Graça Sublime'".to_string(),
                instance_id: Some("inst-admin-test".to_string()),
                client_type: Some("admin".to_string()),
                device_info: Some("Chrome / macOS".to_string()),
                ip_address: Some("127.0.0.1".to_string()),
            })
            .await;

        let app = create_routes(state.clone());
        let resp = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/logs")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(resp.status(), axum::http::StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let logs: Vec<op_core::ActionLog> = serde_json::from_slice(&body).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].action, "presentation_start");
        assert_eq!(logs[0].instance_id.as_deref(), Some("inst-admin-test"));
        assert_eq!(logs[0].device_info.as_deref(), Some("Chrome / macOS"));

        // Limpa logs
        let app2 = create_routes(state.clone());
        let del_resp = app2
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/logs")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_resp.status(), axum::http::StatusCode::NO_CONTENT);

        let remaining = state.get_action_logs(10, 0, None).await;
        // Depois de limpar, o próprio clear registra uma ação de 'logs_cleared'
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].action, "logs_cleared");
    }

    #[tokio::test]
    async fn test_system_restart_endpoints_work() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state.clone());

        let resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/system/restart")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(resp.status(), axum::http::StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "restarting");

        // Verifica que gerou log
        let logs = state.get_action_logs(10, 0, Some("system")).await;
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].action, "restart_requested");
    }

    #[tokio::test]
    async fn test_delete_wallpaper_endpoint() {
        let _env_guard = ENV_LOCK.lock().await;
        let data_dir = tempfile::tempdir().unwrap();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", data_dir.path());
        }
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state.clone());

        // 1. Tentar deletar um papel de parede padrão deve retornar 403 FORBIDDEN
        let resp_default = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/media/wallpapers/dark-ambient.svg")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_default.status(), StatusCode::FORBIDDEN);

        // 2. Tentar deletar um papel inexistente deve retornar 404 NOT_FOUND
        let resp_not_found = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/media/wallpapers/nao-existe-12345.jpg")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_not_found.status(), StatusCode::NOT_FOUND);

        // 3. Tentar path traversal deve retornar 400 BAD_REQUEST
        let resp_traversal = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/media/wallpapers/..%2F..%2Ffoo.txt")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_traversal.status(), StatusCode::BAD_REQUEST);

        // 4. Criar um arquivo customizado em media/wallpapers
        let media_dir = state.resolve_media_dir();
        let wallpapers_dir = media_dir.join("wallpapers");
        std::fs::create_dir_all(&wallpapers_dir).unwrap();
        let custom_file = wallpapers_dir.join("custom_test_bg.jpg");
        std::fs::write(&custom_file, b"test image content").unwrap();
        assert!(custom_file.exists());

        // Define esse wallpaper como ativo na apresentação
        {
            let mut pres = state.presentation.write().await;
            pres.wallpaper_path = Some("/api/media/files/wallpapers/custom_test_bg.jpg".into());
            pres.lyrics_background_path =
                Some("/api/media/files/wallpapers/custom_test_bg.jpg".into());
        }

        // 5. Deletar o papel customizado deve retornar 204 NO_CONTENT
        let resp_del = app
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/media/wallpapers/custom_test_bg.jpg")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_del.status(), StatusCode::NO_CONTENT);
        assert!(!custom_file.exists());

        // Verifica que o wallpaper ativo foi redefinido para o padrão
        let pres = state.presentation.read().await;
        assert_eq!(
            pres.wallpaper_path.as_deref(),
            Some("/api/media/files/wallpapers/dark-ambient.svg")
        );
        assert_eq!(
            pres.lyrics_background_path.as_deref(),
            Some("/api/media/files/wallpapers/dark-ambient.svg")
        );
    }

    #[tokio::test]
    async fn test_api_docs_and_offline_assets_work() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state);

        // 1. Testa GET /api/openapi.json
        let openapi_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/openapi.json")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(openapi_resp.status(), StatusCode::OK);
        let openapi_bytes = axum::body::to_bytes(openapi_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let openapi_json: serde_json::Value = serde_json::from_slice(&openapi_bytes).unwrap();
        assert_eq!(openapi_json["openapi"], "3.0.3");
        assert_eq!(openapi_json["info"]["title"], "OpenPresenter Minimal API");
        assert!(openapi_json["paths"]["/api/teams/departments"].is_object());

        // 2. Testa GET /docs e GET /scalar (Scalar 100% offline)
        let scalar_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/docs")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(scalar_resp.status(), StatusCode::OK);
        let scalar_html = axum::body::to_bytes(scalar_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let scalar_str = String::from_utf8_lossy(&scalar_html);
        assert!(scalar_str.contains("/docs/assets/scalar.standalone.js"));

        // 3. Testa GET /swagger (Swagger UI 100% offline)
        let swagger_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/swagger")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(swagger_resp.status(), StatusCode::OK);
        let swagger_html = axum::body::to_bytes(swagger_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let swagger_str = String::from_utf8_lossy(&swagger_html);
        assert!(swagger_str.contains("/docs/assets/swagger-ui-bundle.js"));

        // 4. Testa asset estático embutido
        let asset_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/docs/assets/swagger-ui.css")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(asset_resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_teams_endpoints_work() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state);

        // 1. Testa GET /api/teams/departments (5 departamentos padrão, sem iluminação)
        let depts_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/teams/departments")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(depts_resp.status(), StatusCode::OK);
        let depts_bytes = axum::body::to_bytes(depts_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let depts: Vec<op_core::TeamDepartment> = serde_json::from_slice(&depts_bytes).unwrap();
        assert_eq!(depts.len(), 5);
        let names: Vec<String> = depts.iter().map(|d| d.name.clone()).collect();
        assert!(names.contains(&"Projeção".to_string()));
        assert!(names.contains(&"Fotografia".to_string()));
        assert!(names.contains(&"Stories & Redes".to_string()));
        assert!(names.contains(&"Transmissão (Live)".to_string()));
        assert!(names.contains(&"Áudio & Som".to_string()));
        assert!(!names.contains(&"Iluminação".to_string()));

        // 2. Cadastra membro via POST /api/teams/members
        let member_payload = serde_json::json!({
            "name": "Lucas Santos",
            "phone": "11987654321",
            "email": "lucas@example.com",
            "color": "#3b82f6",
            "role": "leader",
            "can_control_remote": true,
            "pin": "1234",
            "department_ids": ["projecao", "stories"]
        });
        let member_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/teams/members")
                    .body(axum::body::Body::from(
                        serde_json::to_vec(&member_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(member_resp.status(), StatusCode::CREATED);
        let member_bytes = axum::body::to_bytes(member_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let member: op_core::TeamMember = serde_json::from_slice(&member_bytes).unwrap();
        assert_eq!(member.name, "Lucas Santos");
        assert_eq!(member.role, "leader");
        assert!(member.can_control_remote);
        assert_eq!(member.pin, Some("1234".into()));
        assert_eq!(member.department_ids.len(), 2);

        // 3. Cria escala via POST /api/teams/rosters
        let roster_payload = serde_json::json!({
            "title": "Culto de Santa Ceia - Domingo",
            "service_date": "2026-11-08",
            "service_time": "19:00",
            "is_active": true,
            "items": [
                {
                    "department_id": "projecao",
                    "member_id": member.id,
                    "role": "lead",
                    "status": "confirmed",
                    "role_notes": "Operador principal"
                }
            ]
        });
        let roster_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .header("Content-Type", "application/json")
                    .uri("/api/teams/rosters")
                    .body(axum::body::Body::from(
                        serde_json::to_vec(&roster_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(roster_resp.status(), StatusCode::CREATED);

        // 4. Consulta escala ativa via GET /api/teams/rosters/active
        let active_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/teams/rosters/active")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(active_resp.status(), StatusCode::OK);
        let active_bytes = axum::body::to_bytes(active_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let active_roster: op_core::ServiceRoster = serde_json::from_slice(&active_bytes).unwrap();
        assert_eq!(active_roster.title, "Culto de Santa Ceia - Domingo");
        assert_eq!(active_roster.items.len(), 1);
        assert_eq!(active_roster.items[0].status, "confirmed");
    }

    #[tokio::test]
    async fn test_system_metrics_endpoint() {
        let (state, _dir) = mock_state_with_db();
        let app = create_routes(state);

        let resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/system/metrics")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let metrics: op_core::SystemMetrics = serde_json::from_slice(&bytes).unwrap();
        assert!(metrics.system_memory_total_bytes > 0);
        assert!(metrics.timestamp > 0);
    }

    #[tokio::test]
    async fn test_audio_and_video_endpoints_work() {
        let _env_guard = ENV_LOCK.lock().await;
        let (state, dir) = mock_state_with_db();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }
        let app = create_routes(state.clone());

        // 1. List initial videos
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/videos")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // 2. Upload video
        let video_upload_payload = serde_json::json!({
            "filename": "sample_intro.mp4",
            "content_base64": "AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAAIZnJlZQ=="
        });
        let upload_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/media/videos/upload")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_vec(&video_upload_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upload_resp.status(), StatusCode::OK);
        let upload_bytes = axum::body::to_bytes(upload_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let upload_json: serde_json::Value = serde_json::from_slice(&upload_bytes).unwrap();
        assert_eq!(upload_json["filename"], "sample_intro.mp4");

        // 3. Verify video is listed
        let list_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/videos")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_resp.status(), StatusCode::OK);
        let list_bytes = axum::body::to_bytes(list_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let videos: Vec<routes::VideoMediaItem> = serde_json::from_slice(&list_bytes).unwrap();
        assert!(videos.iter().any(|v| v.name == "sample_intro.mp4"));

        // 4. List initial audios
        let resp_audio = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/audios")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_audio.status(), StatusCode::OK);

        // 5. Upload audio
        let audio_upload_payload = serde_json::json!({
            "filename": "background_music.mp3",
            "content_base64": "//uQZAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWGluZwAAAA8AAAACAAACcAA="
        });
        let upload_audio_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/media/audios/upload")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_vec(&audio_upload_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upload_audio_resp.status(), StatusCode::OK);
        let audio_bytes = axum::body::to_bytes(upload_audio_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let audio_json: serde_json::Value = serde_json::from_slice(&audio_bytes).unwrap();
        assert_eq!(audio_json["filename"], "background_music.mp3");

        // 6. Verify audio is listed
        let list_audio_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/media/audios")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_audio_resp.status(), StatusCode::OK);
        let audios_bytes = axum::body::to_bytes(list_audio_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let audios: Vec<routes::AudioMediaItem> = serde_json::from_slice(&audios_bytes).unwrap();
        assert!(audios.iter().any(|a| a.name == "background_music.mp3"));

        // 7. Test audio playback update & clear
        let audio_playback_payload = serde_json::json!({
            "is_playing": true,
            "current_time_seconds": 15.0,
            "duration_seconds": 180.0,
            "title": "background_music.mp3"
        });
        let pb_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/presentation/audio-playback")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_vec(&audio_playback_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pb_resp.status(), StatusCode::OK);

        let pb_clear_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/presentation/audio-playback/clear")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pb_clear_resp.status(), StatusCode::OK);

        // 8. Test Timer media presentation resets and starts timer
        let timer_item_payload = serde_json::json!({
            "item": {
                "id": "timer-test-1",
                "title": "Momento de Oração",
                "kind": "timer",
                "slides": [
                    {
                        "id": "s1",
                        "label": "04:00",
                        "content": "240",
                        "lower_content": "Orando pelos enfermos"
                    }
                ]
            },
            "slide_index": 0
        });
        let timer_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/presentation/quick-media")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(
                        serde_json::to_vec(&timer_item_payload).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(timer_resp.status(), StatusCode::OK);

        let current_pres = state.presentation.read().await.clone();
        assert_eq!(current_pres.timer.duration_seconds, 240);
        assert_eq!(current_pres.timer.remaining_seconds, 240);
        assert!(current_pres.timer.running);
        assert_eq!(
            current_pres.timer.label.as_deref(),
            Some("Momento de Oração")
        );
        assert_eq!(
            current_pres.timer.stage_message.as_deref(),
            Some("Orando pelos enfermos")
        );

        let _ = dir;
    }

    #[tokio::test]
    async fn test_backup_export_inspect_and_import_endpoints() {
        let _env_guard = ENV_LOCK.lock().await;
        let (state1, dir1) = mock_state_with_db();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir1.path());
        }

        // 1. Cria dados no estado 1 (música e arquivo de mídia)
        {
            let db_guard = state1.db.as_ref().unwrap().lock().await;
            let song = op_core::Song {
                id: "song-export-test".into(),
                title: "Ousado Amor".into(),
                artist: "Isaías Saad".into(),
                album: None,
                composer: None,
                song_key: Some("Bb".into()),
                bpm: Some(68),
                lyrics_raw: "Antes de eu falar, tu cantavas sobre mim".into(),
                sections: vec![op_core::SongSection {
                    section_type: Some(op_core::SectionType::Verse),
                    label: "Verso 1".into(),
                    lines: vec!["Antes de eu falar, tu cantavas sobre mim".into()],
                }],
                tags: vec!["Adoração".into()],
                audio_url: None,
            };
            db_guard.save_song(&song, chrono::Utc::now()).unwrap();
            db_guard
                .set_setting("church_name", "Comunidade da Fé")
                .unwrap();
        }

        let images_dir = dir1.path().join("media").join("images");
        std::fs::create_dir_all(&images_dir).unwrap();
        std::fs::write(images_dir.join("banner.png"), b"fake_png_binary_data").unwrap();

        let app1 = create_routes(state1.clone());

        // 2. Testa GET /api/backup/export
        let export_resp = app1
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("GET")
                    .uri("/api/backup/export")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(export_resp.status(), StatusCode::OK);
        assert_eq!(
            export_resp
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "application/zip"
        );

        let backup_bytes = axum::body::to_bytes(export_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(!backup_bytes.is_empty());
        assert!(backup_bytes.starts_with(b"PK"));

        // 3. Testa POST /api/backup/inspect (com binário direto)
        let inspect_resp = app1
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/backup/inspect")
                    .header("content-type", "application/zip")
                    .body(axum::body::Body::from(backup_bytes.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(inspect_resp.status(), StatusCode::OK);
        let inspect_body = axum::body::to_bytes(inspect_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let inspect_res: op_core::BackupInspectResult =
            serde_json::from_slice(&inspect_body).unwrap();
        assert!(inspect_res.valid);
        assert!(inspect_res.is_compatible);
        assert!(inspect_res.manifest.is_some());
        assert!(inspect_res.manifest.unwrap().stats.songs_count >= 1);

        // 4. Cria estado 2 limpo com outro diretório de dados
        let (state2, dir2) = mock_state_with_db();
        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir2.path());
        }
        let app2 = create_routes(state2.clone());

        // 5. Testa POST /api/backup/import
        let import_resp = app2
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/backup/import")
                    .header("content-type", "application/zip")
                    .body(axum::body::Body::from(backup_bytes))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(import_resp.status(), StatusCode::OK);
        let import_body = axum::body::to_bytes(import_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let import_res: op_core::BackupRestoreResult =
            serde_json::from_slice(&import_body).unwrap();
        assert!(import_res.success);
        assert!(import_res.restored_files_count >= 1);

        // 6. Valida que os dados foram restaurados no estado 2
        {
            let db_guard = state2.db.as_ref().unwrap().lock().await;
            let restored_song = db_guard.get_song("song-export-test").unwrap().unwrap();
            assert_eq!(restored_song.title, "Ousado Amor");
            assert_eq!(
                db_guard.get_setting("church_name").unwrap().unwrap(),
                "Comunidade da Fé"
            );
        }

        let restored_banner = dir2.path().join("media").join("images").join("banner.png");
        assert!(restored_banner.exists());
        assert_eq!(
            std::fs::read(&restored_banner).unwrap(),
            b"fake_png_binary_data"
        );

        let _ = (dir1, dir2);
    }

    #[tokio::test]
    async fn bible_json_import_works() {
        let _env_guard = ENV_LOCK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test_bible_json.db");
        let db = op_db::Database::open(&db_path).unwrap();

        let dummy_view = crate::session::SessionView {
            app_version: op_core::VERSION.to_string(),
            tagline: op_core::TAGLINE.to_string(),
            stack: op_core::STACK.to_string(),
            db_path: db_path.to_string_lossy().to_string(),
            media_path: dir.path().join("media").to_string_lossy().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }

        let state = AppState::new(dummy_view, OutputsConfig::default(), Some(db)).unwrap();
        let app = create_routes(state);

        let json = serde_json::json!([
            {
                "name": "João",
                "abbrev": "Jo",
                "chapters": [
                    ["No princípio era o Verbo", "e o Verbo estava com Deus"],
                    ["Porque Deus amou o mundo"]
                ]
            }
        ])
        .to_string();
        let b64 = encode_base64_test(json.as_bytes());

        let import_payload = serde_json::to_string(&serde_json::json!({
            "content_base64": b64,
            "filename": "NVT.json"
        }))
        .unwrap();

        let import_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/bibles/import")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(import_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(import_resp.status(), StatusCode::OK);

        let body_bytes = axum::body::to_bytes(import_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let imported: op_core::BibleVersionSummary = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(imported.name, "NVT");
        assert_eq!(imported.abbreviation, "NVT");
        assert!(imported.is_default);
        assert_eq!(imported.book_count, 1);
        assert_eq!(imported.verse_count, 3);

        // Livros
        let books_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/bibles/{}/books", imported.id))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(books_resp.status(), StatusCode::OK);
        let books_bytes = axum::body::to_bytes(books_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let books: Vec<op_core::BibleBook> = serde_json::from_slice(&books_bytes).unwrap();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].id, 43);
        assert_eq!(books[0].name, "João");
        assert_eq!(books[0].chapter_count, 2);

        // Capítulos
        let chapters_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/bibles/{}/books/43/chapters", imported.id))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chapters_resp.status(), StatusCode::OK);
        let chapters_bytes = axum::body::to_bytes(chapters_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let chapters: Vec<i64> = serde_json::from_slice(&chapters_bytes).unwrap();
        assert_eq!(chapters, vec![1, 2]);

        // Versículos
        let verses_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!(
                        "/api/bibles/{}/books/43/chapters/1/verses",
                        imported.id
                    ))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(verses_resp.status(), StatusCode::OK);
        let verses_bytes = axum::body::to_bytes(verses_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let verses: Vec<op_core::BibleVerse> = serde_json::from_slice(&verses_bytes).unwrap();
        assert_eq!(verses.len(), 2);
        assert_eq!(verses[0].verse, 1);
        assert_eq!(verses[0].text, "No princípio era o Verbo");

        // Busca
        let search_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/bibles/{}/search?q=Verbo", imported.id))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(search_resp.status(), StatusCode::OK);
        let search_bytes = axum::body::to_bytes(search_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let hits: Vec<op_core::BibleSearchResult> = serde_json::from_slice(&search_bytes).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].chapter, 1);
    }

    #[tokio::test]
    async fn bible_json_import_rejects_invalid_json() {
        let _env_guard = ENV_LOCK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test_bible_json_invalid.db");
        let db = op_db::Database::open(&db_path).unwrap();

        let dummy_view = crate::session::SessionView {
            app_version: op_core::VERSION.to_string(),
            tagline: op_core::TAGLINE.to_string(),
            stack: op_core::STACK.to_string(),
            db_path: db_path.to_string_lossy().to_string(),
            media_path: dir.path().join("media").to_string_lossy().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }

        let state = AppState::new(dummy_view, OutputsConfig::default(), Some(db)).unwrap();
        let app = create_routes(state);

        let b64 = encode_base64_test(b"{ isso nao e um json valido");
        let import_payload = serde_json::to_string(&serde_json::json!({
            "content_base64": b64,
            "filename": "quebrado.json"
        }))
        .unwrap();

        let import_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/bibles/import")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(import_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(import_resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn bible_json_import_from_source_path_derives_name_and_abbreviation() {
        let _env_guard = ENV_LOCK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test_bible_source_path.db");
        let db = op_db::Database::open(&db_path).unwrap();

        let json_path = dir.path().join("NVT.json");
        let json = serde_json::json!([
            {
                "name": "João",
                "abbrev": "Jo",
                "chapters": [["No princípio era o Verbo"]]
            }
        ])
        .to_string();
        std::fs::write(&json_path, json.as_bytes()).unwrap();

        let dummy_view = crate::session::SessionView {
            app_version: op_core::VERSION.to_string(),
            tagline: op_core::TAGLINE.to_string(),
            stack: op_core::STACK.to_string(),
            db_path: db_path.to_string_lossy().to_string(),
            media_path: dir.path().join("media").to_string_lossy().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 7,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };

        unsafe {
            std::env::set_var("OPENPRESENTER_DATA_DIR", dir.path());
        }

        let state = AppState::new(dummy_view, OutputsConfig::default(), Some(db)).unwrap();
        let app = create_routes(state);

        let import_payload = serde_json::to_string(&serde_json::json!({
            "source_path": json_path.to_string_lossy().to_string()
        }))
        .unwrap();

        let import_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/bibles/import")
                    .header("Content-Type", "application/json")
                    .body(axum::body::Body::from(import_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(import_resp.status(), StatusCode::OK);

        let body_bytes = axum::body::to_bytes(import_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let imported: op_core::BibleVersionSummary = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(imported.name, "NVT");
        assert_eq!(imported.abbreviation, "NVT");
    }

    #[test]
    fn extract_access_host_uses_request_host_header() {
        let with_host = |value: &str| {
            let mut headers = axum::http::HeaderMap::new();
            headers.insert("host", value.parse().unwrap());
            routes::extract_access_host(&headers)
        };

        assert_eq!(
            with_host("192.168.0.231:18080"),
            Some("192.168.0.231".to_string())
        );
        assert_eq!(with_host("localhost:18080"), None);
        assert_eq!(with_host("127.0.0.1:18080"), None);
        assert_eq!(with_host("[::1]:18080"), None);
        assert_eq!(
            routes::extract_access_host(&axum::http::HeaderMap::new()),
            None
        );
    }

    #[test]
    fn docker_bridge_range_is_detected() {
        assert!(routes::is_docker_bridge_ip("172.19.0.2".parse().unwrap()));
        assert!(!routes::is_docker_bridge_ip("172.16.0.1".parse().unwrap()));
        assert!(!routes::is_docker_bridge_ip(
            "192.168.0.231".parse().unwrap()
        ));
    }

    #[test]
    fn access_host_replaces_docker_bridge_interface() {
        let make = |name: &str, ip: &str| {
            routes::NetworkInterfaceInfo::new(name, ip.parse().unwrap(), 18080)
        };
        let interfaces = vec![make("eth0", "172.19.0.2"), make("eth1", "8.8.8.8")];

        let adjusted = routes::apply_access_host(interfaces, Some("192.168.0.231"), 18080);

        assert!(
            adjusted
                .iter()
                .all(|interface| interface.ip != "172.19.0.2"),
            "o IP interno do Docker deve ser removido: {adjusted:?}"
        );
        let first = adjusted.first().expect("deve conter a interface de acesso");
        assert_eq!(first.ip, "192.168.0.231");
        assert_eq!(first.kind, "lan");
        assert_eq!(first.remote_url, "http://192.168.0.231:18080/remote");
    }

    #[test]
    fn network_interface_classification_covers_all_ranges() {
        let classify = routes::classify_network_kind;

        // RFC 1918 → LAN
        assert_eq!(classify("en0", "10.1.2.3"), "lan");
        assert_eq!(classify("en0", "172.16.0.5"), "lan");
        assert_eq!(classify("en0", "172.31.255.254"), "lan");
        assert_eq!(classify("en0", "192.168.0.10"), "lan");

        // Fora do intervalo RFC 1918 → externo
        assert_eq!(classify("en0", "172.15.0.5"), "external");
        assert_eq!(classify("en0", "172.32.0.5"), "external");
        assert_eq!(classify("en0", "8.8.8.8"), "external");

        // CGNAT do Tailscale (100.64.0.0/10)
        assert_eq!(classify("utun3", "100.64.0.1"), "tailscale");
        assert_eq!(classify("utun3", "100.100.100.100"), "tailscale");
        assert_eq!(classify("utun3", "100.127.255.254"), "tailscale");
        assert_eq!(classify("utun3", "100.63.255.255"), "external");
        assert_eq!(classify("utun3", "100.128.0.1"), "external");

        // Nome da interface tem prioridade sobre a faixa do IP
        assert_eq!(classify("tailscale0", "192.168.1.5"), "tailscale");
        assert_eq!(classify("Tailscale", "8.8.8.8"), "tailscale");

        // Loopback é classificado para o fallback local
        assert_eq!(classify("lo0", "127.0.0.1"), "localhost");
    }

    #[test]
    fn network_interfaces_sort_lan_tailscale_then_external() {
        let make = |name: &str, ip: &str| {
            routes::NetworkInterfaceInfo::new(name, ip.parse().unwrap(), 18080)
        };
        let mut interfaces = vec![
            make("en1", "203.0.113.10"),
            make("tailscale0", "100.100.1.2"),
            make("en0", "192.168.0.42"),
            make("utun3", "100.64.0.9"),
            make("en0", "10.0.0.7"),
        ];

        routes::sort_network_interfaces(&mut interfaces, Some("10.0.0.7"));

        let order: Vec<&str> = interfaces
            .iter()
            .map(|interface| interface.ip.as_str())
            .collect();
        assert_eq!(
            order,
            vec![
                "10.0.0.7",
                "192.168.0.42",
                "100.100.1.2",
                "100.64.0.9",
                "203.0.113.10"
            ]
        );
        assert_eq!(interfaces[0].kind, "lan");
        assert_eq!(interfaces[2].kind, "tailscale");
        assert_eq!(interfaces[4].kind, "external");
        assert_eq!(interfaces[0].remote_url, "http://10.0.0.7:18080/remote");
        assert_eq!(interfaces[0].label, "Rede Local (10.0.0.7)");
    }

    #[test]
    fn discovered_interfaces_skip_loopback_and_link_local() {
        let interfaces = routes::discover_network_interfaces(18080);

        let mut unique_ids = std::collections::HashSet::new();
        for interface in &interfaces {
            assert!(!interface.ip.starts_with("127."), "{}", interface.ip);
            assert!(!interface.ip.starts_with("169.254."), "{}", interface.ip);
            assert!(unique_ids.insert(interface.id.clone()));
            assert_eq!(
                interface.kind,
                routes::classify_network_kind(&interface.name, &interface.ip)
            );
        }

        let ranks: Vec<u8> = interfaces
            .iter()
            .map(|interface| match interface.kind.as_str() {
                "lan" => 0,
                "tailscale" => 1,
                "external" => 2,
                _ => 3,
            })
            .collect();
        assert!(ranks.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[tokio::test]
    async fn network_info_prefers_request_host_over_container_ip() {
        let state = mock_state();
        let app = create_routes(state);

        let response = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/system/network-info")
                    .header("Host", "192.168.0.231:18080")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let network: routes::NetworkInfoResponse =
            serde_json::from_slice(&body).expect("network-info deve desserializar");

        assert_eq!(network.local_ip, "192.168.0.231");
        assert_eq!(
            network.remote_url,
            format!("http://192.168.0.231:{}/remote", network.port)
        );

        let first_lan = network
            .interfaces
            .iter()
            .find(|interface| interface.kind == "lan")
            .expect("deve existir interface LAN");
        assert_eq!(first_lan.ip, "192.168.0.231");
        assert_eq!(first_lan.id, "access:192.168.0.231");
    }

    fn custom_item_json(id: &str, title: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "title": title,
            "artist_or_ref": "",
            "kind": "text",
            "slides": [],
            "align_h": "center",
            "align_v": "center",
            "lower_image_url": null,
            "audio_url": null
        })
    }

    async fn json_body(response: axum::response::Response) -> serde_json::Value {
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn custom_items_endpoints_preserve_existing_items() {
        let _env_guard = ENV_LOCK.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("open-presenter.db");
        let db = op_db::Database::open(&db_path).unwrap();
        let view = session::SessionView {
            app_version: op_core::VERSION.into(),
            tagline: "Projeção".into(),
            stack: "Rust + Axum".into(),
            db_path: db_path.to_string_lossy().to_string(),
            media_path: dir.path().join("media").to_string_lossy().to_string(),
            db_ready: true,
            db_error: String::new(),
            schema_version: 5,
            theme_label: "Sistema".into(),
            locale: "pt-BR".into(),
            first_run_at: "agora".into(),
            last_run_at: "agora".into(),
            is_first_run: true,
        };
        let app = create_routes(AppState::new(view, OutputsConfig::default(), Some(db)).unwrap());

        // Base legada: dois itens gravados via a rota genérica de settings.
        let base = vec![custom_item_json("a", "A"), custom_item_json("b", "B")];
        let seed = serde_json::json!({ "value": serde_json::to_string(&base).unwrap() });
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/settings/custom_media_items")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(seed.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // Inserir um terceiro item não apaga os dois existentes.
        let payload = serde_json::json!({ "item": custom_item_json("c", "C") });
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/custom-items")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let items = json_body(resp).await;
        let ids: Vec<&str> = items
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, vec!["c", "a", "b"]);

        // Atualizar um item existente não duplica nem apaga os demais.
        let payload = serde_json::json!({ "item": custom_item_json("c", "C atualizado") });
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/custom-items")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let items = json_body(resp).await;
        assert_eq!(items.as_array().unwrap().len(), 3);
        assert_eq!(items[0]["title"], "C atualizado");

        // Excluir um item específico.
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/custom-items/a")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let items = json_body(resp).await;
        assert_eq!(items.as_array().unwrap().len(), 2);
        assert!(items.as_array().unwrap().iter().all(|i| i["id"] != "a"));

        // Importação com id repetido não duplica o item existente.
        let payload = serde_json::json!({
            "items": [custom_item_json("b", "B duplicado"), custom_item_json("d", "D")]
        });
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/custom-items/import")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let items = json_body(resp).await;
        assert_eq!(items.as_array().unwrap().len(), 3);
        assert_eq!(items[0]["id"], "d");
        assert!(
            items
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["id"] == "b")
                .count()
                == 1
        );

        // A listagem e a configuração persistida refletem o mesmo catálogo.
        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/custom-items")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let listed = json_body(resp).await;
        assert_eq!(listed, items);

        let resp = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/settings/custom_media_items")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let setting = json_body(resp).await;
        let persisted: serde_json::Value =
            serde_json::from_str(setting["value"].as_str().unwrap()).unwrap();
        assert_eq!(persisted, items);
    }

    #[tokio::test]
    async fn custom_items_endpoints_report_unavailable_database() {
        let app = create_routes(mock_state());
        let payload = serde_json::json!({ "item": custom_item_json("x", "X") });

        let resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/custom-items")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);

        let resp = app
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/api/custom-items/x")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
