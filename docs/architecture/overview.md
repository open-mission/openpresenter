# Visão da arquitetura

Esta página descreve a arquitetura vigente do OpenPresenter Minimal. Ela deve ser atualizada sempre que a estrutura, o fluxo de inicialização ou as dependências mudarem.

## Estrutura do Repositório

```text
.
├── crates/
│   ├── op-core/    # domínio puro: constantes, modelos de mídia, slides, Setlist, SetlistSummary, Song, SongSection, SongSummary, MediaFolder, TimerState, AppMeta, SessionInfo, Theme, saídas e mensagens WsMessage
│   ├── op-db/      # SQLite, PRAGMAs, migrações numeradas (v1 a v17) e persistência da sessão, saídas, catálogo, setlists, pastas mapeadas e configurações
│   └── op-admin/   # binário open-presenter: servidor HTTP (Axum), armazenamento e streaming de mídias, busca online de letras (Holyrics, Vagalume), WebSocket, loop de timer global, estado global e estáticos
├── frontend/       # aplicação cliente em Svelte 5 + TypeScript + Vite + Tailwind CSS + shadcn-svelte
│   ├── src/
│   │   ├── lib/
│   │   │   ├── components/ui/  # componentes no padrão shadcn-svelte (Button, Badge, Card, MediaItemRow)
│   │   │   ├── components/bottom-panel/ # subcomponentes e modais do BottomPanel (SongsTab, ImagesTab, VideosTab, AudiosTab, BackgroundsTab, OthersTab, ConfirmModal, CreateFolderModal, folderTree)
│   │   │   ├── components/remote/ # subcomponentes modulares do RemoteView (/remote): RemoteDialog, RemoteHeader, RemoteLiveControlCard, RemoteBottomNav, RemoteHomeTab, RemoteSetlistTab, RemoteSongsTab, RemoteBibleTab, RemoteTeamTab
│   │   │   ├── components/settings/ # subcomponentes, abas e primitivos do SettingsModal (tabs/*, BibleEditModal, SettingsRangeField, SettingsSelectMenu, SettingsToggle, types.ts)
│   │   │   ├── components/song-editor/ # editor de Músicas/Texto (SongEditorHeader, SongEditorMetadata, SongEditorToolbar, SongEditorLyrics, SongEditorPreview, SongEditorConfirmDiscard, controller.svelte.ts, defaults, menus, payload, slides, songEditorApi e types)
│   │   │   ├── components/teams/ # subcomponentes do TeamsModal (TeamsHeader, TeamsRosterTab, TeamsMembersTab, TeamsDepartmentsTab, TeamsSubDialog, TeamsConfirmDialog, RosterFormModal, AssignMemberModal, MemberFormModal, DeptFormModal, RosterFlowCanvas, ServiceNode, DepartmentNode, MemberNode, teamConstants.ts)
│   │   │   ├── components/     # CommandPalette, SongEditorModal (orquestrador Música/Texto), SettingsModal, SetlistModal, QuickItemModal, ContextMenu, BottomPanel, BiblePanel, TimerControlPanel, RemoteLogin e helper compartilhado focusTrap.ts
│   │   │   ├── views/          # visões principais: AdminView, PublicView, StageView (com 4 presets), LowerThirdView, RemoteView
│   │   │   ├── audioPlayer.ts  # estado global persistente de reprodução de áudio
│   │   │   ├── customItems.ts  # catálogo persistente da aba Outros e utilitários de API
│   │   │   ├── media.ts        # helpers de upload, pastas externas e tratamento de erro HTTP (readHttpError)
│   │   │   ├── remoteAuth.ts   # sessão persistida no /remote (voluntário + desbloqueio PIN)
│   │   │   ├── remoteData.ts   # fetchers tipados, verificação de PIN, Safe Dispatch e formatadores do /remote
│   │   │   ├── bibles.ts       # carregamento e estado compartilhado de versões da Bíblia
│   │   │   ├── settings.ts     # gerenciamento de tema (dark/light/system), Base Colors e Theme Accents (Shadcn), seções customizadas
│   │   │   ├── displaySettings.ts # gerenciamento persistente de margens públicas, marca da igreja e presets do monitor de palco
│   │   │   ├── songParser.ts   # segmentador de letras e textos estilo Holyrics (## Partes, quebras de slides)
│   │   │   ├── teams.ts        # cliente REST do módulo Equipes & Escalas (ensureOk, AbortSignal, papéis e WhatsApp)
│   │   │   ├── types.ts        # tipagens e contratos de dados sincronizados com op-core
│   │   │   ├── utils.ts        # utilitários de classe (cn, twMerge, clsx)
│   │   │   └── ws.ts           # cliente WebSocket reativo e disparo de ações
│   │   ├── App.svelte          # roteamento SPA para /, /admin, /public e /stage
│   │   └── main.ts             # ponto de montagem do Svelte
└── docs/           # documentação técnica, specs, planos e decisões arquiteturais (ADRs)
```

