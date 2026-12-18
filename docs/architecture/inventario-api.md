# Inventário de API HTTP e WebSocket

Inventário completo das superfícies HTTP (`crates/op-admin/src/routes.rs`, `api_docs.rs`, `static_files.rs`, `main.rs`) e WebSocket (`crates/op-admin/src/ws.rs`, `crates/op-core/src/lib.rs`) do OpenPresenter Minimal, com consumidores reais no repositório, classificação, proposta de permissão para `S1`/`S3` e aderência à especificação OpenAPI offline.

Referências: [Diagnóstico e critérios de aceite](../specs/2026-12-17-evolucao-arquitetura.md) · [Plano de evolução](../plans/2026-12-17-evolucao-arquitetura.md) · [Visão da arquitetura](overview.md).

---

## 1. Reconciliação de contagens (referência de 89 rotas e diferenças)

Na [spec de evolução](../specs/2026-12-17-evolucao-arquitetura.md), a contagem estática de referência apontou **89** caminhos iniciados em `/api/` em `routes.rs` e **25** chaves em `paths` de `api_docs.rs`. O levantamento método a método no código vigente reconcilia exatamente esses números:

| Métrica | Quantidade | Detalhamento |
|---|---|---|
| Chamadas `.route(...)` em `routes.rs::create_routes` | **94** | **89** caminhos distintos em `/api/*` + **5** caminhos fora de `/api/*` (`/docs`, `/scalar`, `/swagger`, `/docs/assets/{*path}`, `/media/{*subpath}`) |
| Operações HTTP `(método, caminho)` em `routes.rs` | **113** | **108** operações em `/api/*` + **5** operações fora de `/api/*` (16 caminhos têm métodos encadeados, somando 35 operações; 78 caminhos têm método único) |
| Rotas em `ws.rs::create_ws_router` | **1** | `GET /ws` (`ws_handler`) |
| Total de operações explícitas no roteador | **114** | 113 operações HTTP em `routes.rs` + `GET /ws` em `ws.rs` |
| Caminhos em `api_docs.rs::build_openapi_spec` | **25** | Todos em `/api/*`. **64** caminhos `/api/*` de `routes.rs` não constam no OpenAPI (além dos 5 caminhos não-`/api/*` e `/ws`) |
| Operações `(método, caminho)` no OpenAPI | **36** | **72** operações `/api/*` de `routes.rs` estão ausentes no OpenAPI (`71` dos 64 caminhos ausentes + `POST /api/setlists`, pois `/api/setlists` documenta apenas `GET`) |
| Cobertura de schemas nas 36 operações do OpenAPI | **22** tipadas / **14** parciais | 20 ops de `Teams` + 1 op de `/api/system/metrics` e GET de setlists têm `$ref`/schema; `/api/backup/export` declara `application/zip`; 13 ops não possuem schema de `requestBody`/resposta |
| Rotas implícitas / fallback em `main.rs` | **Exceções** | `.fallback(static_fallback_handler)` (SPA e assets embutidos/locais) + `CorsLayer` (`OPTIONS` preflight e `HEAD` automáticos do Axum) |

### Rotas encadeadas em `routes.rs` (16 caminhos → 35 operações)

Cada método abaixo tem linha própria nas tabelas da Seção 4:

- `/api/teams/departments` (`GET`, `POST`)
- `/api/teams/departments/{id}` (`GET`, `PUT`, `DELETE`)
- `/api/teams/members` (`GET`, `POST`)
- `/api/teams/members/{id}` (`GET`, `PUT`, `DELETE`)
- `/api/teams/rosters` (`GET`, `POST`)
- `/api/teams/rosters/{id}` (`GET`, `PUT`, `DELETE`)
- `/api/teams/rosters/{id}/items/{item_id}` (`PATCH`, `DELETE`)
- `/api/logs` (`GET`, `DELETE`)
- `/api/settings/{key}` (`GET`, `POST`)
- `/api/custom-items` (`GET`, `POST`)
- `/api/songs` (`GET`, `POST`)
- `/api/songs/{id}` (`GET`, `DELETE`)
- `/api/setlists` (`GET`, `POST`)
- `/api/setlists/{id}` (`GET`, `DELETE`)
- `/api/media/folders` (`GET`, `POST`)
- `/api/bibles/{id}` (`PUT`, `DELETE`)

---

## 2. Critérios de classificação, permissão proposta e observações gerais

### Classificação de escopo (status arquitetural)

- **Público**: superfície consumida por saídas de projeção, saúde/status mínimo do serviço ou integração externa documentada.
- **Interno**: operações operacionais e administrativas (mesa, operador autenticado ou voluntário em `/remote`).
- **Infraestrutura**: documentação offline (`/docs`, `/scalar`, `/swagger`, `/api/openapi.json`, assets), streaming de mídia, upgrade WebSocket, fallback SPA, telemetria de host/caminhos, atualização in-app, backup e reinício de processo.

### Papéis propostos (insumo para `S1`/`S3`)

> Estado vigente no código: **não há autenticação nem verificação de autorização no servidor** (`main.rs` escuta `0.0.0.0` com CORS irrestrito `AllowAny`). Os papéis abaixo representam a política proposta para `S1`/`S3`.

- **Aberto (Doc/SPA)**: assets estáticos, SPA e documentação offline local (ou protegida conforme política de rede LAN definida em `S1`).
- **Saúde (Mínimo)**: endpoint mínimo de healthcheck (`Dockerfile` usa `GET /api/status`; recomenda-se em `S1` separar `/api/health` ou omitir `session.db_path`/dados internos sem sessão).
- **Saída**: telas passivas (`/public`, `/stage`, `/lower-third`, Chromecast Web Receiver, OBS CEF). Deve acessar apenas estado de projeção necessário, settings visuais públicos, arquivos de mídia projetados e letra sob demanda — nunca credenciais, PINs ou lista de conexões.
- **Voluntário**: cliente autenticado no `/remote` sem PIN de operador. Pode consultar escala ativa, departamentos, membros (DTO sanitizado sem `pin`/`hash`), setlists, músicas e bíblias, e atualizar o próprio status de escala.
- **Operador**: operador na mesa ou `/remote` desbloqueado com PIN de operador. Controla projeção ao vivo, timer, áudio, setlists, músicas, bíblias e itens customizados.
- **Mesa**: administração local/privilegiada. Gerencia membros/departamentos/PINs, configurações globais (`app_settings`), pastas mapeadas no disco, logs, exclusão de arquivos/bíblias, backup, updater e reinício.

### Camadas globais e comportamento comum de erros

