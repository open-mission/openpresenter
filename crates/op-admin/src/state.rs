use axum::extract::ws::Utf8Bytes;
use std::sync::{Arc, OnceLock};
use tokio::sync::{RwLock, broadcast};

use op_core::{
    ActionLog, ClientConnection, CreateActionLog, DisplayMode, MediaItem, MediaKind, OutputsConfig,
    PresentationState, Setlist, Slide, WsMessage,
};

use crate::session::SessionView;

/// Capacidade do canal de broadcast de mensagens em tempo real.
const BROADCAST_CAPACITY: usize = 128;

/// A primeira tela serializa o evento. As demais compartilham o mesmo buffer.
pub struct Frame {
    message: WsMessage,
    compact_timer: Option<Utf8Bytes>,
    text: OnceLock<Option<Utf8Bytes>>,
}

impl Frame {
    pub fn text(&self, compact: bool) -> Option<Utf8Bytes> {
        if compact && let Some(text) = &self.compact_timer {
            return Some(text.clone());
        }
        self.text
            .get_or_init(|| {
                serde_json::to_string(&self.message)
                    .map(Into::into)
                    .map_err(|err| tracing::error!("Falha ao codificar evento: {err}"))
                    .ok()
            })
            .clone()
    }
}

#[derive(Clone)]
pub struct Events(broadcast::Sender<Arc<Frame>>);