`op-core` não conhece web, UI nem SQLite. `op-db` encapsula `rusqlite` e não expõe APIs de UI ou rede. `op-admin` é o servidor Axum que orquestra HTTP, WebSocket, resolve o diretório de dados e integra com `op-db`. O `frontend` consome as APIs e o canal WebSocket.

Direção de dependências:

```text
frontend (HTTP/WS) → op-admin → op-db → op-core
```

`op-admin` depende de `axum` 0.8, `tokio` 1.44, `tower-http` 0.6, `serde` e `serde_json`. `op-core` e `op-db` continuam sem conhecer rede, UI ou plataforma.

## Módulos de `op-admin`

```text
crates/op-admin/src/
├── main.rs         # ponto de entrada, event loop nativo opcional e inicialização Tokio em background
├── process.rs      # gerenciamento de ciclo de vida do processo e reinicialização desacoplada de GUI
├── tray.rs         # System Tray nativo (tray-icon + muda) opcional (feature `tray`) e diálogos de porta
├── access.rs       # sessões, pareamento e permissões de HTTP e WebSocket
├── live.rs         # comandos auditáveis comuns aos dois transportes
├── routes/setlists.rs # handlers de programação, com contratos em tests/setlists.rs
├── routes.rs       # rotas REST para status, setlist, catálogo FTS5, bíblias e busca online
├── online_lyrics.rs# clientes para busca e download de letras em Holyrics e Vagalume
├── state.rs        # AppState global thread-safe e acervo inicial de demonstração
├── ws.rs           # handler WebSocket (/ws) com sincronização inicial e broadcast de eventos
├── session.rs      # inicialização de sessão, data directory e metadados no SQLite
├── static_files.rs # serviço de assets embutidos no binário (rust-embed) com fallback SPA
├── backup.rs       # exportação, inspeção e restauração atômica de dados (.opbackup ZIP)
└── updater.rs      # verificação de releases no GitHub, download e auto-update in-app
```

## Fluxo de Inicialização

1. `op-admin` resolve o diretório de dados: `OPENPRESENTER_DATA_DIR` ou `BaseDirs::data_local_dir()/OpenPresenter`.
2. Cria o diretório se inexistente, abre `open-presenter.db`, aplica os PRAGMAs e roda as migrações numeradas do SQLite.
3. Lê o registro anterior de `app_meta`, se existir.
4. Grava a sessão atual: preserva `first_run_at` e as preferências, atualiza `last_run_at`, `app_version` e `updated_at`.
5. Monta `SessionView` com versão, schema, caminho do banco, primeira execução e última execução anterior.
6. Carrega `OutputsConfig` do banco; sem linhas salvas, usa os padrões definidos pela especificação.
7. Resolve a porta do servidor: verifica variável `PORT`, depois `app_settings.server_port` no SQLite, utilizando a porta `18080` como padrão seguro e livre de conflitos.
8. Inicializa `AppState` em memória contendo `SessionView`, `OutputsConfig`, `PresentationState`, a biblioteca inicial de mídias e o canal de transmissão `broadcast::Sender<WsMessage>`.
9. Inicia o servidor HTTP Axum em uma runtime assíncrona Tokio dedicada em background, servindo os assets compilados do frontend embutidos diretamente no executável via `rust-embed`.
10. Se a feature `tray` estiver desabilitada (como na imagem Docker oficial ou compilação com `--no-default-features`) ou a flag `--headless` estiver ativa:
    - O servidor opera em modo terminal/daemon/contêiner puro.
    - O runtime assíncrono escuta tanto `SIGINT` (Ctrl+C) quanto `SIGTERM` (sinal do `docker stop`), garantindo encerramento gracioso e imediato sem timeout forçado.
11. Em modo padrão desktop (Windows, macOS e Linux com feature `tray` ativa):
    - A thread principal executa o event loop nativo (`tao`).
    - O ícone oficial da marca é exibido na bandeja do sistema (**System Tray / Menu Bar**).
    - O navegador padrão é aberto automaticamente em `http://localhost:18080`.
    - O menu de contexto na bandeja oferece opções diretas para abrir o Painel Admin, a Tela Pública, o Retorno de Palco, configurar a porta do servidor e encerrar a aplicação.