- **Camadas em `main.rs` e `routes.rs`**: `TraceLayer::new_for_http()`, `DefaultBodyLimit::max(128 MiB)` (com override para `1024 MiB` / `1 GiB` em `/api/backup/inspect` e `/api/backup/import`), `CorsLayer` (`AllowAny` origem/método/cabeçalho) e `cors_header_middleware`.
- **Erros de framework (Axum)**: rejeições de `Json<T>`, `Query<T>`, `Path<T>` ou limite de corpo retornam `400`, `413`, `415` ou `422` automaticamente antes do handler. As tabelas abaixo registram os códigos explícitos retornados por cada handler.
- **Divergência encontrada no frontend (`SettingsModal.svelte:421`)**: `loadMediaFolders()` chama `GET /api/media-folders`, rota inexistente no backend (`404`/fallback SPA); a rota real no backend é `GET /api/media/folders`.
- **Divergência de escrita em `Teams`**: os `POST` de criação em `Teams` retornam `201 Created`, mas `api_docs.rs` documenta `200`; `POST /api/songs` também retorna `201 Created` e o OpenAPI documenta `200`.
- **Exposição de segredo no contrato atual**: `GET /api/settings/remote_operator_pin` e `GET /api/teams/members` expõem PINs em texto claro, e `TeamMember`/`UpsertTeamMember` no OpenAPI documentam o campo `pin` (`api_docs.rs:557,576`).

---

## 3. Matriz completa de endpoints HTTP (`routes.rs`, `ws.rs` e `static_files.rs`)

### 3.1 Documentação Offline e OpenAPI (5 operações)