impl Events {
    fn timer_tick(&self, presentation: PresentationState) {
        if self.0.receiver_count() == 0 {
            return;
        }
        let compact_timer = serde_json::to_string(&WsMessage::TimerUpdated {
            timer: presentation.timer.clone(),
        })
        .ok()
        .map(Into::into);
        let _ = self.0.send(Arc::new(Frame {
            message: WsMessage::StateUpdated { presentation },
            compact_timer,
            text: OnceLock::new(),
        }));
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Frame>> {
        self.0.subscribe()
    }

    pub fn send(
        &self,
        message: WsMessage,
    ) -> Result<usize, broadcast::error::SendError<Arc<Frame>>> {
        self.0.send(Arc::new(Frame {
            message,
            compact_timer: None,
            text: OnceLock::new(),
        }))
    }
}

/// Trabalho do consumidor de auditoria dos comandos ao vivo.
enum Audit {
    Record(CreateActionLog, String),
    Flush(tokio::sync::oneshot::Sender<()>),
}

#[derive(Clone)]
pub struct AppState {
    audit: tokio::sync::mpsc::Sender<Audit>,
    pub session: SessionView,
    pub presentation: Arc<RwLock<PresentationState>>,
    pub media_items: Arc<RwLock<Vec<MediaItem>>>,
    pub active_setlist: Arc<RwLock<Option<Setlist>>>,
    pub outputs: Arc<RwLock<OutputsConfig>>,
    pub connections: Arc<RwLock<Vec<ClientConnection>>>,
    pub broadcast_tx: Events,
    pub catalog_reader: Option<Arc<tokio::sync::Mutex<op_db::Database>>>,
    pub db: Option<Arc<tokio::sync::Mutex<op_db::Database>>>,
    pub http_client: reqwest::Client,
    pub updater: crate::updater::SharedUpdater,
    pub metrics: Arc<tokio::sync::Mutex<crate::metrics::MetricsCollector>>,
}

impl AppState {
    /// Inicializa o estado com itens de demonstração, canal de transmissão e conexão com banco.
    pub fn new(
        session: SessionView,
        outputs: OutputsConfig,
        mut db: Option<op_db::Database>,
    ) -> Self {
        let broadcast_tx = Events(broadcast::channel(BROADCAST_CAPACITY).0);
        let sample_media = create_sample_media();

        let mut initial_setlist = Setlist {
            id: "setlist-default".into(),
            title: "Culto Principal".into(),
            description: Some("Repertório e programação principal do culto".into()),
            wallpaper_path: Some("/api/media/files/wallpapers/dark-ambient.svg".into()),
            wallpaper_mode: Some("cover".into()),
            items: sample_media.clone(),
            is_active: true,
            created_at: "".into(),
            updated_at: "".into(),
        };

        let mut lyrics_bg =
            Some("css:none|linear-gradient(135deg, #022c22 0%, #064e3b 50%, #021a14 100%)".into());
        let mut lyrics_mode = Some("cover".into());

        if let Some(ref mut db_conn) = db {
            if let Ok(Some(saved_bg)) = db_conn.get_setting("lyrics_background_path") {
                lyrics_bg = Some(saved_bg);
            }
            if let Ok(Some(saved_mode)) = db_conn.get_setting("lyrics_background_mode") {
                lyrics_mode = Some(saved_mode);
            }
        }

        let mut initial_presentation = PresentationState {
            active_setlist_id: Some(initial_setlist.id.clone()),
            wallpaper_path: initial_setlist.wallpaper_path.clone(),
            wallpaper_mode: initial_setlist.wallpaper_mode.clone(),
            setlist_wallpaper_path: initial_setlist.wallpaper_path.clone(),
            setlist_wallpaper_mode: initial_setlist.wallpaper_mode.clone(),
            lyrics_background_path: lyrics_bg,
            lyrics_background_mode: lyrics_mode,
            ..Default::default()
        };

        let mut initial_items = sample_media;

        // Se houver banco de dados, recupera a setlist ativa ou persiste a inicial
        if let Some(ref mut db_conn) = db {
            if let Ok(Some(active)) = db_conn.get_active_setlist() {
                initial_presentation.active_setlist_id = Some(active.id.clone());
                initial_presentation.wallpaper_path = active.wallpaper_path.clone();
                initial_presentation.wallpaper_mode = active.wallpaper_mode.clone();
                initial_presentation.setlist_wallpaper_path = active.wallpaper_path.clone();
                initial_presentation.setlist_wallpaper_mode = active.wallpaper_mode.clone();
                initial_items = active.items.clone();
                initial_setlist = active;
            } else {
                let _ = db_conn.save_setlist(&initial_setlist);
            }
        }

        let updater = Arc::new(RwLock::new(crate::updater::UpdaterState::default()));

        let (audit, mut pending) = tokio::sync::mpsc::channel(256);
        let catalog_reader = db
            .as_ref()
            .filter(|db| db.path().is_file())
            .and_then(|db| {
                db.open_reader()
                    .map_err(|err| tracing::warn!("Usando conexão principal para buscas: {err}"))
                    .ok()
            })
            .map(|reader| Arc::new(tokio::sync::Mutex::new(reader)));
        let db = db.map(|d| Arc::new(tokio::sync::Mutex::new(d)));
        let writer = db.clone();
        let events = broadcast_tx.clone();
        tokio::spawn(async move {
            while let Some(job) = pending.recv().await {
                match job {
                    Audit::Flush(done) => {
                        let _ = done.send(());
                    }
                    Audit::Record(entry, timestamp) => {
                        let Some(db) = writer.clone() else { continue };
                        match tokio::task::spawn_blocking(move || {
                            db.blocking_lock().insert_action_log_at(&entry, timestamp)
                        })
                        .await
                        {
                            Ok(Ok(log)) => {
                                let _ = events.send(WsMessage::ActionLogged { log });
                            }
                            Ok(Err(err)) => tracing::error!("Falha ao gravar auditoria: {err}"),
                            Err(err) => tracing::error!("Falha na tarefa de auditoria: {err}"),
                        }
                    }
                }
            }
        });
        let app_state = Self {
            catalog_reader,
            audit,
            session,
            presentation: Arc::new(RwLock::new(initial_presentation)),
            media_items: Arc::new(RwLock::new(initial_items)),
            active_setlist: Arc::new(RwLock::new(Some(initial_setlist))),
            outputs: Arc::new(RwLock::new(outputs)),
            connections: Arc::new(RwLock::new(Vec::new())),
            broadcast_tx,
            db,
            http_client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap_or_default(),
            updater,
            metrics: Arc::new(tokio::sync::Mutex::new(
                crate::metrics::MetricsCollector::new(),
            )),
        };

        // Task de verificação automática de updates em segundo plano
        let updater_client = app_state.http_client.clone();
        let updater_ref = app_state.updater.clone();
        let current_ver = op_core::VERSION.to_string();
        tokio::spawn(async move {
            // Aguarda 3 segundos após o boot para não competir com a inicialização
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            if let Ok(info) = crate::updater::check_for_updates(&updater_client, &current_ver).await
            {
                if info.update_available {
                    tracing::info!(
                        "★ Nova versão do OpenPresenter disponível: v{} (atual: v{})",
                        info.latest_version,
                        info.current_version
                    );
                }
                let mut st = updater_ref.write().await;
                st.last_check = Some(info);
            }
        });

        // Task leve de cronômetro global em segundo plano
        let timer_runner = app_state.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
            loop {
                interval.tick().await;
                timer_runner.tick_timer().await;
            }
        });