## Banco de Dados

- Arquivo: `open-presenter.db`.
- PRAGMAs: `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5000`.
- Schema v1: tabela singleton `app_meta` (`id = 1`) com `app_version`, `first_run_at`, `last_run_at`, `theme`, `locale` e `updated_at`.
- Schema v2: tabela `output_config`, com uma linha por saída (`public` ou `stage`), `enabled`, `monitor_key`, `monitor_name`, `mode` e `updated_at`.
- Schema v3: tabelas `songs`, `song_sections`, `song_lyrics` e virtual table `songs_fts` usando SQLite FTS5 (`unicode61 remove_diacritics 2`) para busca full-text instantânea por título e letra com snippets.
- Schema v4: tabela `setlists` com itens ordenados em `items_json` para suporte a múltiplas listas de louvor, papel de parede e metadados.
- Schema v5: tabela `media_folders` para mapeamento externo de diretórios do computador (zero-copy).
- Schema v6: tabela `app_settings` para armazenamento de pares chave/valor de configurações de telas (`public_display`, `stage_display`) e marca da congregação (`church_brand`).
- Schema v7: tabela `bibles` para catálogo das versões da Bíblia importadas (`id`, `name`, `abbreviation`, `filename`, `is_default`, `created_at`, `updated_at`). Arquivos `.sqlite` individuais são armazenados em `<data_dir>/bibles/`.
- Schema v8: tabela `action_logs` para histórico de auditoria e telemetria de eventos operacionais.
- Schema v9: tabela `song_tags` para categorização e filtragem rápida de louvores.
- Schema v10: tabelas `teams`, `team_departments`, `team_members`, `service_rosters` e `service_roster_items` para gestão de voluntários e escalas.
- Schema v11: coluna `role` em `team_members` para cargos da equipe (Líder, Vice-Líder, Membro).
- Schema v12: colunas de login local por PIN e permissão de controle remoto em `team_members`.
- Schema v13: coluna `audio_url` em `songs` para vinculação de playback.
- Schema v14 — normalização da seleção e índice único parcial para a setlist ativa.
- Schema v15 — índice de título de músicas com ordenação NOCASE.
- Exceção da candidata teste-0.6.5-rc.1 — o índice de músicas já existia na v14. A abertura e a restauração reconhecem esse histórico e aplicam a seleção de setlists na v15.
- Schema v16 — verificadores de PIN com PBKDF2-HMAC-SHA256 via `ring` em op-db. Cada PIN recebe salt aleatório e 600 mil iterações. Remove a coluna de PIN em texto e a configuração global legada.
- Schema v17 — verificador do PIN da mesa em rede em `network_admin`. A restauração desativa esse acesso.
- Migrações aplicadas permanecem imutáveis. A restauração de uma cópia antiga também executa as migrações pendentes.
- Datas em RFC 3339 UTC com milissegundos.

## Acesso e publicação de estado

O [ADR 0018](../decisions/0018-mesa-em-rede.md) permite uma sessão de mesa em rede com PIN próprio. A sessão recebe os eventos de administração e pode operar a projeção. O servidor limita as tentativas de login por IP e globalmente. A troca do PIN invalida as sessões da mesa em rede, inclusive nos sockets abertos.

O [ADR 0016](../decisions/0016-controle-local-e-remoto.md) define a mesa local e as sessões em memória. O roteador compartilhado com os testes valida a origem, o endereço do cliente e as permissões. O socket revalida a sessão durante o uso e filtra eventos por papel. Saídas abrem `/ws?output=1` com permissão de leitura até na mesa local. O estado inicial de uma saída inclui os itens da programação. O canal de login sem sessão não registra uma saída. O canal de voluntário recebe notificações de equipe sem a programação. Como os links de saída são públicos na rede, o indicador de tela conectada confirma apenas uma conexão declarada pelo cliente.

O login administrativo pela ponte do Docker exige Host local, IP de origem configurado em `OPENPRESENTER_ADMIN_PEER` e chave em `OPENPRESENTER_ADMIN_KEY`. O servidor confere a origem novamente ao usar a sessão. A revogação explícita mantém apenas a sessão da mesa solicitante. Arquivos de mídia são verificados por extensão e caminho real dentro da raiz compartilhada.