| Método | Caminho | Handler (`op-admin`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/openapi.json` | `api_docs::get_openapi_spec` | Infraestrutura | — | `200 Json<Value>` | `AboutTab.svelte`, `/docs`, `/scalar`, `/swagger` | Aberto (Doc/SPA) | Não |
| `GET` | `/docs` | `api_docs::scalar_handler` | Infraestrutura | — | `200 Html<String>` (Scalar offline) | `AboutTab.svelte`, `TeamsHeader.svelte` | Aberto (Doc/SPA) | Não |
| `GET` | `/scalar` | `api_docs::scalar_handler` | Infraestrutura | — | `200 Html<String>` (alias `/docs`) | Acesso direto por URL | Aberto (Doc/SPA) | Não |
| `GET` | `/swagger` | `api_docs::swagger_handler` | Infraestrutura | — | `200 Html<String>` (Swagger UI offline) | `AboutTab.svelte` | Aberto (Doc/SPA) | Não |
| `GET` | `/docs/assets/{*path}` | `api_docs::serve_api_docs_asset` | Infraestrutura | Path `path` | `200` JS/CSS embutido; `404` texto; `500` | HTML de `/docs`, `/scalar`, `/swagger` | Aberto (Doc/SPA) | Não |

### 3.2 Sistema, Saúde, Rede, Conexões e Auditoria (11 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/status` | `get_status` | Público | — | `200 Json<StatusResponse>` (`app_name`, `version`, `session`, `presentation`, `outputs`) | `Dockerfile` (`HEALTHCHECK`), `SettingsModal.svelte`, `static_files.rs` (link fallback) | Saúde (Mínimo) — `S1` deve ocultar `db_path`/detalhes sensíveis | Sim (parcial/sem schema) |
| `GET` | `/api/system/paths` | `get_system_paths` | Infraestrutura | — | `200 Json<SystemPathsResponse>` (caminhos absolutos locais) | `SettingsModal.svelte` | Mesa | Não |
| `GET` | `/api/system/metrics` | `get_system_metrics` | Infraestrutura | — | `200 Json<SystemMetrics>` (CPU, RAM, GPU, uptime) | `SystemMetricsFooter.svelte` | Mesa / Operador | Sim (com schema `SystemMetrics`) |
| `POST` | `/api/system/pick-folder` | `pick_folder` | Infraestrutura | — | `200 Json<PickFolderResponse>` (diálogo OS local via `osascript` no macOS) | `FilesTab.svelte` | Mesa (local) | Não |
| `POST` | `/api/system/open-path` | `open_system_path` | Infraestrutura | JSON `OpenPathPayload` (`path`) | `200` vazio; `400` caminho vazio; `404` inexistente (abre no SO local) | `FilesTab.svelte` | Mesa (local) | Não |
| `POST` | `/api/system/restart` | `restart_system` | Infraestrutura | — | `200 Json<Value>` (`status`, `message`) + encerra processo após 500ms | `updater.ts` (`SettingsModal.svelte`) | Mesa | Não |
| `GET` | `/api/system/network-info` | `get_network_info` | Público | Header `Host` opcional | `200 Json<NetworkInfoResponse>` (`local_ip`, `port`, URLs, `interfaces`) | `cast.ts`, `share-outputs/controller.svelte.ts` | Operador / Mesa | Não |
| `GET` | `/api/connections` | `get_connections_endpoint` | Interno | — | `200 Json<Vec<ClientConnection>>` (inclui IP e device_info dos clientes WS) | `AdminView.svelte` | Operador / Mesa | Não |
| `GET` | `/api/logs` | `get_logs` | Interno | Query `limit?`, `offset?`, `category?` | `200 Json<Vec<ActionLog>>` (`[]` se sem DB) | `SettingsModal.svelte` | Mesa | Não |
| `DELETE` | `/api/logs` | `clear_logs` | Interno | — | `204`; `500` se falha/sem DB | `SettingsModal.svelte` | Mesa | Não |
| `GET` | `/api/media` | `get_media` | Interno | — | `200 Json<Vec<MediaItem>>` (itens da setlist ativa em memória) | Link no HTML fallback de `static_files.rs` (sem chamada no Svelte) | Operador / Saída | Não |

### 3.3 Apresentação e Saídas ao Vivo (12 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `POST` | `/api/presentation/live` | `select_live_slide` | Interno | JSON `SelectSlideRequest` (`media_id`, `slide_index`) | `200 Json<PresentationState>` | `ws.ts::selectSlide` (`AdminView`, `RemoteView`) | Operador | Sim (parcial/sem schema) |
| `POST` | `/api/presentation/mode` | `set_display_mode` | Interno | JSON `SetModeRequest` (`mode`: `live` \| `blackout` \| `cleartext`) | `200 Json<PresentationState>` | `ws.ts::setDisplayMode` (`AdminView`) | Operador | Não |
| `POST` | `/api/presentation/blackout` | `toggle_blackout` | Interno | — | `200 Json<PresentationState>` | `ws.ts::toggleBlackout` (`AdminView`, `RemoteView`) | Operador | Não |
| `POST` | `/api/presentation/clear` | `toggle_clear_text` | Interno | — | `200 Json<PresentationState>` | `ws.ts::toggleClearText` (`AdminView`, `RemoteView`) | Operador | Não |
| `POST` | `/api/presentation/stop` | `stop_presentation` | Interno | — | `200 Json<PresentationState>` | `ws.ts::stopPresentation` (`AdminView`, `RemoteView`) | Operador | Sim (parcial/sem schema) |
| `POST` | `/api/presentation/quick-media` | `quick_present_media` | Interno | JSON `QuickMediaRequest` (`item`, `slide_index?`) | `200 Json<PresentationState>` | `ws.ts::quickPresentMedia` (`AdminView`, `RemoteView`, `BiblePanel`, `CommandPalette`) | Operador | Não |
| `POST` | `/api/presentation/audio-playback` | `update_audio_playback` | Interno | JSON `AudioPlaybackRequest` (`is_playing`, `current_time_seconds`, `duration_seconds`, `title`, `artist_or_ref?`) | `200 Json<PresentationState>` | `ws.ts::updateAudioPlayback` (`audioPlayer.ts` no Admin) | Operador | Não |
| `POST` | `/api/presentation/audio-playback/clear` | `clear_audio_playback` | Interno | — | `200 Json<PresentationState>` | `ws.ts::clearAudioPlayback` (`audioPlayer.ts` no Admin) | Operador | Não |
| `POST` | `/api/presentation/wallpaper` | `set_presentation_wallpaper` | Interno | JSON `SetWallpaperRequest` (`path?`, `mode?`) | `200 Json<PresentationState>` | `ws.ts::setPresentationWallpaper` (`BackgroundsTab`) | Operador | Não |
| `POST` | `/api/outputs/reload` | `reload_outputs` | Interno | JSON `ReloadOutputsRequest` (`target?`) | `200` (emite `WsMessage::ReloadClients`) | Sem consumidor ativo no frontend (`ws.ts` usa WS `reload_clients`) | Operador / Mesa | Não |
| `POST` | `/api/outputs/{kind}/toggle` | `toggle_output` | Interno | Path `kind` (`public` \| `stage`) | `200 Json<OutputsConfig>`; `400` tipo inválido | Sem consumidor ativo no frontend | Mesa | Não |
| `POST` | `/api/church/upload-logo` | `upload_church_logo` | Interno | JSON `UploadMediaPayload` (`filename`, `content_base64`) | `200 Json<UploadMediaResponse>`; `400` Base64 inválido; `500` | `ChurchBrandTab.svelte` | Mesa | Não |

### 3.4 Cronômetro e Mensagens de Palco (7 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/timer` | `get_timer` | Público | — | `200 Json<TimerState>` | Sem consumidor ativo no Svelte (usa WS `SyncState`/`StateUpdated`) | Saída / Operador | Sim (parcial/sem schema) |
| `POST` | `/api/timer/start` | `start_timer` | Interno | — | `200 Json<PresentationState>` | `ws.ts::startTimer` (`AdminView`, `TimerControlPanel`) | Operador | Não |
| `POST` | `/api/timer/pause` | `pause_timer` | Interno | — | `200 Json<PresentationState>` | `ws.ts::pauseTimer` (`AdminView`, `TimerControlPanel`) | Operador | Não |
| `POST` | `/api/timer/reset` | `reset_timer` | Interno | — | `200 Json<PresentationState>` | `ws.ts::resetTimer` (`AdminView`, `TimerControlPanel`) | Operador | Não |
| `POST` | `/api/timer/set` | `set_timer` | Interno | JSON `SetTimerRequest` (`duration_seconds`, `label?`, `allow_overtime?`) | `200 Json<PresentationState>` | `ws.ts::setTimer` (`AdminView`, `TimerControlPanel`) | Operador | Não |
| `POST` | `/api/timer/overtime` | `set_timer_overtime` | Interno | JSON `SetTimerOvertimeRequest` (`allow_overtime`) | `200 Json<PresentationState>` | `ws.ts::setTimerOvertime` (exportada, sem uso ativo na UI) | Operador | Não |
| `POST` | `/api/timer/message` | `set_stage_message` | Interno | JSON `StageMessageRequest` (`message?`) | `200 Json<PresentationState>` | `ws.ts::setStageMessage` (`TimerControlPanel`) | Operador | Não |

### 3.5 Configurações e Catálogo Outros (6 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/settings/{key}` | `get_app_setting` | Interno | Path `key` | `200 Json<SettingResponse>` (`key`, `value: Option<String>`); `500` | `displaySettings.ts` (6 chaves visuais no `Admin`, `Public`, `Stage`, `LowerThird`), `customItems.ts` (`custom_media_items`), `remoteData.ts` (`remote_operator_pin`) | Saída (somente chaves visuais públicas); Mesa (demais chaves; remover `remote_operator_pin`) | Não |
| `POST` | `/api/settings/{key}` | `save_app_setting` | Interno | Path `key`, JSON `SaveSettingRequest` (`value`) | `200 Json<SettingResponse>` + broadcast `SettingUpdated`; `500` | `displaySettings.ts` (`SettingsModal`, `ImagesTab`) | Mesa (ou Operador p/ exibição; bloquear chaves sensíveis em `S1`) | Não |
| `GET` | `/api/custom-items` | `list_custom_items` | Interno | — | `200 Json<Vec<MediaItem>>`; `500` JSON corrompido; `503` sem DB | Testes em `main.rs` (`customItems.ts` ainda lê `/api/settings/custom_media_items`) | Operador | Não |
| `POST` | `/api/custom-items` | `upsert_custom_item` | Interno | JSON `UpsertCustomItemRequest` (`item`) | `200 Json<Vec<MediaItem>>` + `SettingUpdated`; `500`; `503` | `customItems.ts::saveOrUpdateCustomItem` (`AdminView`, `OthersTab`) | Operador | Não |
| `POST` | `/api/custom-items/import` | `import_custom_items` | Interno | JSON `ImportCustomItemsRequest` (`items`) | `200 Json<Vec<MediaItem>>` + `SettingUpdated`; `500`; `503` | `customItems.ts` (`loadCustomItems` seed e `importItemsFromSetlist`) | Operador | Não |
| `DELETE` | `/api/custom-items/{id}` | `remove_custom_item` | Interno | Path `id` | `200 Json<Vec<MediaItem>>` + `SettingUpdated`; `500`; `503` | `customItems.ts::deleteCustomItem` (`OthersTab`) | Operador | Não |

### 3.6 Músicas e Busca Online (9 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/songs` | `get_songs` | Interno | Query `q?`, `tag?`, `limit?` | `200 Json<Vec<SongSummary>>` (`[]` se sem DB/erro) | `SongsTab`, `CommandPalette`, `RemoteView` | Voluntário / Operador | Sim (parcial/sem schema) |
| `POST` | `/api/songs` | `save_song` | Interno | JSON `SaveSongPayload` (`song`, `add_to_setlist?`) | `201 Json<Song>`; `500` | `songEditorApi.ts` (`SongEditorModal`) | Operador | Sim (parcial/sem schema; documenta `200`) |
| `GET` | `/api/songs/{id}` | `get_song` | Público (quando em exibição) / Interno | Path `id` | `200 Json<Song>`; `404`; `500`; `503` | `SongsTab`, `AdminView`, `RemoteView`, `LowerThirdView` (fallback OBS) | Saída (ou Voluntário/Operador) | Não |
| `DELETE` | `/api/songs/{id}` | `delete_song` | Interno | Path `id` | `204`; `404`; `500`; `503` | `bottom-panel/SongsTab.svelte` | Operador / Mesa | Não |
| `GET` | `/api/songs/tags` | `get_song_tags` | Interno | — | `200 Json<Vec<String>>` | `bottom-panel/SongsTab.svelte` | Voluntário / Operador | Não |
| `POST` | `/api/songs/import` | `import_songs` | Interno | JSON `ImportSongsPayload` (`format?`, `content?`, `filename?`, `songs?`, `tags?`, `lines_per_slide?`) | `200 Json<ImportSongsResponse>`; `400`; `500`; `503` | `bottom-panel/SongsTab.svelte`, `settings/tabs/SongsTab.svelte` | Operador / Mesa | Não |
| `POST` | `/api/songs/harpa/install` | `install_harpa_crista` | Interno | — | `200 Json<HarpaInstallResponse>`; `400`; `404`; `500`; `503` | `settings/tabs/SongsTab.svelte` | Mesa | Não |
| `GET` | `/api/songs/online/search` | `search_online_lyrics` | Interno | Query `q` | `200 Json<Vec<OnlineLyricHit>>` | `command-palette/controller.svelte.ts` | Operador | Não |
| `GET` | `/api/songs/online/fetch` | `fetch_online_lyrics` | Interno | Query `provider`, `id` | `200 Json<Song>`; `502` falha externa | `command-palette/controller.svelte.ts` | Operador | Não |

### 3.7 Setlists e Itens da Setlist Ativa (10 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `POST` | `/api/setlist/add` | `add_to_setlist` | Interno | JSON `AddToSetlistPayload` (`song_id?` \| `item?`) | `200` vazio; `400`; `404`; `500`; `503` | `AdminView`, `BiblePanel`, `CommandPalette`, `songEditorApi.ts` | Operador | Não |
| `GET` | `/api/setlists` | `list_setlists` | Interno | — | `200 Json<Vec<SetlistSummary>>` ou `500/503 ApiError` | `AdminView`, `RemoteView`, `setlist-editor/controller.svelte.ts` | Voluntário / Operador | Sim |
| `POST` | `/api/setlists` | `save_setlist` | Interno | JSON `Setlist` | `200 Json<Setlist>`; `500`; `503` | `setlist-editor/controller.svelte.ts` | Operador | Não (caminho existe só com `GET`) |
| `GET` | `/api/setlists/{id}` | `get_setlist` | Interno | Path `id` | `200 Json<Setlist>`; `404`; `500`; `503` | `AdminView`, `RemoteView` | Voluntário / Operador | Não |
| `DELETE` | `/api/setlists/{id}` | `delete_setlist` | Interno | Path `id` | `204`; `404`; `500`; `503` | `AdminView` | Operador / Mesa | Não |
| `POST` | `/api/setlists/{id}/active` | `activate_setlist` | Interno | Path `id` | `200 Json<Setlist>`; `404` | `ws.ts::switchActiveSetlist` (`AdminView`) | Operador | Não |
| `POST` | `/api/setlists/items/remove` | `remove_setlist_item` | Interno | JSON `RemoveItemPayload` (`item_id`) | `200` vazio; `404` | `ws.ts::removeSetlistItem` (`AdminView`) | Operador | Não |
| `POST` | `/api/setlists/items/clear` | `clear_setlist_items` | Interno | — | `200` vazio | `ws.ts::clearSetlistItems` (`AdminView`) | Operador | Não |
| `POST` | `/api/setlists/items/reorder` | `reorder_setlist_items` | Interno | JSON `ReorderItemsPayload` (`items`) | `200` vazio | `ws.ts::reorderSetlistItems` (`AdminView`) | Operador | Não |
| `POST` | `/api/setlists/items/rename` | `rename_setlist_item` | Interno | JSON `RenameItemPayload` (`item_id`, `new_title`) | `200` vazio; `404` | `ws.ts::renameSetlistItem` (`AdminView`) | Operador | Não |

### 3.8 Mídias, Pastas Mapeadas e Streaming de Arquivos (17 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/media/folders` | `list_media_folders` | Interno | — | `200 Json<Vec<MediaFolder>>` | `BottomPanel`, `image-selector/controller`, `FilesTab` (com bug em `SettingsModal:421` que chama `/api/media-folders`) | Operador / Mesa | Não |
| `POST` | `/api/media/folders` | `create_media_folder` | Interno | JSON `CreateMediaFolderPayload` (`name`, `path`, `kind?`) | `200 Json<MediaFolder>`; `400`; `500`; `503` | `FilesTab.svelte` | Mesa | Não |
| `DELETE` | `/api/media/folders/{id}` | `delete_media_folder` | Interno | Path `id` | `204`; `404`; `500`; `503` | `FilesTab.svelte` | Mesa | Não |
| `POST` | `/api/media/folders/create-dir` | `create_media_directory` | Interno | JSON `CreateDirectoryPayload` (`kind?`, `folder_id?`, `parent_subfolder?`, `name`) | `200 Json<Value>`; `400`; `404`; `500`; `503` | `media.ts::createMediaDirectory` (`ImagesTab`, `CreateFolderModal`) | Operador / Mesa | Não |
| `GET` | `/api/media/app-subfolders` | `list_app_subfolders` | Interno | Query `kind?` (`images` \| `videos`) | `200 Json<Vec<MediaSubfolder>>`; `500` | `media.ts::fetchAppSubfolders` (`ImagesTab`, `VideosTab`) | Operador | Não |
| `GET` | `/api/media/wallpapers` | `list_wallpapers` | Interno | — | `200 Json<Vec<WallpaperItem>>` | `BackgroundsTab`, `background-selector/controller`, `setlist-editor/controller` | Operador | Não |
| `DELETE` | `/api/media/wallpapers/{filename}` | `delete_wallpaper` | Interno | Path `filename` | `204`; `400`; `403` (padrões protegidos); `404`; `500` | `BackgroundsTab.svelte` | Mesa / Operador | Não |
| `GET` | `/api/media/images` | `list_images` | Interno | — | `200 Json<Vec<ImageMediaItem>>` | `media.ts::fetchImages` (`ImagesTab`, `image-selector/controller`) | Operador | Não |
| `POST` | `/api/media/images/upload` | `upload_image` | Interno | JSON `UploadMediaPayload` (`filename`, `content_base64`, `folder_id?`, `subfolder?`) | `200 Json<UploadMediaResponse>`; `400`; `404`; `500`; `503` | `media.ts::uploadImage` (`ImagesTab`) | Operador | Não |
| `GET` | `/api/media/videos` | `list_videos` | Interno | — | `200 Json<Vec<VideoMediaItem>>` | `media.ts::fetchVideos` (`VideosTab`) | Operador | Sim (parcial/sem schema) |
| `POST` | `/api/media/videos/upload` | `upload_video` | Interno | JSON `UploadMediaPayload` | `200 Json<UploadMediaResponse>`; `400`; `404`; `500`; `503` | `media.ts::uploadVideo` (`VideosTab`) | Operador | Sim (parcial/sem schema) |
| `GET` | `/api/media/audios` | `list_audios` | Interno | — | `200 Json<Vec<AudioMediaItem>>` | `media.ts::fetchAudios` (`AudiosTab`, `SongEditorMetadata`) | Operador | Sim (parcial/sem schema) |
| `POST` | `/api/media/audios/upload` | `upload_audio` | Interno | JSON `UploadMediaPayload` (`filename`, `content_base64`) | `200 Json<UploadMediaResponse>`; `400`; `500` | `media.ts::uploadAudio` (`AudiosTab`, `SongEditorMetadata`) | Operador | Sim (parcial/sem schema) |
| `POST` | `/api/media/upload` | `upload_media` | Interno | JSON `UploadMediaPayload` (salva em `wallpapers/`) | `200 Json<UploadMediaResponse>`; `400`; `500` | `media.ts::uploadWallpaper`, `LowerThirdTab`, `setlist-editor/controller` | Operador | Não |
| `GET` | `/api/media/external-file` | `serve_external_file` | Infraestrutura / Público (saída) | Query `folder_id`, `file` | `200`/`206` (`ServeFile` + CORS `*`); `400`; `404`; `500`; `503` | URLs retornadas por `list_images`/`videos`/`audios` -> `PublicView`, `StageView`, `LowerThirdView`, `AdminView`, Cast | Saída / Operador | Não |
| `GET` | `/api/media/files/{*subpath}` | `serve_media_file` | Infraestrutura / Público (saída) | Path `subpath` | `200`/`206` (`ServeFile` + CORS `*`); `400`; `404`; `500` | `DEFAULT_WALLPAPER`, `PublicView`, `StageView`, `LowerThirdView`, `AdminView`, Cast | Saída / Aberto | Não |
| `GET` | `/media/{*subpath}` | `serve_media_file` | Infraestrutura / Público (saída) | Path `subpath` (alias legado) | `200`/`206` (`ServeFile` + CORS `*`); `400`; `404`; `500` | `cast.ts`, `StageView`, `LowerThirdView`, `StagePreviewBox` | Saída / Aberto | Não |

### 3.9 Bíblias (9 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/bibles` | `list_bibles` | Interno | — | `200 Json<Vec<BibleVersionSummary>>`; `500`; `503` | `bibles.ts`, `AdminView`, `RemoteView`, `CommandPalette`, `SettingsModal` | Voluntário / Operador | Sim (parcial/sem schema) |
| `POST` | `/api/bibles/import` | `import_bible` | Interno | JSON `ImportBiblePayload` (`name?`, `abbreviation?`, `source_path?`, `filename?`, `content_base64?`) | `200 Json<BibleVersionSummary>`; `400`; `500`; `503` | `settings/tabs/BiblesTab.svelte` | Mesa | Não |
| `PUT` | `/api/bibles/{id}` | `update_bible` | Interno | Path `id`, JSON `UpdateBiblePayload` (`name`, `abbreviation`, `is_default?`) | `200` vazio; `404`; `500`; `503` | `settings/tabs/BiblesTab.svelte` | Mesa | Não |
| `DELETE` | `/api/bibles/{id}` | `delete_bible` | Interno | Path `id` | `200` vazio; `404`; `500`; `503` | `settings/tabs/BiblesTab.svelte` | Mesa | Não |
| `GET` | `/api/bibles/{id}/books` | `get_bible_books` | Interno | Path `id` | `200 Json<Vec<BibleBook>>`; `404`; `500`; `503` | `BiblePanel`, `RemoteView` | Voluntário / Operador | Não |
| `GET` | `/api/bibles/{id}/books/{book_id}/chapters` | `get_bible_chapters` | Interno | Path `id`, `book_id` | `200 Json<Vec<i64>>`; `404`; `500`; `503` | `BiblePanel` | Voluntário / Operador | Não |
| `GET` | `/api/bibles/{id}/books/{book_id}/chapters/{chapter}/verses` | `get_bible_verses` | Interno | Path `id`, `book_id`, `chapter` | `200 Json<Vec<BibleVerse>>`; `404`; `500`; `503` | `BiblePanel`, `RemoteView`, `AdminView`, `CommandPalette` | Voluntário / Operador | Não |
| `GET` | `/api/bibles/{id}/search` | `search_bible` | Interno | Path `id`, Query `q`, `limit?`, `exact?` | `200 Json<Vec<BibleSearchResult>>`; `404`; `500`; `503` | `BiblePanel`, `RemoteView`, `CommandPalette` | Voluntário / Operador | Não |
| `GET` | `/api/bibles/parse-reference` | `parse_reference_endpoint` | Interno | Query `q` | `200 Json<Option<ParsedReference>>` | Sem consumidor no frontend (testes/integração) | Voluntário / Operador | Não |

### 3.10 Equipes e Escalas — Teams (20 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/teams/departments` | `list_team_departments` | Interno | — | `200 Json<Vec<TeamDepartment>>` (`[]` se sem DB/erro) | `teams.ts` (`TeamsModal`), `RemoteLogin`, `RemoteView` | Voluntário / Mesa | Sim (com schema) |
| `POST` | `/api/teams/departments` | `create_team_department` | Interno | JSON `CreateTeamDepartmentRequest` | `201 Json<TeamDepartment>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`DeptFormModal`) | Mesa | Sim (com schema; documenta `200`) |
| `GET` | `/api/teams/departments/{id}` | `get_team_department` | Interno | Path `id` | `200 Json<TeamDepartment>`; `404`; `500`; `503` (status-only) | Sem consumidor no frontend (integração/testes) | Voluntário / Mesa | Sim (com schema; omite `500`/`503`) |
| `PUT` | `/api/teams/departments/{id}` | `update_team_department` | Interno | Path `id`, JSON `UpsertTeamDepartment` | `200 Json<TeamDepartment>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`DeptFormModal`) | Mesa | Sim (com schema) |
| `DELETE` | `/api/teams/departments/{id}` | `delete_team_department` | Interno | Path `id` | `204` + `TeamUpdated`; `404`; `500`; `503` | `teams.ts` (`TeamsConfirmDialog`) | Mesa | Sim (com schema) |
| `GET` | `/api/teams/members` | `list_team_members` | Interno | Query `include_inactive?` | `200 Json<Vec<TeamMember>>` (**expõe `pin` hoje**) | `teams.ts` (`TeamsModal`), `RemoteLogin`, `RemoteView` | Mesa (lista completa); Voluntário (somente DTO público sem `pin`/dados privados ou fluxo de login `S2`) | Sim (com schema; inclui `pin`) |
| `POST` | `/api/teams/members` | `create_team_member` | Interno | JSON `UpsertTeamMember` | `201 Json<TeamMember>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`MemberFormModal`) | Mesa | Sim (com schema; documenta `200` e `pin`) |
| `GET` | `/api/teams/members/{id}` | `get_team_member` | Interno | Path `id` | `200 Json<TeamMember>`; `404`; `500`; `503` (status-only) | Sem consumidor no frontend (integração/testes) | Mesa | Sim (com schema; inclui `pin`) |
| `PUT` | `/api/teams/members/{id}` | `update_team_member` | Interno | Path `id`, JSON `UpsertTeamMember` | `200 Json<TeamMember>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`MemberFormModal`) | Mesa | Sim (com schema; inclui `pin`) |
| `DELETE` | `/api/teams/members/{id}` | `delete_team_member` | Interno | Path `id` | `204` + `TeamUpdated`; `404`; `500`; `503` | `teams.ts` (`TeamsConfirmDialog`) | Mesa | Sim (com schema) |
| `GET` | `/api/teams/rosters` | `list_service_rosters` | Interno | — | `200 Json<Vec<ServiceRosterSummary>>` | `teams.ts` (`TeamsModal`) | Voluntário / Mesa | Sim (com schema) |
| `POST` | `/api/teams/rosters` | `create_service_roster` | Interno | JSON `UpsertServiceRoster` | `201 Json<ServiceRoster>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`RosterFormModal`) | Mesa | Sim (com schema; documenta `200`) |
| `GET` | `/api/teams/rosters/active` | `get_active_service_roster` | Interno | — | `200 Json<ServiceRoster>`; `404`; `500`; `503` (status-only) | `teams.ts`, `RemoteView` | Voluntário / Operador | Sim (com schema) |
| `GET` | `/api/teams/rosters/{id}` | `get_service_roster` | Interno | Path `id` | `200 Json<ServiceRoster>`; `404`; `500`; `503` (status-only) | `teams.ts` (`TeamsModal`) | Voluntário / Mesa | Sim (com schema) |
| `PUT` | `/api/teams/rosters/{id}` | `update_service_roster` | Interno | Path `id`, JSON `UpsertServiceRoster` | `200 Json<ServiceRoster>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`RosterFormModal`) | Mesa | Sim (com schema) |
| `DELETE` | `/api/teams/rosters/{id}` | `delete_service_roster` | Interno | Path `id` | `204` + `TeamUpdated`; `404`; `500`; `503` | `teams.ts` (`TeamsConfirmDialog`) | Mesa | Sim (com schema) |
| `POST` | `/api/teams/rosters/{id}/active` | `set_active_service_roster` | Interno | Path `id` | `200` vazio + `TeamUpdated`; `500`; `503` | `teams.ts` (`TeamsModal`) | Mesa | Sim (com schema) |
| `POST` | `/api/teams/rosters/{id}/items` | `add_service_roster_item` | Interno | Path `id`, JSON `UpsertServiceRosterItem` | `201 Json<ServiceRosterItem>` + `TeamUpdated`; `500`; `503` | `teams.ts` (`AssignMemberModal`) | Mesa | Sim (com schema; documenta `200`) |
| `PATCH` | `/api/teams/rosters/{id}/items/{item_id}` | `update_service_roster_item_status` | Interno | Path `id`, `item_id`, JSON `UpdateRosterItemStatusPayload` (`status`) | `200` vazio + `TeamUpdated`; `404`; `500`; `503` | `teams.ts` (`TeamsModal`, `RemoteView`) | Voluntário (próprio item) / Líder / Mesa | Sim (com schema inline) |
| `DELETE` | `/api/teams/rosters/{id}/items/{item_id}` | `remove_service_roster_item` | Interno | Path `id`, `item_id` | `204` + `TeamUpdated`; `404`; `500`; `503` | `teams.ts` (`TeamsConfirmDialog`) | Mesa | Sim (com schema) |

