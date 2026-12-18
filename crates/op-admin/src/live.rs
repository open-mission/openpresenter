//! Operações ao vivo compartilhadas pelos adaptadores HTTP e WebSocket.
use crate::state::AppState;
use op_core::{ClientConnection, DisplayMode, MediaItem, MediaKind, PresentationState};

pub enum LiveCommand {
    Slide(String, usize),
    Mode(DisplayMode),
    Stop,
    StartTimer,
    PauseTimer,
    ResetTimer,
    Quick(MediaItem, usize),
    Stage(Option<String>),
}

impl AppState {
    pub async fn execute_live(
        &self,
        command: LiveCommand,
        origin: Option<&ClientConnection>,
    ) -> PresentationState {
        use LiveCommand::*;
        let (updated, action, category, details) = match command {
            Slide(id, index) => {
                let text = format!(
                    "Slide {} selecionado na mídia '{}'",
                    index.saturating_add(1),
                    id
                );
                (
                    self.select_slide(id, index).await,
                    "slide_change",
                    "presentation",
                    text,
                )
            }
            Mode(mode) => {
                let label = match mode {
                    DisplayMode::Live => "Ao Vivo",
                    DisplayMode::Blackout => "Blackout (Tela Preta)",
                    DisplayMode::ClearText => "Texto Oculto (Papel de Parede)",
                };
                (
                    self.set_display_mode(mode).await,
                    "display_mode_change",
                    "presentation",
                    format!("Modo de exibição alterado para {label}"),
                )
            }
            Stop => (
                self.stop_presentation().await,
                "presentation_stop",
                "presentation",
                "Apresentação parada".into(),
            ),
            StartTimer => (
                self.start_timer().await,
                "timer_start",
                "timer",
                "Cronômetro iniciado".into(),
            ),
            PauseTimer => (
                self.pause_timer().await,
                "timer_pause",
                "timer",
                "Cronômetro pausado".into(),
            ),
            ResetTimer => (
                self.reset_timer().await,
                "timer_reset",
                "timer",
                "Cronômetro reiniciado".into(),
            ),
            Quick(item, index) => {
                let category = if item.kind == MediaKind::Scripture {
                    "bibles"
                } else {
                    "presentation"
                };
                let text = format!(
                    "Apresentação rápida de '{}' (slide {})",
                    item.title,
                    index.saturating_add(1)
                );
                (
                    self.quick_present_media_with_slide(item, index).await,
                    "quick_present_start",
                    category,
                    text,
                )
            }
            Stage(message) => {
                let text = match &message {
                    Some(m) if !m.trim().is_empty() => {
                        format!("Mensagem para o palco definida: '{m}'")
                    }
                    _ => "Mensagem para o palco removida".into(),
                };
                (
                    self.set_stage_message(message).await,
                    "stage_message_change",
                    "presentation",
                    text,
                )
            }
        };
        self.queue_live_action(action, category, &details, origin)
            .await;
        updated
    }
}