O frontend centraliza requisições e operações de setlist em `lib/api/http.ts` e `lib/api/setlists.ts`. O módulo `op-db/src/setlists.rs` persiste a programação. A mesa publica a seleção confirmada antes de liberar o acesso ao banco. O [ADR 0017](../decisions/0017-setlists-e-projecao.md) descreve essa ordem e a escolha de transporte para comandos ao vivo.

## Protocolo WebSocket

As mensagens entre o painel do operador, as telas de saída e o servidor utilizam o formato JSON sob o tipo `WsMessage`:

- `sync_state`: enviado pelo servidor ao cliente assim que a conexão WebSocket é aberta.
- `identify`: enviado pelo cliente ao conectar (`client_type: "admin" | "public" | "stage"`).
- `select_slide`: enviado pelo operador para definir mídia ativa e índice do slide projetado.
- `set_display_mode`: enviado pelo operador para alternar modo de exibição (`live`, `blackout`, `cleartext`).
- `stop_presentation`: limpa a projeção atual e remove indicadores de ao vivo.
- `set_wallpaper`: atualiza o papel de parede e gradientes de fundo no ar.
- `start_timer`, `pause_timer`, `reset_timer`, `set_timer`: controle do cronômetro sincronizado com overtime.
- `set_stage_message`: envia mensagem instantânea ou aviso para o monitor de palco.
- `timer_updated`: broadcast com tick a cada 1 segundo com tempo restante e alerta de overtime.
- `state_updated`: broadcast emitido a todos os clientes conectados informando alterações de estado.
- `reload_clients`: comando de recarga forçada para saídas conectadas e clientes web.
- `ping` / `pong`: manutenção de conexão ativa contra timeouts de rede.

## Backup & Migração de Instalação

O OpenPresenter suporta exportação e restauração integral de dados para transferência entre computadores e cópias de segurança:

- **Formato:** Arquivo ZIP com compressão Deflate e extensão `.opbackup` (ou `.zip`).
- **Conteúdo do Pacote:**
  - `manifest.json`: metadados da aplicação (`app_name`, `app_version`, `schema_version`, `created_at`) e estatísticas quantitativas (`songs_count`, `setlists_count`, `team_members_count`, `images_count`, etc.).
  - `database/open-presenter.db`: snapshot consistente e atômico do banco de dados SQLite obtido via SQLite Online Backup API (`rusqlite::backup::Backup`), sem risco de bloqueios de arquivo no Windows/macOS/Linux ou inconsistências com arquivos `-wal`/`-shm`.
  - `media/`: árvore completa de diretórios de imagens (`media/images`), papéis de parede (`media/wallpapers`), vídeos (`media/videos`), áudios (`media/audios`) e marca da igreja (`media/church_brand`).
  - `bibles/`: módulos de bíblias em SQLite instalados pelo usuário.
  - `fonts/`: arquivos de fontes tipográficas customizadas instalados localmente.
- **Segurança contra Zip Slip:** Sanitização estrita contra ataques de *directory traversal*, recusando entradas com `..`, barras iniciais ou caminhos absolutos.
- **Restauração Atômica:** Validação prévia com `PRAGMA integrity_check`, checagem de versão de schema, migração automática para schemas anteriores e recarga em tempo real de `AppState`, setlist ativa, saídas físicas e notificação via WebSocket (`ReloadClients` / `SyncState`).
- `ping` / `pong`: manutenção de conexão ativa contra timeouts de rede.

## Atualização Automática (Auto-Updater)

- Verificação periódica ou sob demanda via API do GitHub Releases (`open-mission/openpresenter`).
- Comparação semântica de versões (`semver`) contra a versão do binário em execução.
- Download atômico do pacote compactado correspondente ao SO (`.zip` no Windows, `.tar.gz` no macOS e Linux) para diretório temporário.
- Extração e substituição atômica no caminho de `current_exe()`, tratando locks de arquivo no Windows através de renomeação temporária `.old.exe`.
- Preservação total de dados: banco SQLite (`open-presenter.db`), mídias e bíblias continuam intactos no diretório de dados do usuário.

## Auditoria ao vivo

O servidor aplica os comandos HTTP e WebSocket de projeção em memória e encaminha seus registros a uma fila FIFO limitada a 256 itens. Um consumidor usa o pool bloqueante do Tokio e publica o registro após a gravação. A saturação aplica contrapressão ao produtor. A saída normal aguarda os registros anteriores ao pedido de encerramento.