### 3.11 Atualizador — Updater (4 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/updater/check` | `check_updater` | Infraestrutura | — | `200 Json<UpdateCheckResponse>` (GitHub Releases + cache); `500` | `updater.ts` (`AdminView`, `SettingsModal`) | Mesa | Não |
| `GET` | `/api/updater/status` | `get_updater_status` | Infraestrutura | — | `200 Json<UpdaterStatusPayload>` (`stage`, `last_check`) | `updater.ts` (`SettingsModal`) | Mesa | Não |
| `POST` | `/api/updater/install` | `install_updater` | Infraestrutura | JSON `InstallUpdatePayload` (`download_url?`, `asset_name?`, `target_version?`) | `200 Json<Value>` (`status: "started"`); `400` sem URL/asset | `updater.ts` (`SettingsModal`) | Mesa | Não |
| `POST` | `/api/updater/restart` | `restart_system` | Infraestrutura | — | `200 Json<Value>` (alias de `POST /api/system/restart`) | Sem consumidor ativo no frontend (`updater.ts` usa `/api/system/restart`) | Mesa | Não |

### 3.12 Backup e Restauração (3 operações)

| Método | Caminho | Handler (`routes.rs`) | Classificação | Entrada | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI (`api_docs.rs`) |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/api/backup/export` | `export_backup` | Infraestrutura | Query `BackupExportOptions` | `200 application/zip` (`.opbackup`); `500`; `503` | `FilesTab.svelte` | Mesa | Sim (`application/zip`) |
| `POST` | `/api/backup/inspect` | `inspect_backup` | Infraestrutura | Body até `1 GiB`: binário ZIP (`PK`) ou JSON `BackupUploadPayload` | `200 Json<BackupInspectResult>`; `400`; `500` | `FilesTab.svelte` | Mesa | Sim (parcial/sem schema) |
| `POST` | `/api/backup/import` | `import_backup` | Infraestrutura | Body até `1 GiB`: binário ZIP (`PK`) ou JSON `BackupUploadPayload` | `200 Json<BackupRestoreResult>` + `reload_from_database` (`SyncState` + `ReloadClients`); `400`; `500`; `503` | `FilesTab.svelte` | Mesa | Sim (parcial/sem schema) |

### 3.13 WebSocket e Fallback SPA (Exceções fora de `routes.rs`)

| Método | Caminho | Handler | Classificação | Entrada / Comportamento | Saída e erros observados | Consumidores reais | Permissão proposta | OpenAPI |
|---|---|---|---|---|---|---|---|---|
| `GET` | `/ws` | `ws::ws_handler` (`ws.rs`) | Infraestrutura | Upgrade HTTP → WebSocket; lê `x-forwarded-for`/`x-real-ip` ou `ConnectInfo` | `101 Switching Protocols`; envia `SyncState` + `ConnectionsUpdated` imediatamente ao conectar | `ws.ts::initWebSocket` (`Admin`, `Public`, `Stage`, `Remote`, `LowerThird`) | Sessão autenticada por papel da conexão (`S1`/`S3`) | N/A (WS) |
| `*` (fallback) | `/*` | `static_files::static_fallback_handler` (`main.rs`) | Infraestrutura | `Uri` para SPA (`/`, `/admin`, `/public`, `/stage`, `/remote`, `/lower-third`, assets) | `200` arquivo de `frontend/dist`, `EmbeddedFrontend`, `index.html` ou HTML informativo | Navegadores, PWA, Chromecast Receiver, OBS, `tray.rs` | Aberto (Doc/SPA) | N/A (SPA) |

---

## 4. Matriz completa de `WsMessage` (`op-core` ↔ `ws.rs` ↔ `ws.ts`)

Todas as mensagens usam JSON com tag interna e conteúdo encapsulado definidos em `crates/op-core/src/lib.rs:915-917`:

```rust
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
```

Variantes sem campos (ex.: `StopPresentation`, `StartTimer`, `Ping`, `Pong`) são serializadas apenas como `{ "type": "..." }`. Ao conectar em `/ws`, `ws.rs:53-76` envia `sync_state` e `connections_updated` antes de receber `identify`, e assina `broadcast_tx` (capacidade `128`) em seguida (`ws.rs:79`).

### 4.1 Mensagens de entrada (`Cliente → Servidor`) e bidirecionais (17 variantes)

| Variante (`op-core`) | `type` JSON | Direção | Payload | Produtores reais | Processamento em `ws.rs` / `state.rs` | Auditoria (`action_logs`) | Permissão proposta (`S1`/`S3`) |
|---|---|---|---|---|---|---|---|
| `Identify` | `identify` | `C → S` | `{ client_type, route?, instance_id?, device_info? }` | `ws.ts` (`onopen` de todas as 5 views) | Registra conexão, atualiza `public_connected`/`stage_connected` e emite `ConnectionsUpdated` + `StateUpdated` | Não | Conforme papel autenticado (não confiar em `client_type` livremente) |
| `SelectSlide` | `select_slide` | `C → S` | `{ media_id, slide_index }` | `ws.ts::selectSlide` (`AdminView`, `RemoteView` — **duplicado com HTTP**) | `state.select_slide` → `StateUpdated` | Sim (`slide_change`) | Operador |
| `SetDisplayMode` | `set_display_mode` | `C → S` | `{ mode }` | `ws.ts::setDisplayMode` (`AdminView` — **duplicado com HTTP**) | `state.set_display_mode` → `StateUpdated` | Sim (`display_mode_change`) | Operador |
| `StopPresentation` | `stop_presentation` | `C → S` | — | `ws.ts::stopPresentation` (`AdminView`, `RemoteView` — **duplicado com HTTP**) | `state.stop_presentation` → `StateUpdated` | Sim (`presentation_stop`) | Operador |
| `SetWallpaper` | `set_wallpaper` | `C → S` | `{ path?, mode? }` | `ws.ts::setPresentationWallpaper` (`BackgroundsTab` — **duplicado com HTTP**) | `state.set_wallpaper` → `StateUpdated` + persiste em `app_settings` | Não | Operador |
| `StartTimer` | `start_timer` | `C → S` | — | `ws.ts::startTimer` (`AdminView`, `TimerControlPanel` — **duplicado com HTTP**) | `state.start_timer` → `StateUpdated` | Sim (`timer_start`) | Operador |
| `PauseTimer` | `pause_timer` | `C → S` | — | `ws.ts::pauseTimer` (`AdminView`, `TimerControlPanel` — **duplicado com HTTP**) | `state.pause_timer` → `StateUpdated` | Sim (`timer_pause`) | Operador |
| `ResetTimer` | `reset_timer` | `C → S` | — | `ws.ts::resetTimer` (`AdminView`, `TimerControlPanel` — **duplicado com HTTP**) | `state.reset_timer` → `StateUpdated` | Sim (`timer_reset`) | Operador |
| `SetTimer` | `set_timer` | `C → S` | `{ duration_seconds, label?, allow_overtime? }` | `ws.ts::setTimer` (`AdminView`, `TimerControlPanel` — **duplicado com HTTP**) | `state.set_timer` → `StateUpdated` | Não | Operador |
| `SetTimerOvertime` | `set_timer_overtime` | `C → S` | `{ allow_overtime }` | `ws.ts::setTimerOvertime` (sem uso ativo na UI — **duplicado com HTTP**) | `state.set_timer_overtime` → `StateUpdated` | Não | Operador |
| `QuickPresentMedia` | `quick_present_media` | `C → S` | `{ item, slide_index? }` | `ws.ts::quickPresentMedia` (`Admin`, `Remote`, `BiblePanel`, `CommandPalette` — **duplicado com HTTP**) | `state.quick_present_media_with_slide` → `StateUpdated` | Sim (`quick_present_start`) | Operador |
| `SetStageMessage` | `set_stage_message` | `C → S` | `{ message? }` | `ws.ts::setStageMessage` (`TimerControlPanel` — **duplicado com HTTP**) | `state.set_stage_message` → `StateUpdated` | Sim (`stage_message_change`) | Operador |
| `UpdateAudioPlayback` | `update_audio_playback` | `C → S` | `{ is_playing, current_time_seconds, duration_seconds, title, artist_or_ref? }` | `ws.ts::updateAudioPlayback` (`audioPlayer.ts` — **duplicado com HTTP**) | `state.update_audio_playback` → `StateUpdated` | Não | Operador |
| `ClearAudioPlayback` | `clear_audio_playback` | `C → S` | — | `ws.ts::clearAudioPlayback` (`audioPlayer.ts` — **duplicado com HTTP**) | `state.clear_audio_playback` → `StateUpdated` | Não | Operador |
| `ControlAudioPlayback` | `control_audio_playback` | `Bidirecional` (`C → S → C`) | `{ action, url?, title?, artist_or_ref?, seek_seconds? }` | `ws.ts::controlAudioPlayback` (`RemoteSetlistTab`, `RemoteSongsTab`) | `ws.rs` reenvia diretamente para `broadcast_tx`; consumido por `audioPlayer.ts` (Admin) via `audioControlCommandStore` | Não | Operador (apenas para Mesa/Admin; não retransmitir a saídas passivas) |
| `ReloadClients` | `reload_clients` | `Bidirecional` (`C → S → C` e `S → C`) | `{ target? }` | `ws.ts::reloadOutputs` (`AdminView`), `POST /api/outputs/reload`, `state.reload_from_database` | `ws.rs` reenvia para `broadcast_tx`; `ws.ts` recarrega `window.location` se `target` corresponder (`all` / `public` / `stage`) | Não | Operador / Mesa (somente emissor autorizado) |
| `Ping` | `ping` | `C → S` | — | `ws.ts` (intervalo de 15s em todas as views) | `ws.rs:313` envia `WsMessage::Pong` em `broadcast_tx` (para **todos** os clientes conectados — corrigir em `L4`) | Não | Qualquer conexão WS válida |

### 4.2 Mensagens de saída (`Servidor → Cliente`) (9 variantes)

| Variante (`op-core`) | `type` JSON | Direção | Payload | Produtores no servidor | Consumidores no frontend (`ws.ts` / views) | Permissão / Filtragem (`S1`/`S3`) |
|---|---|---|---|---|---|---|
| `SyncState` | `sync_state` | `S → C` | `{ presentation, media_items }` | `ws.rs` (handshake inicial), `state.rs` (`add_media_item`, `remove_media_item`, `clear_active_setlist_items`, `reorder_media_items`, `rename_media_item`, `switch_active_setlist`, `reload_from_database`) | `ws.ts` → atualiza `presentationState` e `mediaItemsList` (`Admin`, `Public`, `Stage`, `Remote`, `LowerThird`) | Todos autenticados / Saídas (filtrar campos privados se houver em `S3`) |
| `StateUpdated` | `state_updated` | `S → C` | `{ presentation }` | `state.rs` (comandos de apresentação, timer, áudio, wallpaper, `tick_timer`, `set_connection`), `routes.rs::delete_wallpaper` | `ws.ts` → atualiza `presentationState` (todas as 5 views) | Todos autenticados / Saídas |
| `MediaItemsUpdated` | `media_items_updated` | `S → C` | `{ media_items }` | **Nenhum produtor no backend** (definida em `op-core/src/lib.rs:1014`, nunca enviada) | `ws.ts:165` → atualiza `mediaItemsList` | Operador / Saídas |
| `SetlistUpdated` | `setlist_updated` | `S → C` | `{ setlist }` | `state.rs` (`clear_active_setlist_items`, `switch_active_setlist`) | `ws.ts:167` → atualiza `activeSetlist` e `mediaItemsList` (`StageView`, `RemoteView`) | Operador / Voluntário / Saídas |
| `SettingUpdated` | `setting_updated` | `S → C` | `{ key, value }` | `routes.rs` (`save_app_setting`, `upsert_custom_item`, `remove_custom_item`, `import_custom_items`) | `ws.ts:170` → `displaySettings.ts::handleSettingBroadcast` | **Filtrar em `S3`**: transmitir para saídas apenas chaves visuais públicas; nunca transmitir credenciais/PINs |
| `ConnectionsUpdated` | `connections_updated` | `S → C` | `{ connections }` | `ws.rs` (handshake inicial), `state.rs` (`add_or_update_connection`, `remove_connection`) | `ws.ts:172` → `connectedClients` (`AdminView`, `SystemMetricsFooter`) | **Restringir em `S3`**: apenas Mesa/Operador (contém IPs e metadados de dispositivos) |
| `ActionLogged` | `action_logged` | `S → C` | `{ log }` | `state.rs` (worker assíncrono `Audit::Record` e `log_action`) | `ws.ts:174` → `actionLogsStore` e toast (`toast.ts`) | **Restringir em `S3`**: apenas Mesa/Operador |
| `TeamUpdated` | `team_updated` | `S → C` | `{ entity, action }` | `routes.rs` (mutações de departamentos, membros e escalas) | `ws.ts:177` → `teamUpdatedStore` (`TeamsModal`, `RemoteView`) | Mesa / Operador / Voluntário (não enviar para Saídas) |
| `Pong` | `pong` | `S → C` | — | `ws.rs:313` (resposta a `Ping`, hoje via `broadcast_tx`) | **Sem handler em `ws.ts`** (`handleIncomingMessage` ignora `pong`) | Apenas para o socket de origem (`L4`) |

---

## 5. Lacunas e inconsistências registradas para os próximos pacotes

1. **Divergência de auditoria entre transportes (`L1`/`L2`)**: alguns comandos de apresentação enviados por WS em `ws.ts` disparam também `POST` HTTP em paralelo; `routes.rs` não chama `queue_live_action`, enquanto `ws.rs` enfileira auditoria para `SelectSlide`, `SetDisplayMode`, `StopPresentation`, `StartTimer`, `PauseTimer`, `ResetTimer`, `QuickPresentMedia` e `SetStageMessage` (e nenhum dos dois registra auditoria para `SetWallpaper`, `SetTimer`, `SetTimerOvertime`, `UpdateAudioPlayback`, `ClearAudioPlayback`).
2. **Rota inexistente chamada pelo frontend**: `SettingsModal.svelte:421` solicita `GET /api/media-folders`, enquanto o backend expõe `GET /api/media/folders`.
3. **Configurações genéricas e exposição de segredos (`S1`/`S2`/`S3`)**: `GET/POST /api/settings/{key}` lê/grava qualquer chave arbitrária e emite `SettingUpdated` em broadcast para todos os clientes; `GET /api/teams/members` e `api_docs.rs` expõem o campo `pin`.
4. **Cobertura OpenAPI (`M3`)**: apenas 25 de 89 caminhos `/api/*` (36 de 108 operações `/api/*`) estão declarados em `api_docs.rs`, e há divergências de código HTTP (`201` real vs `200` documentado em `POST /api/teams/*` e `POST /api/songs`) além de 13 operações sem schema de payload/resposta.
5. **Saúde vs diagnóstico (`F2`/`S1`)**: `Dockerfile` depende de `GET /api/status` sem autenticação, mas `StatusResponse` hoje inclui `session` (`db_path`, `media_path`) e `outputs`.
6. **Variantes/rotas sem consumidor ativo ou mortas**: `WsMessage::MediaItemsUpdated` nunca é emitida pelo backend; `Pong` é transmitida via broadcast e ignorada em `ws.ts`; `GET /api/media`, `GET /api/timer`, `POST /api/timer/overtime`, `POST /api/outputs/reload`, `POST /api/outputs/{kind}/toggle`, `POST /api/updater/restart`, `GET /api/bibles/parse-reference`, `GET /api/custom-items`, `GET /api/teams/departments/{id}` e `GET /api/teams/members/{id}` não possuem chamadores ativos na UI Svelte atual.