        app_state
    }

    /// Resolve o diretório raiz de mídias a partir da sessão ativa ou do sistema padrão.
    pub fn resolve_media_dir(&self) -> std::path::PathBuf {
        if !self.session.media_path.is_empty() {
            std::path::PathBuf::from(&self.session.media_path)
        } else {
            crate::session::resolve_media_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("media"))
        }
    }

    /// Adiciona ou atualiza um item na lista de mídias (Setlist) e transmite o novo estado via WebSocket.
    pub async fn add_media_item(&self, item: MediaItem) {
        let mut items = self.media_items.write().await;
        if let Some(existing) = items.iter_mut().find(|m| m.id == item.id) {
            *existing = item;
        } else {
            items.push(item);
        }
        let all_items = items.clone();
        drop(items);

        // Atualiza a setlist em memória e banco
        self.sync_active_setlist_items(&all_items).await;

        let pres = self.presentation.read().await.clone();
        let _ = self.broadcast_tx.send(WsMessage::SyncState {
            presentation: pres,
            media_items: all_items,
        });
    }

    /// Remove um item da setlist ativa.
    pub async fn remove_media_item(&self, item_id: &str) -> bool {
        let mut items = self.media_items.write().await;
        let original_len = items.len();
        items.retain(|m| m.id != item_id);
        let removed = items.len() < original_len;
        let all_items = items.clone();
        drop(items);

        if removed {
            // Se o item removido estava sendo apresentado, encerra a apresentação
            let mut pres = self.presentation.write().await;
            if pres.active_media_id.as_deref() == Some(item_id) {
                pres.active_media_id = None;
                pres.active_slide_index = None;
                pres.display_mode = DisplayMode::ClearText;
                pres.wallpaper_path = pres.setlist_wallpaper_path.clone();
                pres.wallpaper_mode = pres.setlist_wallpaper_mode.clone();
            }
            let updated_pres = pres.clone();
            drop(pres);

            self.sync_active_setlist_items(&all_items).await;

            let _ = self.broadcast_tx.send(WsMessage::SyncState {
                presentation: updated_pres,
                media_items: all_items,
            });
        }

        removed
    }

    /// Limpa todos os itens da setlist ativa.
    pub async fn clear_active_setlist_items(&self) {
        let mut items = self.media_items.write().await;
        items.clear();
        drop(items);

        // Se havia algum item sendo apresentado, encerra a apresentação
        let mut pres = self.presentation.write().await;
        if pres.active_media_id.is_some() {
            pres.active_media_id = None;
            pres.active_slide_index = None;
            pres.display_mode = DisplayMode::ClearText;
            pres.wallpaper_path = pres.setlist_wallpaper_path.clone();
            pres.wallpaper_mode = pres.setlist_wallpaper_mode.clone();
        }
        let updated_pres = pres.clone();
        drop(pres);

        self.sync_active_setlist_items(&[]).await;

        let active_setlist = self.active_setlist.read().await.clone();

        let _ = self.broadcast_tx.send(WsMessage::SyncState {
            presentation: updated_pres,
            media_items: Vec::new(),
        });

        if let Some(s) = active_setlist {
            let _ = self
                .broadcast_tx
                .send(WsMessage::SetlistUpdated { setlist: s });
        }
    }

    /// Reordena os itens da setlist ativa (ou move um item para o topo).
    pub async fn reorder_media_items(&self, items: Vec<MediaItem>) {
        let mut current_items = self.media_items.write().await;
        *current_items = items.clone();
        drop(current_items);

        self.sync_active_setlist_items(&items).await;

        let pres = self.presentation.read().await.clone();
        let _ = self.broadcast_tx.send(WsMessage::SyncState {
            presentation: pres,
            media_items: items,
        });
    }

    /// Renomeia um item da setlist ativa.
    pub async fn rename_media_item(&self, item_id: &str, new_title: &str) -> bool {
        let mut items = self.media_items.write().await;
        let mut found = false;
        for item in items.iter_mut() {
            if item.id == item_id {
                item.title = new_title.to_string();
                found = true;
                break;
            }
        }
        let all_items = items.clone();
        drop(items);

        if found {
            self.sync_active_setlist_items(&all_items).await;

            let pres = self.presentation.read().await.clone();
            let _ = self.broadcast_tx.send(WsMessage::SyncState {
                presentation: pres,
                media_items: all_items,
            });
        }

        found
    }

    /// Troca a Setlist ativa.
    pub async fn switch_active_setlist(&self, setlist_id: &str) -> Option<Setlist> {
        let db_opt = self.db.as_ref()?;
        let mut db = db_opt.lock().await;

        if db.set_active_setlist(setlist_id).is_err() {
            return None;
        }

        let setlist = db.get_active_setlist().ok()??;
        drop(db);

        // Atualiza memória
        let mut active_ref = self.active_setlist.write().await;
        *active_ref = Some(setlist.clone());
        drop(active_ref);

        let mut items_ref = self.media_items.write().await;
        *items_ref = setlist.items.clone();
        drop(items_ref);

        let mut pres = self.presentation.write().await;
        pres.active_setlist_id = Some(setlist.id.clone());
        pres.setlist_wallpaper_path = setlist.wallpaper_path.clone();
        pres.setlist_wallpaper_mode = setlist.wallpaper_mode.clone();
        if pres.active_media_id.is_none() {
            pres.wallpaper_path = setlist.wallpaper_path.clone();
            pres.wallpaper_mode = setlist.wallpaper_mode.clone();
        }
        let updated_pres = pres.clone();
        drop(pres);

        let _ = self.broadcast_tx.send(WsMessage::SyncState {
            presentation: updated_pres,
            media_items: setlist.items.clone(),
        });
        let _ = self.broadcast_tx.send(WsMessage::SetlistUpdated {
            setlist: setlist.clone(),
        });

        Some(setlist)
    }

    /// Recarrega todo o estado em memória a partir do banco de dados (após uma restauração de backup)
    /// e notifica as saídas e clientes conectados.
    pub async fn reload_from_database(&self) {
        if let Some(ref db_mutex) = self.db {
            let db = db_mutex.lock().await;

            // 1. Recarrega setlist ativa ou padrão
            if let Ok(Some(active)) = db.get_active_setlist() {
                *self.active_setlist.write().await = Some(active.clone());
                *self.media_items.write().await = active.items.clone();

                let mut pres = self.presentation.write().await;
                pres.active_setlist_id = Some(active.id.clone());
                pres.setlist_wallpaper_path = active.wallpaper_path.clone();
                pres.setlist_wallpaper_mode = active.wallpaper_mode.clone();
                if pres.wallpaper_path.is_none() {
                    pres.wallpaper_path = active.wallpaper_path.clone();
                    pres.wallpaper_mode = active.wallpaper_mode.clone();
                }
            }

            // 2. Recarrega papéis de parede de letras e configurações
            if let Ok(Some(saved_bg)) = db.get_setting("lyrics_background_path") {
                self.presentation.write().await.lyrics_background_path = Some(saved_bg);
            }
            if let Ok(Some(saved_mode)) = db.get_setting("lyrics_background_mode") {
                self.presentation.write().await.lyrics_background_mode = Some(saved_mode);
            }

            // 3. Recarrega saídas
            if let Ok(outputs) = db.load_outputs() {
                *self.outputs.write().await = outputs;
            }
        }

        // 4. Notifica todas as saídas e telas conectadas via WebSocket
        let pres = self.presentation.read().await.clone();
        let items = self.media_items.read().await.clone();
        let _ = self.broadcast_tx.send(WsMessage::SyncState {
            presentation: pres,
            media_items: items,
        });
        let _ = self
            .broadcast_tx
            .send(WsMessage::ReloadClients { target: None });
    }

    /// Sincroniza a lista de itens com a setlist ativa no banco.
    async fn sync_active_setlist_items(&self, items: &[MediaItem]) {
        let mut active = self.active_setlist.write().await;
        if let Some(ref mut s) = *active {
            s.items = items.to_vec();
            if let Some(ref db_opt) = self.db {
                let mut db = db_opt.lock().await;
                let _ = db.save_setlist(s);
            }
        }
    }

    /// Dispara um slide específico de uma mídia para o modo ao vivo.
    pub async fn select_slide(&self, media_id: String, slide_index: usize) -> PresentationState {
        let media_item = {
            let items = self.media_items.read().await;
            items.iter().find(|m| m.id == media_id).cloned()
        };

        let mut state = self.presentation.write().await;
        if state.quick_media.as_ref().is_some_and(|q| q.id != media_id) {
            state.quick_media = None;
        }

        let media = media_item.or_else(|| {
            state
                .quick_media
                .as_ref()
                .filter(|m| m.id == media_id)
                .cloned()
        });

        if let Some(ref m) = media {
            if m.kind == MediaKind::Timer {
                let dur = m
                    .slides
                    .get(slide_index)
                    .or_else(|| m.slides.first())
                    .and_then(|s| s.content.trim().parse::<i64>().ok())
                    .unwrap_or(300);
                state.timer.duration_seconds = dur;
                state.timer.remaining_seconds = dur;
                state.timer.label = Some(m.title.clone());
                state.timer.stage_message = m
                    .slides
                    .get(slide_index)
                    .or_else(|| m.slides.first())
                    .and_then(|s| s.lower_content.clone());
                state.timer.running = true;
                state.timer.allow_overtime = false;
                state.wallpaper_path = state.setlist_wallpaper_path.clone();
                state.wallpaper_mode = state.setlist_wallpaper_mode.clone();
            } else if m.kind == MediaKind::Image
                || m.kind == MediaKind::Video
                || m.kind == MediaKind::Audio
            {
                state.wallpaper_path = state.setlist_wallpaper_path.clone();
                state.wallpaper_mode = state.setlist_wallpaper_mode.clone();
            } else {
                state.wallpaper_path = state.lyrics_background_path.clone();
                state.wallpaper_mode = state.lyrics_background_mode.clone();
            }
        } else {
            state.wallpaper_path = state.lyrics_background_path.clone();
            state.wallpaper_mode = state.lyrics_background_mode.clone();
        }

        state.active_media_id = Some(media_id);
        state.active_slide_index = Some(slide_index);
        state.display_mode = DisplayMode::Live;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Altera o modo de exibição (Live, Blackout, ClearText).
    pub async fn set_display_mode(&self, mode: DisplayMode) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.display_mode = mode;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Para ou cancela a apresentação ativa, limpando qualquer mídia e slide ao vivo
    /// e restaurando o papel de parede do setlist.
    ///
    /// Observação: O cronômetro de palco (stage timer / item de timer) NÃO é resetado nem
    /// interrompido aqui; ele permanece ativo no palco até controle explícito pelos botões do painel.
    pub async fn stop_presentation(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.active_media_id = None;
        state.active_slide_index = None;
        state.quick_media = None;
        state.audio = None;
        state.display_mode = DisplayMode::Live;
        // Ao cancelar apresentação, volta ao plano de fundo do setlist
        state.wallpaper_path = state.setlist_wallpaper_path.clone();
        state.wallpaper_mode = state.setlist_wallpaper_mode.clone();
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Atualiza o fundo da apresentação de letras e sincroniza o estado.
    pub async fn set_wallpaper(
        &self,
        path: Option<String>,
        mode: Option<String>,
    ) -> PresentationState {
        let mut state = self.presentation.write().await;
        // Atualiza o background padrão de apresentação das letras
        state.lyrics_background_path = path.clone();
        if let Some(ref m) = mode {
            state.lyrics_background_mode = Some(m.clone());
        }
        // Se houver apresentação ao vivo, atualiza o fundo no ar imediatamente
        if state.active_media_id.is_some() {
            state.wallpaper_path = path.clone();
            if let Some(ref m) = mode {
                state.wallpaper_mode = Some(m.clone());
            }
        }
        let updated = state.clone();
        drop(state);

        // Salva a preferência nas configurações do banco de dados
        if let Some(ref db_opt) = self.db {
            let db = db_opt.lock().await;
            if let Some(ref p) = path {
                let _ = db.set_setting("lyrics_background_path", p);
            }
            if let Some(ref m) = mode {
                let _ = db.set_setting("lyrics_background_mode", m);
            }
        }

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Alterna o modo Blackout (tela preta total).
    pub async fn toggle_blackout(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        if state.display_mode == DisplayMode::Blackout {
            state.display_mode = DisplayMode::Live;
        } else {
            state.display_mode = DisplayMode::Blackout;
        }
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Alterna o modo Limpar Texto (fundo mantido, sem texto).
    pub async fn toggle_clear_text(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        if state.display_mode == DisplayMode::ClearText {
            state.display_mode = DisplayMode::Live;
        } else {
            state.display_mode = DisplayMode::ClearText;
        }
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Registra ou atualiza uma conexão ativa de cliente WebSocket.
    pub async fn add_or_update_connection(
        &self,
        id: &str,
        ip: &str,
        route: &str,
        client_type: &str,
        instance_id: Option<String>,
        device_info: Option<String>,
    ) {
        let mut conns = self.connections.write().await;
        let mut is_new = false;
        if let Some(existing) = conns.iter_mut().find(|c| c.id == id) {
            existing.route = route.to_string();
            existing.client_type = client_type.to_string();
            if instance_id.is_some() {
                existing.instance_id = instance_id.clone();
            }
            if device_info.is_some() {
                existing.device_info = device_info.clone();
            }
        } else {
            is_new = true;
            let now = chrono::Local::now().format("%H:%M:%S").to_string();
            conns.push(ClientConnection {
                id: id.to_string(),
                ip: ip.to_string(),
                route: route.to_string(),
                client_type: client_type.to_string(),
                connected_at: now,
                instance_id: instance_id.clone(),
                device_info: device_info.clone(),
            });
        }
        let list = conns.clone();
        drop(conns);

        let _ = self
            .broadcast_tx
            .send(WsMessage::ConnectionsUpdated { connections: list });

        if is_new {
            let label = device_info.as_deref().unwrap_or(client_type);
            let details = format!(
                "Dispositivo conectado: {} ({}) na rota {}",
                label, ip, route
            );
            self.log_action_custom(CreateActionLog {
                action: "client_connected".to_string(),
                category: "connections".to_string(),
                details,
                instance_id,
                client_type: Some(client_type.to_string()),
                device_info,
                ip_address: Some(ip.to_string()),
            })
            .await;
        }
    }

    /// Remove uma conexão ativa de cliente WebSocket.
    pub async fn remove_connection(&self, id: &str) {
        let mut conns = self.connections.write().await;
        let removed = conns.iter().find(|c| c.id == id).cloned();
        conns.retain(|c| c.id != id);
        let list = conns.clone();
        drop(conns);

        let _ = self
            .broadcast_tx
            .send(WsMessage::ConnectionsUpdated { connections: list });

        if let Some(c) = removed {
            let label = c.device_info.as_deref().unwrap_or(&c.client_type);
            let details = format!("Dispositivo desconectado: {} ({})", label, c.ip);
            self.log_action("client_disconnected", "connections", &details, Some(&c))
                .await;
        }
    }

    /// Retorna os dados de uma conexão específica se ela existir.
    pub async fn get_connection_info(&self, id: &str) -> Option<ClientConnection> {
        let conns = self.connections.read().await;
        conns.iter().find(|c| c.id == id).cloned()
    }

    /// Grava uma ação no histórico auditável e transmite notificação WebSocket em tempo real a partir de uma conexão opcional.
    pub async fn log_action(
        &self,
        action: &str,
        category: &str,
        details: &str,
        conn: Option<&ClientConnection>,
    ) -> Option<ActionLog> {
        self.log_action_custom(Self::action_entry(action, category, details, conn))
            .await
    }

    pub async fn queue_live_action(
        &self,
        action: &str,
        category: &str,
        details: &str,
        conn: Option<&ClientConnection>,
    ) {
        let entry = Self::action_entry(action, category, details, conn);
        if self
            .audit
            .send(Audit::Record(entry, chrono::Local::now().to_rfc3339()))
            .await
            .is_err()
        {
            tracing::error!("Fila de auditoria indisponível");
        }
    }

    pub async fn flush_audit(&self) {
        let (done, wait) = tokio::sync::oneshot::channel();
        if self.audit.send(Audit::Flush(done)).await.is_err() || wait.await.is_err() {
            tracing::error!("Falha ao aguardar auditoria");
        }
    }

    fn action_entry(
        action: &str,
        category: &str,
        details: &str,
        conn: Option<&ClientConnection>,
    ) -> CreateActionLog {
        CreateActionLog {
            action: action.to_string(),
            category: category.to_string(),
            details: details.to_string(),
            instance_id: conn.and_then(|c| c.instance_id.clone()),
            client_type: conn.map(|c| c.client_type.clone()),
            device_info: conn.and_then(|c| c.device_info.clone()),
            ip_address: conn.map(|c| c.ip.clone()),
        }
    }

    /// Grava uma ação com dados estruturados completos e transmite notificação WebSocket.
    pub async fn log_action_custom(&self, create_log: CreateActionLog) -> Option<ActionLog> {
        let saved = if let Some(ref db_opt) = self.db {
            let mut db = db_opt.lock().await;
            db.insert_action_log(&create_log).ok()
        } else {
            None
        };

        if let Some(ref log) = saved {
            let _ = self
                .broadcast_tx
                .send(WsMessage::ActionLogged { log: log.clone() });
        }

        saved
    }

    /// Retorna os logs auditáveis com paginação e filtro opcional por categoria.
    pub async fn get_action_logs(
        &self,
        limit: usize,
        offset: usize,
        category: Option<&str>,
    ) -> Vec<ActionLog> {
        if let Some(ref db_opt) = self.db {
            let db = db_opt.lock().await;
            db.list_action_logs(limit, offset, category)
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    /// Limpa todo o histórico de logs auditáveis.
    pub async fn clear_action_logs(&self) -> bool {
        if let Some(ref db_opt) = self.db {
            let mut db = db_opt.lock().await;
            db.clear_action_logs().is_ok()
        } else {
            false
        }
    }

    /// Retorna a lista atual de conexões ativas.
    pub async fn get_connections(&self) -> Vec<ClientConnection> {
        self.connections.read().await.clone()
    }

    /// Atualiza status de conexão de uma tela.
    pub async fn set_connection(&self, client_type: &str, connected: bool) {
        let mut state = self.presentation.write().await;
        match client_type {
            "public" => state.public_connected = connected,
            "stage" => state.stage_connected = connected,
            _ => return,
        }
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated,
        });
    }

    /// Inicia a contagem do timer global.
    pub async fn start_timer(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.timer.running = true;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Pausa o timer global.
    pub async fn pause_timer(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.timer.running = false;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Reinicia o timer ao tempo original.
    pub async fn reset_timer(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.timer.remaining_seconds = state.timer.duration_seconds;
        state.timer.running = false;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Configura a duração, rótulo e permissão de overtime do timer.
    pub async fn set_timer(
        &self,
        duration_seconds: i64,
        label: Option<String>,
        allow_overtime: Option<bool>,
    ) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.timer.duration_seconds = duration_seconds;
        state.timer.remaining_seconds = duration_seconds;
        if let Some(l) = label {
            state.timer.label = Some(l);
        }
        if let Some(ao) = allow_overtime {
            state.timer.allow_overtime = ao;
        }
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Ativa ou desativa a contagem de overtime negativo após 00:00.
    pub async fn set_timer_overtime(&self, allow: bool) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.timer.allow_overtime = allow;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Apresenta uma mídia avulsa (ex: imagem, texto bíblico ou anúncio rápido) ao vivo instantaneamente,
    /// sem persistir na setlist permanente do banco de dados, posicionando no slide indicado.
    pub async fn quick_present_media_with_slide(
        &self,
        item: MediaItem,
        slide_index: usize,
    ) -> PresentationState {
        let target_idx = if slide_index < item.slides.len() {
            slide_index
        } else {
            0
        };

        let mut state = self.presentation.write().await;
        state.active_media_id = Some(item.id.clone());
        state.active_slide_index = Some(target_idx);
        state.quick_media = Some(item.clone());
        state.display_mode = DisplayMode::Live;
        if item.kind == op_core::MediaKind::Timer {
            let dur = item
                .slides
                .get(target_idx)
                .or_else(|| item.slides.first())
                .and_then(|s| s.content.trim().parse::<i64>().ok())
                .unwrap_or(300);
            state.timer.duration_seconds = dur;
            state.timer.remaining_seconds = dur;
            state.timer.label = Some(item.title.clone());
            state.timer.stage_message = item
                .slides
                .get(target_idx)
                .or_else(|| item.slides.first())
                .and_then(|s| s.lower_content.clone());
            state.timer.running = true;
            state.timer.allow_overtime = false;
            state.wallpaper_path = state.setlist_wallpaper_path.clone();
            state.wallpaper_mode = state.setlist_wallpaper_mode.clone();
        } else if item.kind != op_core::MediaKind::Image
            && item.kind != op_core::MediaKind::Video
            && item.kind != op_core::MediaKind::Audio
        {
            state.wallpaper_path = state.lyrics_background_path.clone();
            state.wallpaper_mode = state.lyrics_background_mode.clone();
        } else {
            state.wallpaper_path = state.setlist_wallpaper_path.clone();
            state.wallpaper_mode = state.setlist_wallpaper_mode.clone();
        }
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Atualiza o status de reprodução de áudio ativo para exibição no palco e telas.
    pub async fn update_audio_playback(
        &self,
        is_playing: bool,
        current_time_seconds: i64,
        duration_seconds: i64,
        title: String,
        artist_or_ref: Option<String>,
    ) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.audio = Some(op_core::AudioPlaybackState {
            is_playing,
            current_time_seconds,
            duration_seconds,
            title,
            artist_or_ref,
        });
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Limpa o status de reprodução de áudio ativo.
    pub async fn clear_audio_playback(&self) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.audio = None;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Apresenta uma mídia avulsa ao vivo iniciando pelo primeiro slide (índice 0).
    #[allow(dead_code)]
    pub async fn quick_present_media(&self, item: MediaItem) -> PresentationState {
        self.quick_present_media_with_slide(item, 0).await
    }

    /// Define a mensagem para o palco (Stage Message).
    pub async fn set_stage_message(&self, message: Option<String>) -> PresentationState {
        let mut state = self.presentation.write().await;
        state.timer.stage_message = message;
        let updated = state.clone();
        drop(state);

        let _ = self.broadcast_tx.send(WsMessage::StateUpdated {
            presentation: updated.clone(),
        });

        updated
    }

    /// Decrementa 1 segundo caso o timer esteja em execução.
    /// Para automaticamente em 00:00 a menos que allow_overtime seja verdadeiro.
    pub async fn tick_timer(&self) {
        let mut state = self.presentation.write().await;
        if state.timer.running {
            if state.timer.remaining_seconds <= 1 && !state.timer.allow_overtime {
                state.timer.remaining_seconds = 0;
                state.timer.running = false;
                state.timer.stage_message = None;
            } else {
                state.timer.remaining_seconds -= 1;
            }
            let updated = state.clone();
            drop(state);

            self.broadcast_tx.timer_tick(updated);
        }
    }
}

/// Cria o acervo de demonstração inicial com louvores, bíblia e avisos (estilo Holyrics e ProPresenter).
fn create_sample_media() -> Vec<MediaItem> {
    vec![
        MediaItem {
            id: "song-1".into(),
            title: "Porque Ele Vive".into(),
            artist_or_ref: Some("Harpa Cristã / Tradicional".into()),
            kind: MediaKind::Song,
            slides: vec![
                Slide::new(
                    "s1-1",
                    "Verso 1",
                    "Deus enviou Seu Filho amado\nPara morrer em meu lugar\nNa cruz pagou por meus pecados\nMas o sepulcro vazio está",
                ),
                Slide::new(
                    "s1-2",
                    "Refrão",
                    "Porque Ele vive, posso crer no amanhã\nPorque Ele vive, temor não há\nMas eu bem sei, eu sei, que a minha vida\nEstá nas mãos de meu Jesus, que vivo está",
                ),
                Slide::new(
                    "s1-3",
                    "Verso 2",
                    "E quando, enfim, chegar a hora\nEm que a morte enfrentarei\nSem medo, então, terei vitória\nIrei à glória, ao meu Jesus que vivo está",
                ),
                Slide::new(
                    "s1-4",
                    "Refrão Final",
                    "Porque Ele vive, posso crer no amanhã\nPorque Ele vive, temor não há\nMas eu bem sei, eu sei, que a minha vida\nEstá nas mãos de meu Jesus, que vivo está",
                ),
            ],
            align_h: None,
            align_v: None,
            lower_image_url: None,
            audio_url: None,
        },
        MediaItem {
            id: "song-2".into(),
            title: "Graça Maravilhosa".into(),
            artist_or_ref: Some("John Newton / Harpa".into()),
            kind: MediaKind::Song,
            slides: vec![
                Slide::new(
                    "s2-1",
                    "Verso 1",
                    "Graça maravilhosa, tão doce o som\nQue salvou um pecador como eu\nEstava cego, agora eu vejo\nPerdido estava, mas me achou",
                ),
                Slide::new(
                    "s2-2",
                    "Refrão",
                    "Minhas cadeias foram quebradas\nLivre estou, livre estou\nE como um rio Sua graça flui\nAmor sem fim, graça sem par",
                ),
                Slide::new(
                    "s2-3",
                    "Verso 2",
                    "O Senhor prometeu o bem para mim\nSua palavra garante a minha esperança\nEle será meu escudo e porção\nEnquanto a vida durar",
                ),
            ],
            align_h: None,
            align_v: None,
            lower_image_url: None,
            audio_url: None,
        },
        MediaItem {
            id: "bible-1".into(),
            title: "Salmos 23:1-4".into(),
            artist_or_ref: Some("Antigo Testamento".into()),
            kind: MediaKind::Scripture,
            slides: vec![
                Slide::new(
                    "b1-1",
                    "Salmos 23:1",
                    "O Senhor é o meu pastor;\nnada me faltará.",
                ),
                Slide::new(
                    "b1-2",
                    "Salmos 23:2",
                    "Deitar-me faz em verdes pastos,\nguia-me mansamente a águas tranquilas.",
                ),
                Slide::new(
                    "b1-3",
                    "Salmos 23:3",
                    "Refrigera a minha alma;\nguia-me pelas veredas da justiça,\npor amor do seu nome.",
                ),
                Slide::new(
                    "b1-4",
                    "Salmos 23:4",
                    "Ainda que eu andasse pelo vale da sombra da morte,\nnão temeria mal algum, porque tu estás comigo;\na tua vara e o teu cajado me consolam.",
                ),
            ],
            align_h: None,
            align_v: None,
            lower_image_url: None,
            audio_url: None,
        },
        MediaItem {
            id: "notice-1".into(),
            title: "Boas-vindas e Comunicados".into(),
            artist_or_ref: Some("Avisos da Semana".into()),
            kind: MediaKind::Announcement,
            slides: vec![
                Slide::new(
                    "n1-1",
                    "Boas-vindas",
                    "Sejam bem-vindos à Casa do Senhor!\nUma noite de louvor, comunhão e palavra.",
                ),
                Slide::new(
                    "n1-2",
                    "Culto de Oração",
                    "Quarta-feira às 19h30:\nReunião de Oração e Estudo Bíblico.\nParticipe conosco!",
                ),
                Slide::new(
                    "n1-3",
                    "Escola Bíblica",
                    "Domingo às 09h00:\nEscola Bíblica Dominical para todas as idades.\nTraga sua família!",
                ),
            ],
            align_h: None,
            align_v: None,
            lower_image_url: None,
            audio_url: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}

    #[test]
    fn test_app_state_is_send_and_sync() {
        assert_send::<AppState>();
        assert_sync::<AppState>();
    }
}
