# Changelog

Todas as mudanças relevantes deste projeto são registradas neste arquivo.

O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto adere a [Semantic Versioning](https://semver.org/lang/pt-BR/).

## [Unreleased]

## [0.7.0] - 2026-12-30

### Adicionado
- **Fontes 100% offline (aba Fontes e Configurações → Fontes & Provedores):**
  - Nova aba **Fontes** no painel inferior com sub-abas **Instaladas** e **Google Fonts**, busca, filtro por categoria, texto de prévia editável, selo **Offline** e aplicação imediata nas apresentações (`PublicView` e `PublicPreviewBox`).
  - Importação de arquivos locais `.ttf`, `.otf`, `.woff` e `.woff2` por drag-and-drop ou botão (`POST /api/media/fonts/upload`), servidos localmente via `/api/media/files/fonts/`.
  - Download e instalação offline de qualquer fonte do Google Fonts (`POST /api/media/fonts/install-google`), salvando os `.woff2` e gerando CSS local sem depender de CDN durante o culto.
  - Remoção de fontes instaladas com limpeza dos arquivos locais (`DELETE /api/media/fonts/{filename}`).
  - Nova seção **Fontes & Provedores** nas Configurações com gerenciamento de fontes instaladas e base preparada para provedores futuros (`Bunny Fonts` e `Fontshare`).
- **Aparelhos Seguros e Senha Master do Controle Remoto:**
  - Cadastro de **Aparelhos Seguros** em **Configurações → Acesso em rede** com QR code e link de ativação única (`/remote?device=<token>`), gravando cookie persistente (`op_trusted_device`, 1 ano, `HttpOnly; SameSite=Strict`) para abrir o `/remote` sem pedir QR code ou PIN mesmo após reiniciar o servidor.
  - Revogação instantânea de aparelhos seguros (`DELETE /api/auth/trusted-devices/{id}`) e listagem com último uso (`GET /api/auth/trusted-devices`).
  - **Senha Master** do controle remoto (`POST /api/auth/master-password` e `POST /api/auth/master`) armazenada com `PBKDF2_HMAC_SHA256` (600.000 iterações + salt aleatório), permitindo desbloquear o controle ao vivo longe do computador tanto no `RemoteLogin` quanto no modal de pareamento.
  - Restauração de backup limpa automaticamente `remote_master_password` e `trusted_remote_devices`.
- **Cores personalizadas para cabeçalhos de seção na setlist (`section_color`):** definição na criação/edição e pelo menu de contexto com botão direito, refletida no fundo/borda da sidebar e no modo Fluxo.
- **Temas da interface com miniaturas:** 12 presets inspirados em editores (`Dracula`, `Cobalt2`, `Tokyo Night`, `Catppuccin Mocha`, `One Dark`, `Nord`, `Gruvbox Dark`, `Monokai`, `Solarized Dark`, `GitHub Dark`, `GitHub Light`, `Solarized Light`) e presets shadcn com persistência local.
- **Upload por arrastar e soltar (drag-and-drop)** nas abas **Imagens**, **Áudios**, **Vídeos**, **Fundos & Gradientes**, **Fontes** e na arte de convite da Agenda.
- **Arte/convite na Agenda** (exibição em tela cheia apenas no Public mantendo texto no Stage), seleção via biblioteca (`ImageSelectorModal`), prévia dupla `Ambos | Public | Stage` e tiras de miniaturas arrastáveis.
- **Fundo configurável no Editor de Cronômetro**, persistido em `lower_image_url` e exibido ao vivo no Public e no preview.

### Alterado
- **Interface flat e em grid (Bento, `rounded-none`, `gap-0`)** em toda a mesa de controle: grades de slides, setlist, cabeçalho de ações, painéis de mídia, barra de saídas, paleta de comandos, telemetria de sistema, configurações (abrindo maximizada), editor de agenda e editor de cronômetro (abrindo maximizados).
- **Cabeçalhos de seção colapsáveis na setlist** com borda lateral suave indicando itens pertencentes à seção e modo Fluxo responsivo com alternância única de expandir/recolher.
- **Controles de transporte compactos** apenas com ícones e exibição condicional no modo Fluxo quando há apresentação ao vivo.
- **Seleção de imagens** passou a exigir clique duplo ou botão **Apresentar** (clique único apenas seleciona).
- **Versões da Bíblia** exibidas por sigla no seletor para evitar quebra de texto.

### Corrigido
- **Preview do Monitor de Palco (`StagePreviewBox`) alinhado 1:1 com o `StageView`:** canvas virtual `1280×720` sem redução artificial (`* 0.5`), exibição de cronômetro em tela cheia quando `kind === 'timer'`, agenda com badges em pílula e `autoScale` em múltiplas linhas, rodapé sem corte de data e indicador de tempo excedido (`-MM:SS` + `Tempo Excedido`).
- **Previsão de fundos no Editor de Cronômetro:** corrigida aplicação da propriedade `background:` para exibir gradientes estáticos, mesh e animados corretamente.
- **Cores de borda no Tailwind CSS v4:** reset movido para `@layer base` para não sobrescrever utilitários `border-*`.
- **Upload de arte de convite na Agenda** ajustado para usar `uploadImage` + `readFileAsBase64` e `ImageSelectorModal` com as props corretas.

## [0.6.7] - 2026-12-18

### Como acessar a mesa em outro computador
1. Antes de atualizar, guarde um backup do banco e das mídias. A atualização aplica o schema 17.
2. No computador que executa o OpenPresenter, abra `http://localhost:18080` e entre em **Configurações → Acesso em rede**.
3. Crie e confirme um PIN de 3 a 12 dígitos. Prefira pelo menos 6. Não há PIN de fábrica.
4. No outro computador, abra o endereço mostrado nessa aba e informe o PIN. Use uma rede confiável, pois HTTP transmite o PIN sem criptografia.

A sessão vale até 12 horas. Trocar ou remover o PIN desconecta as outras mesas. O PIN persiste ao reiniciar o servidor e é desativado ao restaurar um backup.

### Corrigido
- A mesa voltou a abrir pelo IP do servidor em outros computadores. Configure um PIN na mesa local em **Configurações → Acesso em rede**. O pareamento do celular e as saídas de leitura continuam independentes.

## [0.6.6] - 2026-12-17

### Antes de atualizar
- Guarde um backup protegido do banco e das mídias. Cópias antigas podem conter PINs em texto. Para voltar à versão anterior, restaure a cópia anterior com o executável correspondente.
- Na mesa local, abra **Controle Remoto Mobile** e gere um código para cada dispositivo. Cada código vale cinco minutos e funciona uma vez. A sessão expira em 12 horas ou ao reiniciar o servidor. Os links de projeção continuam públicos na rede.
- Na ponte do Docker, configure `OPENPRESENTER_ADMIN_PEER` com o IP do host visto pelo contêiner e `OPENPRESENTER_ADMIN_KEY` com uma chave aleatória de pelo menos 32 caracteres. Acesse a mesa por localhost. Não exponha a porta diretamente à internet.
- Integrações remotas precisam de sessão autorizada para controlar a apresentação. Para apenas acompanhar a projeção por WebSocket, use `/ws?output=1`. A API de membros devolve `has_pin` em vez de devolver o PIN.

### Alterado
- A mesa permite revogar os acessos remotos. Voluntários podem consultar a própria escala e responder por sua participação sem controlar a projeção.
- As saídas só servem arquivos de mídia reconhecidos dentro das pastas compartilhadas.
- PINs de membros passam a ser verificados no servidor. Na edição, deixar o campo vazio preserva o PIN. A migração remove o PIN global e substitui os PINs em texto por verificadores com salt.
- Excluir a setlist ativa seleciona a próxima automaticamente. A última setlist fica protegida.
- O servidor ressincroniza telas atrasadas. O controle envia cada comando por um único canal e a busca de músicas filtra por etiqueta antes de limitar os resultados.
- O proxy de desenvolvimento do Vite fica restrito ao computador local e aponta para a porta padrão 18080.

### Corrigido
- O atualizador deixou de oferecer versões experimentais ou tags inválidas como atualização da versão estável.
- Bancos da versão experimental teste-0.6.5-rc.1 podem ser atualizados ou restaurados sem repetir a criação do índice de músicas.
- Tentar ativar uma setlist inexistente preserva a seleção anterior, inclusive após reiniciar.
- Setlists com itens inválidos geram erro de leitura e são preservadas. A abertura recupera a programação mais recente quando nenhuma está ativa.

### Desempenho
- Comandos ao vivo por HTTP e WebSocket atualizam a projeção antes de enfileirar a auditoria. A gravação da preferência de fundo também ocorre em segundo plano.

### Manutenção
- O CI confere formatação, tipos, testes e build headless em pull requests. Um teste compara as operações registradas com o inventário da API e as operações publicadas no OpenAPI.

## [0.6.4] - 2026-11-17

### Corrigido
- **Perda de itens do catálogo "Outros" (`crates/op-admin` e frontend):** o catálogo persistido em `app_settings.custom_media_items` deixou de ser sobrescrito por arrays calculados a partir de um store local desatualizado. Novos endpoints atômicos (`GET/POST /api/custom-items`, `POST /api/custom-items/import` e `DELETE /api/custom-items/{id}`) fazem leitura e escrita sob o mesmo lock do banco, com dedupe por `id` na importação e `503` explícito quando não há banco disponível. O frontend passa a carregar o catálogo no startup, a aceitar um array vazio salvo como catálogo válido e a exibir erro quando a gravação falha, em vez de engoli-lo.
- **IP do QR Code do `/remote` em servidores Docker (`crates/op-admin`):** o endpoint `GET /api/system/network-info` agora usa o host da própria requisição (header `Host`) como endereço preferencial e remove o IP interno do bridge do Docker (`172.17.0.0/16`–`172.31.0.0/16`). Em instalações em container, o modal de compartilhamento passa a exibir e gerar o QR Code com o endereço realmente alcançável pela rede local (por exemplo, `http://192.168.0.231:18080/remote`) em vez do IP interno do container. Hosts `localhost`, loopback, link-local e IPv6 continuam ignorados, preservando o comportamento anterior quando não há host de acesso válido.
- **Botão "+" do Setlist Panel abria o seletor de imagens no modo Lower Third (`frontend`):** os callbacks do seletor de imagens eram wrappers sempre definidos, o que forçava a abertura no modo Lower Third independentemente da origem do clique. Callbacks condicionais e `handleDoubleClick` passam a definir o modo correto e a tratar o duplo clique, enquanto `handleAddImageItems` valida a resposta da API e notifica explicitamente o sucesso ou a falha ao adicionar itens à setlist, em vez de falhar silenciosamente.

## [0.6.3] - 2026-11-16

### Destaques da Versão
A versão **0.6.3** soluciona a falha de conectividade do `/remote` em redes de igreja com IP público direto, introduzindo detecção inteligente e suporte multirrede com priorização estrita da LAN privada, suporte nativo a Tailscale VPN e seletor dinâmico no modal de compartilhamento de saídas:
- 🌐 **Detecção Multirrede Inteligente (Rust Backend):** Mapeamento automático de todas as interfaces de rede ativas com `sysinfo::Networks`, classificando em Rede Local (RFC 1918), Tailscale (`100.64.0.0/10`) e IP Externo (WAN). O `local_ip` padrão agora prioriza rigorosamente a rede local, eliminando conexões travadas causadas por ausência de NAT loopback nos roteadores de igreja.
- 📱 **Seletor de Conexão no Compartilhamento (Svelte Frontend):** O modal de compartilhamento (`ShareOutputsModal`) passa a exibir chips acessíveis para seleção direta entre Wi-Fi Local, Tailscale VPN e IP Externo. A troca da rede atualiza instantaneamente o QR Code, a URL, a cópia para a área de transferência e as instruções contextuais para os voluntários.
- 🔒 **Suporte Oficial a Tailscale:** Permite que operadores e líderes acessem o `/remote` e monitores com segurança através de Tailscale de qualquer lugar (dados móveis ou residência) sem necessidade de abrir portas no roteador da igreja.

### Adicionado
- **Detecção multirrede (LAN, Tailscale e Externo) no backend (`crates/op-admin`):** a rota `GET /api/system/network-info` agora varre todas as interfaces IPv4 ativas do sistema via `sysinfo::Networks`, ignorando loopback e link-local, e devolve a lista `interfaces` classificada em `lan` (RFC 1918), `tailscale` (`100.64.0.0/10` ou interface `tailscale*`) e `external` (IP público), além de `lan_ip`, `tailscale_ip` e `external_ip`. O `local_ip` passa a priorizar sempre a rede local, evitando links e QR Codes inacessíveis por NAT loopback em redes da igreja.
- **Seletor multirrede no compartilhamento de saídas (`frontend/src/lib/components/share-outputs/`):** o modal de Compartilhar Saídas agora exibe chips acessíveis para escolher entre Rede Local (Wi-Fi), Tailscale e IP Externo, com dica contextual de cada rede (`role="radiogroup"`, navegação por setas, foco visível e tema Claro/Escuro). A escolha `openpresenter_selected_network` é persistida no navegador, atualiza imediatamente o QR Code, o link, o botão de copiar e o rodapé, e uma interface removida do sistema volta automaticamente para a rede padrão (LAN).

## [0.6.2] - 2026-11-14

### Destaques da Versão
A versão **0.6.2** consolida a refatoração modular completa de todos os 14 módulos de interface do OpenPresenter com padrão visual e ergonômico *Impeccable* (notas 38/40 a 40/40), além de correções críticas e polimento tátil de alta fidelidade no Controle Remoto Mobile PWA (`/remote`):
- 📱 **Controle Remoto Mobile PWA (`/remote`):** Resolução de bugs críticos P0 (URL de versículos bíblicos sem colisão com SPA fallback, parsing resiliente de louvores com `lyrics_raw`/`sections`/`slides`, e despacho canônico de apresentações rápidas); transição contínua entre itens da setlist sem travamento; feedback háptico tátil (`triggerHaptic`) nas ações essenciais; navegação bíblica intuitiva em três etapas (`Livros` → `Capítulos` → `Versículos`); e extração de sheets e diálogos modais com conformidade WAI-ARIA completa (`role="alertdialog"`, armadilha de foco e tecla `Escape`).
- 🧩 **Arquitetura Modular do Frontend (Módulos 5 a 14):** Conclusão da decomposição de todos os grandes modais em orquestradores enxutos (< 200 linhas) e subsistemas coesos com `controller.svelte.ts`, tipagem estrita e separação clara de responsabilidades.
- 🎨 **Tema Claro & Escuro Reais em 100% dos Módulos:** Eliminação sistemática de cores fixas escuras (`neutral-*`, `zinc-*`, `bg-black/80`) em favor de tokens semânticos completos (`bg-card`, `bg-background`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`), assegurando contraste WCAG AA/AAA.
- ♿ **Acessibilidade Universal (WAI-ARIA & WCAG AAA):** Substituição de diálogos nativos bloqueantes (`confirm()`, `alert()`, `prompt()`) por modais acessíveis com trap de foco, retorno ao botão gatilho, navegação por teclado (`Tab`, setas, atalhos `⌘Enter`/`Ctrl+Enter` e `Escape` em camadas), piso tipográfico `>= 11px` e alvos táteis confortáveis (`>= 24×24px`, preferencialmente `>= 28-36px`).
- 🎵 **Produtividade de Palco & Edição:** Maximização vertical no Editor de Músicas com recolhimento de metadados, suporte a Bíblias em formato JSON, e refinamento de timers e cronômetros com presets rápidos.

### Corrigido
- **Controle Remoto Mobile — Correções Críticas e Polimento Ergonômico (`RemoteView.svelte`, `lib/components/remote/*`):**
  - Correção na URL de versículos bíblicos (`/api/bibles/${id}/books/${bookId}/chapters/${chapter}/verses`), eliminando erro de parsing JSON (`Unexpected token '<'`) causado pelo retorno da SPA fallback.
  - Parsing resiliente de slides de músicas via `extractSongSlides`, suportando `slides`, `lyrics_raw`, `sections` e `lyrics`, eliminando falso vazio ("Esta música não possui slides configurados") em louvores e hinos da Harpa Cristã.
  - Despacho canônico de apresentações rápidas com `quickPresentMedia` e `selectSlide` de `$lib/ws` via WebSocket e fallback `/api/presentation/quick-media` (substituindo rota inexistente `/api/presentation/quick`).
  - Navegação contínua entre itens da setlist ativa no card de controle ao vivo: ao alcançar o último slide de um item, o botão `Próximo Item` (`SkipForward`) avança diretamente para o primeiro slide do item seguinte (ignorando cabeçalhos de seção `kind === 'header'`); no primeiro slide, o botão `Item Anterior` (`SkipBack`) retorna para o último slide do item anterior.
  - Feedback háptico tátil (`triggerHaptic`) integrado com `navigator.vibrate` em todas as ações críticas (avanço/recuo de slides, Blackout, Limpar, Parar e alternância de temas).
  - Correção na navegação da Bíblia (`RemoteView.svelte`, `RemoteBibleTab.svelte`): ao selecionar um livro na aba `Livros`, a interface agora transita automaticamente para a aba `Capítulos` exibindo todos os capítulos disponíveis daquele livro (em vez de pular direto para o capítulo 1 em `Versículos`), permitindo ao operador escolher o capítulo antes de carregar e projetar os versículos, além de reordenar as abas na progressão natural `[ Livros, Capítulos, Versículos ]`.
  - Modularização de `RemoteView.svelte` com extração de 4 componentes acessíveis: `RemoteSetlistSheet.svelte`, `RemoteBibleSheet.svelte`, `RemotePinDialog.svelte` e `RemoteStopDialog.svelte` com conformidade WAI-ARIA completa (`role="alertdialog"`, foco automático com `data-autofocus`, armadilha de foco e fechamento em `Escape`).

### Adicionado
- **Editor de Músicas — Maximização vertical da área de letra (`SongEditorModal.svelte`, `lib/components/song-editor/*`):**
  - Novo modo de edição expandida que recolhe o formulário de metadados e entrega 100% da altura livre da coluna esquerda à barra de formatação e ao `textarea`, com barra compacta exibindo título, artista, tom e BPM.
  - Controle centralizado no cabeçalho de metadados (**Recolher** no formulário aberto e **Editar metadados** na barra compacta), eliminando botões redundantes na barra de formatação e mantendo a toolbar compacta em linha única.
  - O modo é reiniciado ao fechar e reabrir o editor e não participa do estado de alterações não salvas.

### Refatorado
- **Módulo 14 — Itens Rápidos, Divisores & Avisos (`QuickItemModal.svelte`, `lib/components/quick-item/*`):**
  - Decomposição do monólito de 225 linhas em um orquestrador enxuto de 104 linhas (`QuickItemModal.svelte`) e submódulos coesos em `frontend/src/lib/components/quick-item/`: `QuickItemHeader`, `QuickItemForm`, `QuickItemFooter`, `QuickItemConfirmDiscard`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Eliminação de `confirm()` nativo bloqueante em favor do modal acessível `QuickItemConfirmDiscard` com `role="alertdialog"`, `aria-modal="true"`, foco preso via `focusTrap.ts` e retorno ao botão gatilho.
  - Tema Claro/Escuro real: eliminação total de classes fixas escuras (`neutral-*`, `zinc-*`, `bg-black/80`, `text-white`) em favor de tokens semânticos completos (`bg-card`, `bg-background`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`, acentos esmeralda), garantindo contraste WCAG AA tanto no tema escuro quanto no claro.
  - Acessibilidade WAI-ARIA completa: estrutura correta de diálogo com `role="presentation"` no overlay backdrop e `role="dialog"`, `aria-modal="true"`, `aria-labelledby="quick-item-title"` e `aria-describedby="quick-item-desc"` no painel interno. Foco inicial no campo de título, foco aprisionado via `focusTrap.ts`, fechamento hierárquico com `Escape` e retorno de foco ao elemento gatilho ao fechar.
  - Piso tipográfico `>= 11px` na dica de auxílio de slides e alvos táteis confortáveis em botões (`>= 32px`).
  - Atalhos de teclado: `⌘Enter` / `Ctrl+Enter` para salvar diretamente e delegação de tecla `Escape` no `AdminView`.
- **Módulo 13 — Editor de Cronômetros & Timers (`TimerEditorModal.svelte`, `lib/components/timer-editor/*`):**
  - Decomposição do monólito de 303 linhas em um orquestrador enxuto de 134 linhas (`TimerEditorModal.svelte`) e submódulos coesos em `frontend/src/lib/components/timer-editor/`: `TimerEditorHeader`, `TimerDurationSelector`, `TimerSubtitleField`, `TimerAdvancedOptions`, `TimerEditorFooter`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Tema Claro/Escuro real: eliminação total de classes fixas escuras (`neutral-*`, `zinc-*`, `bg-black/80`, `text-white`) em favor de tokens semânticos completos (`bg-card`, `bg-background`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`, acentos âmbar), garantindo contraste WCAG AA tanto no tema escuro quanto no claro.
  - Acessibilidade WAI-ARIA completa: estrutura correta de diálogo com `role="presentation"` no overlay backdrop e `role="dialog"`, `aria-modal="true"`, `aria-labelledby="timer-editor-title"` e `aria-describedby="timer-editor-desc"` no painel interno. Foco aprisionado via `focusTrap.ts`, foco inicial no título ao abrir, atalho global `Escape` e retorno de foco ao elemento gatilho ao fechar.
  - Presets e opções acessíveis: lista de presets rápidos com semântica de rádio (`role="radiogroup"` / `role="radio"`, `aria-checked`), campos numéricos com labels associadas e switch de Overtime com `role="switch"` e estado anunciado.
  - Piso tipográfico `>= 11px` no badge de destino (`text-xs`) e alvos táteis confortáveis em botões e presets (`>= 30px` e `>= 32px`).
  - Atalhos de teclado: `⌘Enter` / `Ctrl+Enter` para salvar e adicionar diretamente à setlist (ou salvar na biblioteca).
- **Módulo 12 — Compartilhamento e Streaming de Saídas (`ShareOutputsModal.svelte`, `lib/components/share-outputs/*`):**
  - Decomposição do monólito de 313 linhas em um orquestrador enxuto de 100 linhas (`ShareOutputsModal.svelte`) e submódulos coesos em `frontend/src/lib/components/share-outputs/`: `ShareOutputsHeader`, `ShareOutputsTabs`, `ShareOutputsQrView`, `ShareOutputsFooter`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Tema Claro/Escuro real: eliminação total de classes fixas escuras (`neutral-*`, `zinc-*`, `bg-black/80`) em favor de tokens semânticos completos (`bg-card`, `bg-background`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`), garantindo contraste WCAG AA tanto no tema escuro quanto no claro.
  - Acessibilidade WAI-ARIA completa: estrutura correta de diálogo com `role="presentation"` no overlay backdrop e `role="dialog"`, `aria-modal="true"`, `aria-labelledby="share-outputs-title"` e `aria-describedby="share-outputs-desc"` no painel interno. Foco aprisionado via `focusTrap.ts`, fechamento no `Escape` e navegação acessível nas abas com `tabindex` dinâmico.
  - Linha de abas acessível: `role="tablist"` com `role="tab"`, estados `aria-selected`, navegação por setas (`ArrowLeft`/`ArrowRight`/`Home`/`End`) e alvos táteis confortáveis `>= 32px`.
  - Apresentação e cópia acessíveis: QR Code de alto contraste, caixa de URL com botão Copiar com anúncio em região viva acessível (`aria-live="polite"`) e prevenção de cliques múltiplos via debounce.
  - Piso tipográfico `>= 11px` em legendas, badges e rodapé, e alvos táteis confortáveis em botões e links de navegação.
- **Módulo 11 — Seletor de Imagens & Mídias Locais (`ImageSelectorModal.svelte`, `lib/components/image-selector/*`):**
  - Decomposição do monólito de 470 linhas em um orquestrador enxuto de 145 linhas (`ImageSelectorModal.svelte`) e módulos coesos em `frontend/src/lib/components/image-selector/`: `ImageSelectorHeader`, `ImageSelectorModeTabs`, `ImageSelectorFolderFilter`, `ImageSelectorGrid`, `ImageSelectorFolderList`, `ImageSelectorFooter`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Eliminação de `alert()` nativo bloqueante em favor de banner inline acessível (`role="alert"`), sem bloqueio da thread da aplicação.
  - Tema Claro/Escuro real: substituição de backdrop fixo `bg-black/80` por token semântico `bg-background/80`, com contraste WCAG AA nos dois temas.
  - Acessibilidade WAI-ARIA completa: diálogo com `role="dialog"`, `aria-modal="true"`, `aria-labelledby`/`aria-describedby`, armadilha de `Tab` via `focusTrap.ts`, foco inicial no input de busca ao abrir, atalho global `Escape` e confirmação via `⌘Enter` / `Ctrl+Enter`.
  - Semântica de seleção aprimorada: cards de imagem com `role="checkbox"`, `aria-checked`, teclado `Enter`/`Space` e clique duplo; seleção de pastas com `role="radiogroup"` / `role="radio"`.
  - Piso tipográfico `>= 11px` em legendas e caminhos de pastas; filtros de pasta com alvos táteis confortáveis `>= 28px`.
- **Módulo 10 — Seletor de Fundos & Gradientes (`BackgroundSelectorModal.svelte`, `lib/components/background-selector/*`):**
  - Decomposição do monólito de 395 linhas em um orquestrador enxuto de 99 linhas (`BackgroundSelectorModal.svelte`) e módulos coesos em `frontend/src/lib/components/background-selector/`: `BackgroundHeader`, `BackgroundToolbar`, `BackgroundSidebar`, `BackgroundCard`, `BackgroundGrid`, `BackgroundFooter`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Tema Claro/Escuro real: substituição de backdrop rígido `bg-black/80` por token semântico `bg-background/80`, e aplicação de `bg-card`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground` com contraste WCAG AA.
  - Acessibilidade WAI-ARIA completa: diálogo com `role="dialog"`, `aria-modal="true"`, `aria-labelledby`/`aria-describedby`, armadilha de `Tab` via `focusTrap.ts`, foco inicial no input de busca e fechamento global com `Escape`.
  - Correção de semântica interativa: eliminação de aninhamento inválido de botões dentro de `<div role="button">` nos cards, tornando cada cartão um único botão acessível com `aria-pressed` e suporte a `Enter`/`Space`.
  - Piso tipográfico `>= 11px` em todos os badges de categorias, badges de vídeo/animado e previews; alvos táteis confortáveis `>= 28×28px`.
- **Módulo 9 — Gerenciador de Setlists (`SetlistModal.svelte`, `lib/components/setlist-editor/*`):**
  - Decomposição do monólito de 457 linhas em um orquestrador enxuto de 132 linhas (`SetlistModal.svelte`) e módulos coesos em `frontend/src/lib/components/setlist-editor/`: `SetlistHeader`, `SetlistMetadata`, `SetlistWallpaperSelector`, `SetlistConfirmDiscard`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Tema Claro/Escuro real: eliminação total de `neutral-*`, `zinc-*`, `bg-black/80` e `text-white` em favor de tokens semânticos (`bg-card`, `bg-background`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`), garantindo contraste WCAG AA nos dois temas.
  - Eliminação do `confirm()` nativo bloqueante em favor do modal acessível `SetlistConfirmDiscard` com `role="alertdialog"`, trap de foco e retorno ao botão gatilho.
  - Acessibilidade WAI-ARIA completa: diálogo com `aria-labelledby`/`aria-describedby`, armadilha de `Tab` via `focusTrap.ts`, foco inicial no título, galeria de wallpapers com `aria-label` descritivo e seletor de modo (`Preencher`, `Ajustar`, `Centralizar`, `Repetir`) com semântica de rádio.
  - Piso tipográfico `>= 11px` (eliminado `text-[9px]`), alvos táteis confortáveis `>= 28×28px` e atalhos multiplataforma `⌘Enter` / `Ctrl+Enter` para salvar e `Escape` hierárquico.
- **Módulo 8 — Cronogramas & Agendas de Culto (`ScheduleEditorModal.svelte`, `lib/components/schedule-editor/*`):**
  - Decomposição do monólito de 653 linhas em um orquestrador de 172 linhas e módulos coesos em `frontend/src/lib/components/schedule-editor/`: `ScheduleEditorHeader`, `ScheduleEditorMetadata`, `ScheduleEditorPresets`, `ScheduleEditorEventsList`, `ScheduleEditorEventCard`, `ScheduleEditorPreview`, `ScheduleEditorConfirmDiscard`, `controller.svelte.ts`, `types.ts` e `defaults.ts`.
  - Tema Claro/Escuro real: eliminação total de `neutral-*`, `zinc-*`, `bg-black/80` e `text-white` em favor de tokens semânticos (`bg-card`, `bg-background`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`), com badges e destaques contrastantes nos dois modos.
  - Eliminação de `confirm()` nativo em favor do modal acessível `ScheduleEditorConfirmDiscard` com `role="alertdialog"`, trap de foco e retorno ao botão gatilho.
  - Acessibilidade WAI-ARIA completa: modal com `aria-labelledby`/`aria-describedby`, cards de evento com `role="group"`, botões de reordenação com `aria-label` descritivo contextual e alvos `>= 28×28px`.
  - Piso tipográfico `>= 11px` em todos os badges, campos e prévias de palco; atalhos multiplataforma `⌘Enter` / `Ctrl+Enter` para salvar e `Escape` hierárquico.
- **Módulo 7 — Editor de Músicas e Repertório (`SongEditorModal.svelte`, `lib/components/song-editor/*`):**
  - Decomposição do monólito de 1.362 linhas em um orquestrador de 198 linhas e módulos coesos em `frontend/src/lib/components/song-editor/`: `SongEditorHeader`, `SongEditorMetadata`, `SongEditorToolbar`, `SongEditorLyrics`, `SongEditorPreview`, `SongEditorConfirmDiscard`, `controller.svelte.ts`, `defaults.ts`, `menus.ts`, `payload.ts`, `slides.ts`, `songEditorApi.ts` e `types.ts`.
  - Tema Claro/Escuro real: remoção de `neutral-*`, `bg-black/80` e `text-white` em favor de tokens semânticos (`bg-card`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`); o preview usa formatação segura por tema e as badges de seção ganharam contraste no tema claro.
  - Diálogo acessível de descarte com `role="alertdialog"`, `aria-labelledby`/`aria-describedby`, armadilha de `Tab`, `Escape` e retorno de foco no lugar de `confirm()` nativo.
  - Pilha de `Escape` corrigida (menu de contexto → confirmação de descarte → modal) no `AdminView`, que deixou de fechar o editor diretamente e passou a delegar a tecla ao módulo; foco inicial no título, `Tab` preso ao diálogo e atalhos de formatação/`⌘S` preservados.
  - Piso tipográfico `>= 11px`, alvos interativos `>= 28×28px`, `aria-busy` no botão de salvar e contadores de linhas/seções no editor de letras.
- **Módulo 6 — Paleta de Comandos ⌘K (`CommandPalette.svelte`, `lib/components/command-palette/*`):**
  - Decomposição do monólito de 1.311 linhas em um orquestrador de 167 linhas e subcomponentes coesos (`CommandPaletteHeader`, `CommandPaletteTabs`, `LocalSongsResults`, `BibleSearchResults`, `OnlineLyricsResults`, `CommandPaletteShortcuts`), com estado e regras centralizados em `controller.svelte.ts`.
  - Tema Claro/Escuro real em todo o módulo: remoção total de `zinc-*`, `bg-black/80` e `text-white` em favor de tokens semânticos (`bg-popover`, `bg-card`, `bg-muted`, `border-border`, `text-foreground`, `text-muted-foreground`).
  - Acessibilidade WAI-ARIA: combobox com `aria-controls`/`aria-activedescendant`, `listbox` próprio por aba contendo apenas `option`/`group` (seletor de versão, alertas e estados vazios ficam fora do listbox), abas com setas/`Home`/`End` e atalhos `Ctrl/Cmd+1/2/3`; a tecla `Tab` deixa de ser sequestrada.
  - Buscas bíblica e online com `AbortController` e sequência de requisições, eliminando respostas fora de ordem em digitação rápida; falhas exibem `role="alert"` com “Tentar novamente”.
  - Piso tipográfico de 11px em dicas e `<kbd>`, alvos interativos `>= 24×24px` e remoção da classe Tailwind inválida `py-0.2`.
- **Módulo 5 — Equipes & Escalas (`TeamsModal.svelte`, `lib/components/teams/*`, `lib/teams.ts`):**
  - Decomposição do modal monolítico (1.788 → 348 linhas) em um orquestrador enxuto e módulos coesos: `TeamsHeader.svelte`, `TeamsRosterTab.svelte`, `TeamsMembersTab.svelte`, `TeamsDepartmentsTab.svelte`, `TeamsSubDialog.svelte`, `TeamsConfirmDialog.svelte`, `RosterFormModal.svelte`, `AssignMemberModal.svelte`, `MemberFormModal.svelte`, `DeptFormModal.svelte`, `teamConstants.ts` e `focusTrap.ts`.
  - Carga acionada apenas na borda de abertura (`open: false → true`) com `AbortController` e sequência de requisições, eliminando loops em `$effect` e respostas fora de ordem; abas visitadas permanecem montadas (`class:hidden` + `visitedTabs`).
  - Pilha de `Escape` fecha somente o topo (confirmação → submodal → modal) e o foco retorna ao gatilho ao fechar.
  - Abas WAI-ARIA (`tablist`/`tabpanel`) com navegação por setas, `Home` e `End`; alvos de toque `>= 24×24px`, texto funcional `>= 11px` e `aria-label` em controles apenas com ícone.
  - Tema Claro/Escuro real em todo o módulo: chips de departamento, status de presença, cartões, formulários, controles e minimapa do Svelte Flow passam a usar tokens semânticos (`bg-card`, `text-foreground`, `border-border`, `bg-muted`), inclusive `colorMode` reativo no canvas.
  - Zero `alert()`/`confirm()` nativos: confirmações destrutivas usam `ConfirmModal` (z-50), submodais em `z-[45]` e o backdrop principal em `z-40`; falhas exibem banner `role="alert"` com “Tentar novamente” e toasts.
  - Funções reais de escala (`Titular`, `Auxiliar`, `Apoio`) propagadas para o fluxo, a grade e o controle remoto por meio de `isRosterLeadRole`/`formatRosterRoleLabel`.
  - `lib/teams.ts` ganhou `ensureOk` (mensagens de erro reais do backend) nas mutações e `AbortSignal` nas leituras.

### Corrigido
- **Módulo 7 — Editor de Músicas e Repertório (`AdminView.svelte`, `SongEditorModal.svelte`):**
  - A tecla `Escape` no editor volta a fechar primeiro o menu de contexto e depois a confirmação de descarte; o `AdminView` não fecha mais o editor à força, preservando as alterações não salvas até a confirmação explícita.
  - O foco retorna ao elemento que abriu o editor após fechar, e o botão de salvar expõe `aria-busy` durante a gravação.
- **Módulo 5 — Equipes & Escalas (`TeamsModal.svelte`, `lib/components/teams/*`):**
  - Ao abrir o modal principal, o foco vai para a aba ativa e a tecla `Tab` fica presa ao diálogo (novo helper compartilhado `teams/focusTrap.ts`), em vez de escapar para os controles do `AdminView` atrás do backdrop.
  - O banner `role="alert"` com **Tentar novamente** passou para o orquestrador e continua visível nas abas Escala, Membros e Departamentos quando a carga falha offline.
  - `TeamsSubDialog.svelte` usa `$props.id()` para gerar `aria-labelledby`/`aria-describedby` estáveis, eliminando o `Math.random()` frágil, e reaproveita a armadilha de `Tab` compartilhada.
  - Checkboxes de departamento em `MemberFormModal.svelte` com linha de `28px` e caixa `w-4 h-4 shrink-0`; `canControlRemote` agora inicia desligado, igual ao reset de abertura do formulário.
  - Estados vazios de Escala, Membros e Departamentos deixam de ser esmagados em `1024×768` com o banner offline visível: a aba Escala rola (`overflow-y-auto` sem escala, `overflow-hidden` com escala), os três estados vazios usam `min-h-full` + `p-4 sm:p-8` e ícone/botão **Criar Primeira Escala** recebem `shrink-0` (altura mínima de `36px`).
  - `ensureOk` em `lib/teams.ts` descarta corpos HTML de proxy/erro (`text/html`, `<!doctype`, `<html`) em favor de `"{fallbackMessage} (HTTP {status})"` e limita mensagens a 220 caracteres; o banner `role="alert"` em `TeamsModal.svelte` usa `max-h-24 overflow-y-auto` e `[overflow-wrap:anywhere]` para não deformar os painéis de aba.
- **Integridade de tipos e revisão visual (`AdminView.svelte`, `ScheduleEditorModal.svelte`, `ShareOutputsModal.svelte`, `LowerThirdView.svelte`):**
  - `AdminView.svelte` deixa de exportar a interface `SetlistSectionGroup` dentro da instância do componente e passa a ler `artist_or_ref` do playback de áudio (o tipo `AudioTrack` não possui `artist`).
  - `ScheduleEditorModal.svelte` tolera `details` ausente na programação (`(ev.details || '').trim()`) e `ShareOutputsModal.svelte` valida `networkInfo` antes de comparar o IP local.
  - Tema `bar` do Lower Third troca a barra lateral de `6px` por um realce `inset 3px` em `box-shadow` (preservando a sombra `shadow-2xl`), eliminando o padrão de aba lateral apontado pelo detector.

## [0.6.1] - 2026-11-14

### Destaques da Versão
A versão **0.6.1** entrega um amplo endurecimento de estabilidade, acessibilidade, suporte real ao Tema Claro/Escuro, segurança operacional ao vivo e modularização em quatro áreas centrais da interface do OpenPresenter, além da compilação Docker nativa paralela para ARM64 e AMD64:
- 🛡️ **Segurança Ao Vivo & Controle Remoto PWA (`/remote`):** Proteção contra disparo acidental com Modo **`2 Toques`**, confirmação acessível antes de parar a projeção ao vivo (`Parar`), bloqueio do bypass por PIN padrão `'1234'` quando há PIN configurado ou falha de rede, confirmação em 2 etapas para voluntários sem PIN, correção do crash em `Bíblia → Livros` (`filteredBooks`) e acesso de consulta na aba `Setlist` para voluntários.
- 🎨 **Tema Claro & Escuro Reais + Tokens Semânticos:** Inicialização de tema compartilhada em toda a aplicação (`initAppTheme()`), sincronização entre abas via `storage`, remoção de superfícies fixas escuras (`neutral-*`/`black`) nos 4 módulos refatorados, contraste WCAG AA em alertas e adaptação completa dos cartões, previews e notificações (`Sonner.svelte`).
- ♿ **Acessibilidade (WAI-ARIA), Teclado & Proteção de Atalhos:** Modais e diálogos acessíveis (`ConfirmModal.svelte` e `RemoteDialog.svelte`) com `role="dialog"`/`alertdialog`, `Escape`, armadilha de `Tab` e retorno de foco; `tablist` sem controles misturados e navegação por setas; bloqueio de atalhos globais de palco sobre botões, inputs e modais abertos; destravamento do zoom mobile em `index.html`; piso tipográfico `>= 11px` e alvos `>= 24×24px`.
- 🧩 **Modularização & Resiliência de Rede Offline:** Decomposição de `BottomPanel.svelte` (4.673 → 832 linhas em `bottom-panel/*`), `SettingsModal.svelte` (7.535 → 1.270 linhas em `settings/*`) e `RemoteView.svelte` (2.578 → 1.150 linhas em `remote/*` + `remoteData.ts`); eliminação de loops de refetch/retry em `$effect` no preview sem servidor e backoff exponencial no WebSocket (`ws.ts`).
- ⚡ **CI/CD Docker Multi-Arquitetura Nativo:** Pipeline paralela em runners nativos `ubuntu-latest` (`linux/amd64`) e `ubuntu-24.04-arm` (`linux/arm64`) eliminando emulação QEMU.

### Adicionado
- **Arquitetura Modular do Frontend (`frontend/src/lib/components/` e `frontend/src/lib/remoteData.ts`):**
  - **Painel Inferior (`bottom-panel/`):** Extração de `SongsTab.svelte`, `ImagesTab.svelte`, `VideosTab.svelte`, `AudiosTab.svelte`, `BackgroundsTab.svelte`, `OthersTab.svelte`, `ConfirmModal.svelte`, `CreateFolderModal.svelte` e `folderTree.ts`.
  - **Configurações (`settings/` e `settings/tabs/`):** Extração dos primitivos reutilizáveis (`SettingsToggle.svelte`, `SettingsRangeField.svelte`, `SettingsSelectMenu.svelte`, `BibleEditModal.svelte`, `types.ts`) e das 14 abas de domínio (`AppearanceTab`, `PublicDisplayTab`, `StageMonitorTab`, `LowerThirdTab`, `OutputsTab`, `LyricsBackgroundsTab`, `SongsTab`, `BiblesTab`, `FilesTab`, `SectionsTab`, `ChurchBrandTab`, `ShortcutsTab`, `LogsTab`, `AboutTab`).
  - **Controle Remoto PWA (`remote/` e `remoteData.ts`):** Extração de `RemoteDialog.svelte`, `RemoteHeader.svelte`, `RemoteLiveControlCard.svelte`, `RemoteBottomNav.svelte`, `RemoteHomeTab.svelte`, `RemoteSetlistTab.svelte`, `RemoteSongsTab.svelte`, `RemoteBibleTab.svelte` e `RemoteTeamTab.svelte`, além de `remoteData.ts` com fetchers tipados e validação de PIN.
  - **Diretrizes Permanentes (`docs/architecture/frontend-standards.md`, `PRODUCT.md`, `AGENTS.md`, `GEMINI.md`, `docs/architecture/overview.md`):** Documentação consolidada de tema dual WCAG AA, WAI-ARIA, prevenção de loops em `$effect`, modularização e validação em browser (`1024×768` e `1440×900`).

### Otimizado
- **CI/CD Docker Multi-Arquitetura com Runners Nativos ARM64 e AMD64 (`.github/workflows/docker-publish.yml`):**
  - Substituição da emulação por software com QEMU por compilação nativa distribuída em matriz de runners paralelos (`ubuntu-latest` para `linux/amd64` e `ubuntu-24.04-arm` com 4 vCPUs nativas para `linux/arm64`).
  - Publicação das imagens por digest imutável com escopos de cache isolados por arquitetura (`type=gha,scope=build-${{ matrix.platform-id }}`).
  - Job de merge leve que coleta os digests via artefatos do GitHub Actions e monta a lista de manifestos fat multi-plataforma usando `docker buildx imagetools create` no GHCR e Docker Hub.
  - Redução drástica do tempo de execução total de build de > 1h30 para aproximadamente 4 a 6 minutos.
- **Desempenho e Rede Offline-First (`BottomPanel.svelte`, `RemoteView.svelte`, `ws.ts`):**
  - Carregamento sob demanda das abas do painel inferior e do controle remoto com guarda de tentativa (`*Attempted`), preservando abas montadas via `class:hidden` e mantendo zero requisições ociosas ao carregar em estado recolhido/deslogado.
  - WebSocket (`ws.ts`) com reconexão em backoff exponencial (`2s` até o teto de `15s`), pausa quando a aba está oculta (`document.hidden`) e encerramento explícito via `closeWebSocket()`.
  - Remoção de refetch repetido de setlist em cada evento `state_updated` (`lastSyncedSetlistId` em `RemoteView.svelte`) e uso consistente de `AbortController` nas buscas.

### Corrigido
- **Mesa Principal & Painéis de Apoio (`AdminView.svelte`, `SystemMetricsFooter.svelte`, `TimerControlPanel.svelte`, `ContextMenu.svelte`, `MediaItemRow.svelte`):**
  - Proteção dos atalhos globais de teclado para não interferir em botões, campos de texto ou modais abertos; correção do scroll para cards de slide por ID composto estável; distinção entre `Limpar` e `Fundo`; renderização clara de `fetchError` na telemetria de sistema; navegação por teclado em menus de contexto e reordenação na setlist (`Alt+Seta`).
  - Preservação do estado de capítulo/busca no `BiblePanel.svelte` ao alternar abas ou recolher o painel e eliminação de controles `<button>` aninhados nos cartões de versículo.
- **Painel de Configurações (`SettingsModal.svelte`, `displaySettings.ts`, `updater.ts`, `media.ts`):**
  - Substituição de `confirm()`/`alert()` nativos e fechamento inseguro com alterações não salvas por confirmação via `ConfirmModal.svelte`; persistência assíncrona honesta com `readHttpError` em configurações de exibição/atualizações; remoção de chamada inexistente `savePublicSettings()`; foco e `Escape` em camadas nas janelas e seletores.
- **Controle Remoto PWA (`RemoteView.svelte`, `RemoteLogin.svelte`, `remoteData.ts`, `teams.ts`, `types.ts`, `index.html`, `manifest-remote.webmanifest`):**
  - Correção do crash em `Bíblia → Livros` (`filteredBooks`), assinatura de `controlAudioPlayback(action, options?)` com suporte a `AudioPlaybackState.url`, parser de letras (`parseRawLyrics(...).slides`) e rótulo correto de liderança (`isRosterLeadRole('lead')` / `formatRosterRoleLabel`).
  - Correção do rodapé cortado em viewport mobile (`h-dvh overflow-hidden` em `RemoteLogin.svelte`), destravamento de zoom em `index.html`, `orientation: "any"` no manifesto PWA e encerramento limpo da sessão ao sair.

## [0.6.0] - 2026-11-08

### Destaques da Versão
A versão **0.6.0** é um marco de expansão e robustez operacional para o OpenPresenter, introduzindo suporte a servidores headless e Docker, gestão de arquivos e pastas no disco com File Explorer, árvore hierárquica visual de mídias, desacoplamento completo do cronômetro de palco na parada de projeção e correção imediata da troca de versão da Bíblia:
- 🐳 **Suporte Oficial a Docker & Servidor Headless:** Desacoplamento de dependências gráficas (`tao`, `muda`, `tray-icon`, `open`) via feature `tray` no `op-admin`. `Dockerfile` multi-stage oficial leve (Alpine + Bookworm Slim) e `docker-compose.yml` para implantação em servidores locais ou VPS, com encerramento gracioso via `SIGTERM` e pipeline CI/CD multi-arquitetura (`amd64` e `arm64`) para Docker Hub e GHCR.
- 📁 **Gerenciamento de Pastas com Criação Física e Navegação File Explorer:** Criação real de diretórios no sistema de arquivos local (`POST /api/media/folders/create-dir`) para imagens e vídeos, botão "+ Pasta" com modal de criação rápida, visualização estilo File Explorer na grade com cartões clicáveis, contadores, navegação por breadcrumbs multinível, botão "Subir um nível" e upload direcionado à pasta atualmente aberta.
- 🌳 **Árvore Hierárquica Visual de Pastas:** Navegação lateral de imagens em árvore multinível (`buildFolderTree`) com recuo proporcional (`depth`), linhas guias verticais conectivas, botões chevrons para expandir/recolher pastas individualmente e autoexpansão inteligente dos ramos pais ao selecionar subpastas internas.
- ⏱️ **Desacoplamento do Cronômetro de Palco e Itens de Timer ao Parar Projeção / ESC:** Pressionar Escape ou clicar em "Parar Apresentação" agora cessa exclusivamente a projeção na tela pública, preservando a contagem do cronômetro no monitor de retorno do palco (Stage Display) e console do operador até controle explícito no painel.
- 📖 **Troca Instantânea de Versão da Bíblia na Aba da Bíblia:** Correção no manipulador de seleção e invalidação unívoca de chaves do DOM por versão, recarregando e exibindo imediatamente o texto dos versículos na versão selecionada.

### Adicionado
- **Hierarquia Visual de Pastas na Barra Lateral de Mídias (`BottomPanel.svelte`):**
  - **Árvore de Diretórios Multinível (`FolderTreeNode` e `buildFolderTree`):** Transformação da lista plana de subpastas na aba de Imagens em uma visualização em árvore com suporte a múltiplos níveis de aninhamento para a Pasta do App e Pastas Mapeadas.
  - **Indentação Proporcional e Linhas Guias:** Indentação calculada por nível de profundidade (`depth * 12 + 6px`) com linhas guias verticais conectivas para evidenciar com clareza quais pastas estão dentro de outras.
  - **Controle de Expansão/Recolhimento e Autoexpansão:** Botões chevrons para colapsar e expandir subpastas individualmente, com abertura automática preventiva dos ramos pais ao selecionar uma pasta interna no File Explorer ou na árvore.
  - **Largura Ergonômica:** Ajuste da barra lateral para `w-56` (14rem) proporcionando espaço confortável para navegação multinível.
- **Criação de Pastas e Navegação Estilo File Explorer nas Abas de Mídias (`op-admin/src/routes.rs`, `BottomPanel.svelte`, `media.ts`):**
  - **Criação Física de Diretórios no Disco (`POST /api/media/folders/create-dir`):** Endpoint seguro com sanitização contra path traversal para criar pastas e subpastas físicas diretamente em `<data_dir>/media/images`, `<data_dir>/media/videos` ou em pastas mapeadas.
  - **Descoberta de Subpastas Físicas (`GET /api/media/app-subfolders`):** Listagem recursiva de subpastas do app para imagens e vídeos, incluindo pastas recém-criadas vazias com contagem zero de arquivos.
  - **Upload Direcionado à Subpasta Aberta:** Suporte a parâmetro `subfolder` e `folder_id` nos endpoints `POST /api/media/images/upload` e `POST /api/media/videos/upload`, garantindo que arquivos importados sejam salvos na subpasta aberta no painel.
  - **Navegação File Explorer & Breadcrumbs nas Abas de Imagens e Vídeos:** Botão "+ Pasta" na barra de ações, modal de criação acessível com indicação clara do caminho de destino, cartões de pasta clicáveis estilo navegador de arquivos na área principal de mídias, contadores de itens, breadcrumbs com navegação multinível e botão "Subir um nível".
- **Suporte a Docker e Execução em Servidor Headless sem System Tray (`op-admin`, `Dockerfile`, `docker-compose.yml`):**
  - **Feature Flag Opcional `tray` (`op-admin`):** Desacoplamento das dependências gráficas (`tao`, `muda`, `tray-icon` e `open`) através da feature `tray`, habilitada por padrão (`default = ["tray"]`) para compilações desktop, mas desativável via `--no-default-features` para ambientes de servidor puro e contêineres Docker, eliminando a necessidade de pacotes gráficos do Linux (`libgtk-3-dev`, `libappindicator3-dev`, `libx11-dev`).
  - **Isolamento do Ciclo de Vida do Processo (`crates/op-admin/src/process.rs`):** Extração da rotina `restart_application()` do módulo de tray para módulo próprio, garantindo que reinicializações de servidor agendadas via API REST (`POST /api/system/restart`) continuem plenamente operacionais mesmo sem interface gráfica.
  - **Encerramento Gracioso em Unix (`SIGTERM` e `SIGINT`):** Escuta assíncrona combinada de sinais `tokio::signal::unix::{signal, SignalKind}` permitindo que o comando `docker stop` encerre o processo do OpenPresenter de forma imediata e graciosa, sem bloqueio de 10 segundos e protegendo transações do SQLite WAL.
  - **Dockerfile Multi-Stage Oficial:** Construção em 3 estágios (compilação do frontend Svelte em `node:22-alpine`, compilação do servidor Axum em `rust:1.85-slim-bookworm` com `--no-default-features` e imagem final ultraleve e segura em `debian:bookworm-slim` com usuário não-root `openpresenter`, healthcheck HTTP em `/api/status`, volume `/data` e porta `18080`).
  - **Orquestração com Docker Compose (`docker-compose.yml`):** Configuração pronta para implantação em servidores Linux locais, mini-PCs e VPS com persistência em volume nomeado `openpresenter_data` e reinício automático (`restart: unless-stopped`).
  - **Documentação de Arquitetura & Decisões:** Criação da especificação técnica `docs/specs/2026-11-07-suporte-docker-e-servidor-headless.md`, plano de execução `docs/plans/2026-11-07-suporte-docker-e-servidor-headless.md`, decisão arquitetural `docs/decisions/0015-suporte-docker-e-servidor-headless-sem-system-tray.md` e atualização do `overview.md` e `README.md`.
- **Pipeline CI/CD de Publicação Automática de Imagens Docker (`.github/workflows/docker-publish.yml`):**
  - Workflow automatizado com compilação multi-arquitetura (`linux/amd64` e `linux/arm64`) utilizando Docker Buildx e emulação QEMU.
  - Publicação unificada no Docker Hub (`<usuario>/openpresenter`) e GitHub Container Registry (`ghcr.io/<org>/openpresenter`) acionada por tags Git `v*` ou disparo manual via `workflow_dispatch`.
  - Mapeamento automático de versionamento SemVer (`x.y.z`, `x.y`, `latest`), metadados OCI e aceleração de compilação via cache nativo GHA (`type=gha`).

### Corrigido
- **Desacoplamento do Timer de Palco e Itens de Timer ao Parar Apresentação / ESC (`op-admin/src/state.rs`, `AdminView.svelte`):**
  - Pressionar a tecla ESC (inclusive repetidas vezes) ou acionar o botão "Parar Apresentação" agora cancela estritamente a projeção de slides/mídias na tela pública, mantendo o cronômetro do monitor de retorno de palco (Stage Display) e do painel do operador rodando ininterruptamente.
  - O cronômetro passa a ser pausado, parado ou reiniciado unicamente através dos botões dedicados de controle no painel de timer (`TimerControlPanel.svelte`).
- **Troca Imediata de Versão da Bíblia na Aba da Bíblia (`BiblePanel.svelte`):**
  - Correção no manipulador de alteração do `<select>` de versão da Bíblia capturando imediatamente o valor selecionado do evento `onchange` (`handleVersionChange`).
  - Atualização da chave de renderização do bloco de versículos para `${selectedBibleId}-${v.book_id}-${v.chapter}-${v.verse}`, forçando o Svelte a substituir completamente os cartões e renderizar o texto fiel da nova versão escolhida sem reaproveitamento indevido de nós do DOM.
  - Inclusão da versão na verificação de `targetPassage` para atualizações corretas via Command Palette ou atalhos de busca.

## [0.5.1] - 2026-11-07

### Destaques da Versão
A versão **0.5.1** consolida a portabilidade e segurança de dados do OpenPresenter através de um sistema completo e autocontido de Backup e Migração de Instalação, além de aprimorar a experiência de sincronização com a limpeza automática de mensagens de retorno do cronômetro:
- 📦 **Exportação e Importação Completa (Backup & Migração):** Criação e restauração de pacotes autocontidos `.opbackup` (ZIP Deflate) com snapshot atômico do banco SQLite via API nativa `rusqlite::backup::Backup`, proteção contra Zip Slip, checagem física de integridade (`PRAGMA integrity_check`), migrações incrementais automáticas e empacotamento completo de todas as mídias (imagens, vídeos, áudios, papéis de parede, marca da igreja, bíblias e fontes customizadas).
- 🔍 **Inspeção Prévia e Interface Amigável:** Nova seção dedicada em Configurações > Arquivos & Mídias com download em 1 clique, seletor de arquivos de backup, modal de inspeção com estatísticas detalhadas (músicas, setlists, membros, mídias e tamanho) antes da substituição e recarga instantânea em tempo real sincronizada via WebSocket.
- ⏱️ **Limpeza Automática da Mensagem de Retorno do Timer:** Ao término da contagem regressiva (`00:00`) ou parada da apresentação (`stop_presentation`), a mensagem de retorno (`stage_message`) é limpa automaticamente em todas as saídas conectadas (Telão Público, Monitor de Retorno/Palco, Previews e Console do Operador), evitando textos residuais ou desatualizados.

### Adicionado
- **Exportação e Importação Completa de Dados da Aplicação (Backup & Migração):**
  - **Snapshot Atômico do Banco SQLite (`op-db`):** Métodos `Database::backup_to_file` e `Database::restore_from_file` utilizando a API nativa de Online Backup do SQLite (`rusqlite::backup::Backup`), garantindo atomicidade transacional e integridade sem risco de bloqueios de arquivo no Windows/Linux/macOS ou inconsistências de arquivos `-wal`/`-shm`.
  - **Validação Preventiva de Integridade & Migrações Automáticas:** Checagem física com `PRAGMA integrity_check`, validação de versão do schema rejeitando backups de versões futuras e aplicação automática de migrações pendentes em backups criados em versões anteriores do aplicativo.
  - **Empacotamento Completo em Formato ZIP (.opbackup):** Módulo `crates/op-admin/src/backup.rs` com suporte a compressão Deflate, empacotando o banco SQLite, manifesto padronizado (`manifest.json`), imagens (`media/images`), papéis de parede (`media/wallpapers`), vídeos (`media/videos`), áudios (`media/audios`), identidade da igreja (`media/church_brand`), bíblias (`bibles`) e fontes customizadas (`fonts`).
  - **Defesa em Profundidade contra Zip Slip:** Sanitização rigorosa contra tentativas de *directory traversal*, rejeitando arquivos com componentes relativos (`..`), caminhos absolutos ou tentativas de escape do diretório base.
  - **Endpoints REST na API Axum (`op-admin`):**
    - `GET /api/backup/export`: download do pacote `.opbackup` gerado em tempo de execução com opções de inclusão configuráveis via query parameters.
    - `POST /api/backup/inspect`: inspeção prévia de pacotes sem efeitos colaterais, validando integridade e retornando estatísticas quantitativas (músicas, setlists, membros, mídias e tamanho do arquivo).
    - `POST /api/backup/import`: restauração atômica do banco e extração de arquivos, recarga em tempo real do `AppState` em memória (`reload_from_database`), broadcast WebSocket (`ReloadClients` / `SyncState`) e auditoria no histórico de logs.
    - Suporte híbrido a upload binário direto (`application/zip`) e JSON com `content_base64` ou `source_path`.
  - **Interface de Usuário em Configurações (`SettingsModal.svelte`):** Nova seção "Backup & Migração de Instalação" na aba "Arquivos & Mídias" com card de exportação em 1 clique, card de importação de arquivos, modal de inspeção prévia com resumo estatístico, alerta de confirmação e recarga sincronizada do app.
  - **Documentação OpenAPI 3.0 / Swagger UI:** Atualização da especificação interativa offline com tag dedicada `Backup` e documentação completa dos endpoints.

### Corrigido
- **Limpeza Automática da Mensagem de Retorno ao Finalizar Timer no Public e Palco (`op-admin/state.rs`, `StageView.svelte`):**
  - **Término da Contagem no Backend (`tick_timer`):** Ao concluir a contagem regressiva (`remaining_seconds <= 1 && !allow_overtime`), o backend agora limpa automaticamente a mensagem de retorno (`state.timer.stage_message = None`), parando a contagem em 0 e transmitindo o estado atualizado a todos os clientes conectados via WebSocket.
  - **Parada e Cancelamento de Apresentação (`stop_presentation`):** Ao acionar o cancelamento da apresentação (tecla Esc ou botão Parar), qualquer mensagem de retorno associada ao timer é limpa (`state.timer.stage_message = None`).
  - **Limpeza no Monitor de Palco (`StageView.svelte`):** Ao concluir a contagem (`remainingSecs <= 0`), o monitor de retorno oculta a mensagem de subtítulo sob os dígitos do cronômetro, exibindo apenas o badge "Tempo Concluído", e a caixa "Aviso para o Palco" volta para o estado inativo ("Nenhum aviso ativo").
  - **Sincronização no Console do Operador (`TimerControlPanel.svelte` e `StagePreviewBox.svelte`):** O painel do operador remove o indicador "Ativo" e a mensagem de retorno expirada assim que o cronômetro chega a 00:00.

## [0.5.0] - 2026-11-06

### Destaques da Versão
A versão **0.5.0** eleva o OpenPresenter a uma plataforma integrada de ponta a ponta para gestão de cultos, equipes de mídia e projeção profissional:
- 👥 **Gestão de Equipes (Teams) com Svelte Flow:** Controle visual inovador de escalas de voluntários com canvas interativo de fluxo ou modo grade, múltiplos departamentos, cargos (Líder, Vice-Líder, Membro), papéis (Titular/Auxiliar), status de presença em tempo real e integração direta com WhatsApp.
- 📖 **Documentação de API OpenAPI 3.0 100% Offline:** Interfaces interativas Scalar (`/docs`, `/scalar`) e Swagger UI (`/swagger`) embarcadas diretamente no binário Rust via `rust-embed` para autonomia total sem conexão à internet.
- ⚡ **Telemetria de Hardware & Monitoramento em Tempo Real:** Barra de status no rodapé do operador exibindo carga de CPU, consumo de memória RAM física do app e SO, GPU dedicada/integrada e contagem de telas conectadas com alertas cromáticos.
- 📱 **Home Hub do Remoto Mobile (`/remote`):** Portal móvel dedicado para voluntários com resumo *"Minha Escala"*, confirmação de presença em 1 toque, login local com PIN individual ou de operador da mesa, e controle granular de permissões de projeção (modo somente leitura para voluntários vs modo operador).
- 🎬 **Abas de Vídeos e Áudios no Painel Inferior:** Reprodução e disparo instantâneo ao vivo na saída pública com streaming nativo HTTP Range (status 206 Partial Content), pastas externas mapeadas sem duplicar arquivos e player integrado completo.
- ⏱️ **Cronômetro / Timer na Projeção Pública:** Projeção ProPresenter com card em glassmorphism sobre o papel de parede ativo, sincronização de alta precisão com o monitor de retorno (Stage) e preview, alerta de último minuto e overtime pulsante, ocultação automática ao término e configurações detalhadas de aparência.
- 🎵 **Playback Vinculado a Músicas & Player no Cabeçalho:** Vinculação direta de áudio a canções no catálogo, reprodução independente de trilhas sonoras e playback sem interromper a navegação ou projeção de letras, player superior com scrubber de tempo, repetição única (`Repeat1`), botão de fechar com alerta preventivo e controle remoto via WebSocket.
- 🪟 **Modais Maximizáveis em Tela Cheia:** Expansão em 1 toque ocupando 100% da viewport para todos os modais da aplicação e aproveitamento simétrico em duas colunas nas Configurações.

### Adicionado
- **Áudio / Playback Vinculado a Músicas (`SongEditorModal.svelte`, `0013_song_audio_url.sql`, `op-core`, `op-db`, `op-admin`):**
  - Adicionada coluna `audio_url` na tabela `songs` com migração incremental versionada `0013_song_audio_url.sql`.
  - No editor de músicas (`SongEditorModal.svelte`), adicionada seção para vincular faixas de áudio ou playback à canção, com menu seletor de arquivos da biblioteca de áudios (`/api/media/audios`), upload direto de arquivos e botão de preview de reprodução sonora com parada automática ao fechar.
  - Persistência e recuperação completa do áudio vinculado no SQLite, com suporte nos modelos `Song`, `SongSummary` e `MediaItem`.
- **Widget de Player de Áudio no Cabeçalho Superior do Operador (`AdminView.svelte`, `audioPlayer.ts`):**
  - Player de áudio compacto exibido no cabeçalho superior do painel do operador, imediatamente ao lado da busca global (`⌘K`).
  - Apresentação inteligente automática: ativa-se quando uma música com áudio vinculado é selecionada, quando um item de áudio é focado ou sempre que uma faixa de áudio estiver em reprodução ativa.
  - Controles integrados completos: botões de Play/Pause, Parar (Stop), título e artista da faixa com ícone sonoro, barra de progresso interativa (scrubber de seek), timecode de reprodução decorrido e total (`MM:SS / MM:SS`), controle de volume e botão de silenciar (mute).
  - Permite disparar e controlar a trilha de playback enquanto o operador navega e projeta as letras da música na tela pública.
- **Controle de Playback no Controle Remoto Mobile (`RemoteView.svelte`, `ws.ts`, `op-admin/ws.rs`):**
  - Na aba Setlist do `/remote`, exibição de badge "Playback" nos itens que possuem áudio vinculado.
  - Card integrado de playback ao expandir a música, com botões de Play/Pause/Stop, barra de progresso e timecode sincronizados.
  - Roteamento do comando WebSocket `ControlAudioPlayback` para que o operador remoto pelo celular dispare a reprodução do áudio diretamente na máquina principal da igreja conectada ao sistema de som.
  - Banner global de áudio no topo da aba Setlist do `/remote` durante qualquer reprodução sonora em andamento.
- **Opção de Fechar Widget de Áudio com Confirmação em Reprodução Ativa (`AdminView.svelte`, `audioPlayer.ts`):**
  - Adicionado botão de fechar (`X`) no widget de áudio superior do painel do operador.
  - Fechamento imediato e silencioso caso a faixa não esteja em reprodução (áudio pausado ou apenas pré-carregado), resetando o elemento de áudio via `resetTrack()`.
  - Diálogo modal de confirmação com aviso visual elegante caso haja áudio em reprodução ativa: alerta ao operador que fechar o player interromperá a reprodução sonora imediatamente, oferecendo opções de "Cancelar" (mantendo a música tocando) ou "Parar e Fechar".
  - Reabertura automática e transparente do player caso uma nova música com áudio seja selecionada ou caso uma nova reprodução seja iniciada.

### Corrigido
- **Compilação e Suporte a Threads no Windows MSVC (`op-admin/src/metrics.rs`, `op-admin/src/updater.rs`, `op-admin/src/state.rs`):**
  - Implementado `unsafe impl Send` e `unsafe impl Sync` para `MetricsCollector`, contornando a omissão dessas traits para os handles internos de query e counter PDH (`*mut c_void`) na crate `sysinfo` no Windows (`GpusInner`), restaurando o trait bound `Handler` em todos os 95 handlers Axum e a segurança entre threads no `tokio::spawn`.
  - Movida a variável `exe_dir` em `updater.rs` para o bloco `#[cfg(unix)]`, eliminando o warning `unused_variable` no compilador de release do Windows.
  - Adicionados testes de compilação estáticos para garantir que `MetricsCollector` e `AppState` permaneçam estritamente `Send + Sync`.
- **Execução Independente de Áudio, Pré-carregamento de Metadados e Repetir Único (`AdminView.svelte`, `audioPlayer.ts`):**
  - Ajustada a assinatura flexível de `playTrack` e `togglePlayTrack` para suportar tanto objeto `AudioTrack` quanto argumentos posicionais (`url, title, artist`), corrigindo a inicialização do áudio e leitura de metadados.
  - Implementada a função `prepareTrack` que pré-carrega os metadados e duração total do áudio automaticamente ao focar a música, permitindo exibir imediatamente os tempos reais na barra superior antes mesmo do primeiro clique de reprodução.
  - O áudio agora opera de forma 100% autônoma e desacoplada da projeção de slides: a faixa continua tocando normalmente enquanto o operador navega por outros itens, apresenta avisos ou projeta passagens bíblicas.
  - Novo botão de **Repetir Único (`Repeat1`)** no player superior para ativar ou desativar o loop contínuo da faixa com indicação visual de status ativo.
- **Layout Multilinha na Lista da Setlist (`MediaItemRow.svelte`):**
  - Reestruturado o card de itens da setlist em duas linhas harmônicas (`flex-col`): linha superior com drag handle, ícone, título espaçoso, artista e badge "Ao Vivo" + chevron; linha inferior dedicada com badges ("Playback", "Lower") e contagem de slides, eliminando encavalamento de textos na barra lateral.
- **Persistência e Seleção de Áudio Vinculado no Editor de Músicas (`SongEditorModal.svelte`, `routes.rs`, `AdminView.svelte`, `BottomPanel.svelte`, `MediaItemRow.svelte`):**
  - Resolvido problema em que o valor do áudio vinculado era resetado para vazio no `<select>` do `SongEditorModal` devido à renderização assíncrona da lista de áudios antes da resposta HTTP; agora o modal inclui opção imediata para o `audioUrl` ativo e pré-carrega os áudios no `onMount`.
  - Atualização atômica na rota `POST /api/songs` para refletir imediatamente as alterações de áudio e letra no item ativo da setlist caso a música já esteja em exibição.
  - Adicionado badge visual de "Playback" / "Áudio" nos cards do catálogo de músicas (`BottomPanel.svelte`) e nas linhas da setlist (`MediaItemRow.svelte`).
- **Correção da Visualização de Áudio e Timer no Monitor de Palco (`StageView.svelte`):**
  - Corrigido problema onde arquivos de áudio eram renderizados como tags `<img>` quebradas devido à verificação genérica de URLs de mídia. Agora o áudio é priorizado com visualização de tela inteira sem slide secundário vazio, exibindo ícone sonoro pulsante, nome da faixa, tempo decorrido (`MM:SS`) e tempo restante (`-MM:SS`).
  - Durante a apresentação de cronômetros/timers na tela pública, o monitor de retorno (`/stage`) agora preserva a tela de descanso/standby padrão, exibindo o relógio de parede em destaque, data e o cronômetro centralizado.
- **Customização de Aparência do Cronômetro / Timer na Tela Pública (`SettingsModal.svelte`, `PublicView.svelte`, `PublicPreviewBox.svelte`):**
  - Nova sub-seção *Timer & Áudio* nas configurações de Projeção Pública (`SettingsModal.svelte`) com controle completo da renderização visual:
    - Ativação ou desativação da caixa de fundo translúcida (*glassmorphism*).
    - Slider com controle de opacidade do fundo (10% a 100%).
    - Seletor de cor para o texto e dígitos do timer.
    - Sliders e inputs numéricos para tamanho de fonte dos dígitos gigantes (50px a 220px, padrão 130px), título do culto/momento (12px a 60px) e mensagem abaixo do cronômetro (10px a 48px).
    - Botão de restauração rápida para os valores padrão.
  - Aplicação reativa instantânea das preferências na tela pública (`PublicView.svelte`) e no monitor de preview do operador (`PublicPreviewBox.svelte`).
- **Comportamento Padrão e Arte de Áudio na Projeção Pública e Palco (`PublicView.svelte`, `StageView.svelte`, `BottomPanel.svelte`, `op-core`, `op-admin`):**
  - **Fundo Limpo na Projeção Pública por Padrão:** A execução ou apresentação de itens de áudio não sobrepõe gráficos à tela pública, mantendo o papel de parede ativo limpo e visível.
  - **Arte Visual com Waveforms Sonoras Animadas:** Opção ativável nas configurações que projeta um card estilizado com ícone gradiente, título da faixa, artista/pasta, visualizador de barras equalizadoras (*waveforms*) animadas e linha de tempo com tempos decorrido e restante.
  - **Monitor de Palco com Tempos de Áudio (`StageView.svelte`):** Barra de monitoramento no topo do monitor de palco e card central quando o áudio for o item ativo, exibindo status (Ao Vivo / Pausado), título, tempo decorrido (`MM:SS`) e tempo restante (`-MM:SS`).
  - **Sincronização em Tempo Real via WebSocket (`op-core`, `op-admin`, `ws.ts`):** Mensagens `UpdateAudioPlayback` e `ClearAudioPlayback` e endpoints REST `/api/presentation/audio-playback` com deserialização tolerante a números inteiros ou decimais do JavaScript (`deserialize_f64_to_i64`).
- **Mapeamento e Filtro por Pastas Externas nas Abas de Vídeos e Áudios (`BottomPanel.svelte`, `SettingsModal.svelte`):**
  - Botão "Pastas" (`FolderPlus`) nas abas de Vídeos e Áudios permitindo acessar e gerenciar pastas locais mapeadas sem duplicar arquivos na pasta do aplicativo.
  - Seletor por chips de pastas nas abas de Vídeos e Áudios para filtrar rapidamente entre "Todas", "Pasta do App" e diretórios externos vinculados.
  - Ação rápida de apresentação de áudio ao vivo com duplo clique no card ou clique no botão "Apresentar".
  - Atualização dos textos de orientação na aba *Arquivos e Pastas* para explicitar suporte unificado a imagens, vídeos e áudios.

### Corrigido
- **Ocultação de Timer ao Terminar no Public, Parada do Timer ao Cancelar e Reset ao Reiniciar (`PublicView.svelte`, `PublicPreviewBox.svelte`, `StageView.svelte`, `AdminView.svelte`, `op-admin/state.rs`):**
  - **Papel de Parede Limpo ao Término da Contagem:** Ao atingir zero (`remaining_seconds <= 0`), a caixa do cronômetro é ocultada imediatamente da tela pública (`PublicView.svelte`) e do preview (`PublicPreviewBox.svelte`), deixando apenas o papel de parede ativo 100% visível sem caixas ou textos residuais.
  - **Cancelamento e Parada da Apresentação:** Ao cancelar ou parar a apresentação (via tecla Esc, botão Parar ou deseleção), o timer é pausado e restaurado ao seu tempo configurado (`state.timer.running = false; state.timer.remaining_seconds = state.timer.duration_seconds;`), e as saídas retornam ao papel de parede do setlist.
  - **Reinício e Reset Sincronizado:** Ao reiniciar ou apresentar o timer novamente (via duplo clique, botão "Ao Vivo" ou atalho Enter), a contagem reinicia do início da duração configurada sem overtime indesejado (`allow_overtime = false`), sincronizada atomicamente entre Telão Público, Monitor de Palco e Previews.
  - **Exibição Formatada no Palco (`StageView.svelte`):** O monitor de retorno agora renderiza o timer ativo no bloco central com dígitos grandes, título, mensagem e badge "Tempo Concluído" ao finalizar.
- **Sincronização do Timer da Setlist com a Projeção e Palco (`op-admin/state.rs`, `AdminView.svelte`):**
  - Corrigido problema onde disparar um item de Timer presente na setlist continuava exibindo o valor anterior do painel de controle lateral. Agora, ao selecionar ou apresentar um item de Timer via duplo clique, botão "Ao Vivo", atalho de teclado ou seleção de slide, o backend e o frontend redefinem e iniciam atomicamente o cronômetro com a duração, título e mensagem exatos do item configurado, preservando o papel de parede do setlist.
- **Abas de Vídeos e Áudios no Painel Inferior & Itens de Mídia com Reprodução (`BottomPanel.svelte`, `op-admin`, `op-core`):**
  - **Aba Vídeos:** Nova aba dedicada para navegação, busca instantânea, pré-visualização e upload de arquivos de vídeo (MP4, WebM, MOV, MKV). Permite disparar vídeos diretamente na Projeção Pública em 1 clique ("Apresentar") ou inseri-los na setlist ativa do culto.
  - **Aba Áudios com Player Embutido:** Nova aba dedicada para arquivos de áudio (MP3, WAV, M4A, AAC, OGG, FLAC) com player integrado completo no topo do painel: botões de Play/Pause/Stop, barra de progresso (seek slider) com tempos decorrido e total formatados (`MM:SS`), controle de volume, botão de mudo e repetição contínua (loop). Permite reproduzir trilhas sonoras durante os momentos do culto e adicioná-las à setlist.
  - **Streaming Nativo HTTP Range (Status 206 Partial Content):** Implementado `tower_http::services::ServeFile` com `tower::ServiceExt::oneshot(req)` nas rotas `/api/media/videos`, `/api/media/audios` e `/api/media/external`, garantindo streaming eficiente de áudio e vídeo com seek instantâneo sem carregar arquivos pesados na memória RAM.
  - **Endpoints REST e OpenAPI:** `GET/POST /api/media/videos`, `GET/POST /api/media/videos/upload`, `GET/POST /api/media/audios`, `GET/POST /api/media/audios/upload`.
- **Item de Cronômetro / Timer com Projeção na Tela Pública Sincronizada com o Palco (`TimerEditorModal.svelte`, `PublicView.svelte`, `PublicPreviewBox.svelte`):**
  - **Item de Cronômetro na Biblioteca Outros e Setlists:** Modal de criação e edição `TimerEditorModal` com presets rápidos (1m, 2m, 3m, 5m, 10m, 15m, 30m), customização de minutos/segundos, título do culto/momento e mensagem/subtítulo.
  - **Projeção Sincronizada em Tempo Real:** Ao apresentar um item do tipo Timer, os comandos WebSocket `set_timer` e `start_timer` são disparados atomicamente.
  - **Visual ProPresenter na Tela Pública (`PublicView.svelte`):** Exibição em tela cheia com card translúcido de alta elegância (glassmorphism), contagem regressiva em dígitos gigantes monoespaçados, título e mensagem complementar sobre o papel de parede ativo.
  - **Estados Visuais de Alerta:** Transição automática de cores para âmbar no último minuto (< 60s) e modo Overtime pulsante em vermelho carmesim caso o tempo expire. Sincronização 100% fiel com o monitor de retorno (`StageView.svelte`) e com o preview do operador (`PublicPreviewBox.svelte`).

### Corrigido
- **Correção na Serialização de Membros e Suporte a PIN na Equipe (`TeamsModal.svelte`, `teams.ts`):**
  - Removido o envio redundante de chaves concomitantes (`department_ids` e `departments`) no payload JSON de cadastro e edição de voluntários, eliminando o erro de deserialização HTTP 422 (`duplicate field 'department_ids'`) do Serde ao salvar PIN e permissões no SQLite.
  - Aprimorado o tratamento de erros em `teams.ts` (`saveMember`, `saveDepartment`, etc.) para extrair e exibir a mensagem de erro exata retornada pelo servidor no modal do usuário.
- **Persistência Confiável de Sessão e Login no Remoto Mobile (`RemoteView.svelte`, `remoteAuth.ts`):**
  - Validação e sincronização imediata do `localStorage` no ciclo de vida `onMount` do `/remote`, garantindo que o voluntário autenticado (inclusive com PIN ou como operador) permaneça logado entre atualizações de página, minimização ou reinício do navegador sem necessidade de reinserir o PIN repetidamente.
- **Redesign Espaçoso dos Cards de Voluntários na Lista de Membros (`TeamsModal.svelte`):**
  - Reestruturação completa do layout dos cards em grade fluida (`grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4`), eliminando o aperto visual anterior.
  - Hierarquia visual refinada: linha superior com avatar cromático, nome em destaque e telefone com ícone de discagem/WhatsApp e botões de ação à direita; linha intermediária de badges dedicados para cargo (Líder, Vice-Líder, Membro), controle remoto e PIN ativo; e linha inferior com chips de departamentos vinculados e notas do membro.
- **Redesign em Duas Colunas do Modal de Cadastro/Edição de Voluntários (`TeamsModal.svelte`):**
  - Modal expandido de `max-w-md` (448px) para `max-w-2xl md:max-w-3xl` com altura contida (`max-h-[90vh]`), organizando o formulário em 2 colunas equilibradas.
  - Coluna 1: Nome Completo, WhatsApp/Telefone, Seleção de Cargo com botões táteis e Observações.
  - Coluna 2: Departamentos em que atua com lista rolável, Card de Permissões de Controle Remoto (/remote) com switch estilo iOS, status explicativo e PIN de Acesso Pessoal.

### Adicionado
- **Página Inicial do Remoto Mobile (`/remote`), Login Local de Membros e Controle de Acesso a Operações:**
  - **Home Hub do Voluntário (`RemoteView.svelte`):** Nova página inicial no portal remoto mobile desenvolvida com alta fidelidade tátil ("impeccable shape"), apresentando o perfil do voluntário autenticado, avatar cromático com iniciais, badge oficial de cargo (Líder da Equipe, Vice-Líder, Voluntário) e tag de permissão de operador ou modo consulta.
  - **Minha Escala com Confirmação em 1 Toque:** Seção pessoal que exibe o culto ativo, departamento com chip cromático, papel atribuído (Titular ou Auxiliar), status atual de presença e botões rápidos de 1 toque (*"✓ Vou Comparecer"* e *"✕ Não Posso Ir"*), atualizando a escala em tempo real via WebSocket e listando os parceiros escalados no mesmo departamento.
  - **Central de Acesso Rápido e Barra Inferior de 5 Abas:** Cards interativos para Controle da Apresentação (com status ao vivo da mídia ativa), Escala Completa da Equipe, Músicas e Bíblia Sagrada, integrados à nova barra de navegação com a aba *Início*.
  - **Teaser do Chat da Equipe:** Card comemorativo com badge em gradiente *"Em breve"* e modal explicativo sobre o canal interno de comunicação em tempo real 100% offline entre as equipes de Mídia, Som, Louvor e Liderança.
  - **Identificação e Login Local de Voluntários (`RemoteLogin.svelte`, `remoteAuth.ts`):** Tela de login local com listagem visual de membros, busca instantânea por nome, suporte a PIN individual opcional por membro (armazenado com hash/texto no SQLite) e botão de acesso direto para operador da mesa via PIN master.
  - **Controle de Permissões e Desbloqueio por PIN de Operador:** Proteção contra disparos acidentais de slides ou blackout por voluntários de outros departamentos (ex: Fotografia e Stories). Os controles de tela (Preto, Limpar, Parar) e o card de controle ao vivo (mídia ativa e slides) são exibidos exclusivamente nas abas de apresentação (Setlist, Músicas e Bíblia) para operadores autorizados, sendo omitidos na aba Equipe e na tela Início. A barra de navegação adapta-se automaticamente (3 abas limpas para voluntários sem controle e 5 abas para operadores).
  - **Configurações Granulares de Permissão na Equipe (`TeamsModal.svelte`):** Switch dedicado e explicativo para habilitar ou revogar o acesso ao controle remoto por voluntário, badges visuais nos cartões da equipe (*Controle Remoto* vs *Sem Controle*) e padrão desativado para novos voluntários. Sincronização reativa instantânea entre as alterações do admin e a sessão ativa no `/remote`.
  - **Migração SQLite `0012_team_member_remote_access.sql` e Backends:** Novas colunas `can_control_remote` (INTEGER DEFAULT 1) e `pin` (TEXT) em `team_members`, persistência atualizada em `op-db`, modelos e testes em `op-core`, e schemas documentados no OpenAPI/Scalar de `op-admin`.
- **Modais Maximizáveis & Otimização de Espaço nas Configurações:**
  - **Suporte a Maximizar e Restaurar em Todos os Modais Principais:**
    - Botão de maximizar/restaurar (`Maximize2` / `Minimize2` da biblioteca `lucide-svelte`) incorporado no cabeçalho dos modais: `SettingsModal` (Configurações), `SongEditorModal` (Música e Texto), `ScheduleEditorModal` (Culto e Agenda), `QuickItemModal` (Texto Rápido e Avisos), `TeamsModal` (Equipes e Escala), `SetlistModal` (Edição de Setlists), `BackgroundSelectorModal` (Biblioteca de Fundos e Gradientes) e `ImageSelectorModal` (Biblioteca de Imagens).
    - Quando maximizado, o modal preenche 100% da janela (`w-full h-full`, `rounded-none`, `border-0`) e elimina o espaçamento do backdrop (`p-0`), proporcionando ampla área de trabalho especialmente útil para edição de letras de músicas, visualização do Svelte Flow de escalas e leitura de logs e configurações.
  - **Aproveitamento de Espaço no `SettingsModal.svelte`:**
    - Reformulação da aba *Sobre & Updates* para grid responsivo de 2 colunas (`grid-cols-1 lg:grid-cols-2`), aproveitando toda a largura da tela para o Auto-Updater e a Documentação OpenAPI/Scalar Offline.
    - Distribuição dos atalhos de teclado da aba *Atalhos* em 2 colunas simétricas (`grid-cols-1 md:grid-cols-2`).
    - Remoção de limitadores estreitos (`max-w-xl`, `max-w-2xl`) nas abas de Aparência, Igreja, Bíblias, Notificações DND, Pastas e Rede, permitindo uso fluido da largura total disponível.
- **Telemetria de Hardware & Footer de Monitoramento do Sistema (CPU, Memória RAM e GPU):**
  - **Coleta de Métricas em Tempo Real (`op-core`, `op-admin`):**
    - Modelo de domínio `SystemMetrics` em `op-core::system` serializável para JSON.
    - Módulo `metrics.rs` em `op-admin` com `MetricsCollector` integrado à biblioteca nativa `sysinfo` (features `system` e `gpu`).
    - Coleta de memória física RSS consumida pelo processo OpenPresenter e memória RAM global do sistema operacional (MB, GB e percentual de ocupação).
    - Carga de processamento percentual da CPU do processo da aplicação e de todos os núcleos da máquina.
    - Detecção do modelo/fabricante da placa gráfica (GPU) e taxa de utilização percentual / VRAM dedicada.
    - Endpoint REST `GET /api/system/metrics` com documentação na especificação OpenAPI 3.0.3 e visualização no Scalar (`/docs`) e Swagger UI (`/swagger`).
  - **Footer de Telemetria no Painel do Operador (`SystemMetricsFooter.svelte`, `AdminView.svelte`):**
    - Barra de status fixada no rodapé da interface principal com indicadores rápidos e discretos para CPU, RAM e GPU, com alertas cromáticos dinâmicos (verde, âmbar e vermelho).
    - Monitoramento em tempo real do número de telas de projeção e controles remotos conectados via WebSocket.
    - Popover interativo detalhado com diagnóstico completo do hardware, uptime contínuo do servidor e barras de progresso visual.
    - Botão de colapso/expansão com persistência de preferência do usuário em `localStorage` (`openpresenter:system-footer-collapsed`).
- **Funcionalidade Teams (Equipe de Mídia & Escala de Culto com Svelte Flow):**
  - **Modelagem de Domínio e Banco de Dados (`op-core`, `op-db`):**
    - Novos modelos `TeamDepartment`, `TeamMember`, `ServiceRoster`, `ServiceRosterItem` e tipos correspondentes para inserção e atualização.
    - Nova migração SQLite `0010_teams.sql` criando tabelas `team_departments`, `team_members`, `team_member_departments`, `service_rosters`, `service_roster_items` e índices associados, além do seed com 5 departamentos padrão (Projeção, Fotografia, Stories & Redes, Transmissão e Áudio & Som).
    - Nova migração SQLite `0011_team_member_role.sql` adicionando a coluna `role` na tabela `team_members` para suporte a cargos na equipe (Líder, Vice-Líder, Membro).
    - Métodos CRUD completos no `Database` com suporte a ativação atômica de escala ativa para o culto e atualização rápida de status de confirmação.
  - **Rotas REST e WebSockets em tempo real (`op-admin`):**
    - Endpoints `/api/teams/departments`, `/api/teams/members`, `/api/teams/rosters`, `/api/teams/rosters/active`, `/api/teams/rosters/{id}/active` e `/api/teams/rosters/{id}/items`.
    - Suporte a cargo (`role`) nos schemas OpenAPI de `TeamMember` e `UpsertTeamMember`.
    - Mensagens WebSocket `WsMessage::TeamUpdated` notificando clientes conectados para atualização instantânea da interface.
  - **Documentação OpenAPI 3.0 Interativa e 100% Offline (`api_docs.rs`):**
    - Endpoint `/api/openapi.json` servindo a especificação OpenAPI 3.0.3 completa de todas as rotas da aplicação.
    - Interfaces gráficas Scalar (`/docs`, `/scalar`) e Swagger UI (`/swagger`) com todos os bundles estáticos de JavaScript e CSS embutidos diretamente no binário Rust via `rust-embed`, garantindo funcionamento 100% local sem dependência de internet ou CDN.
    - Card de acesso rápido nas configurações (`SettingsModal.svelte`) facilitando futuras integrações com plataformas externas de gestão de igrejas e escalas (estilo Voluts e Planning Center).
  - **Interface Visual de Escala com Svelte Flow (`@xyflow/svelte`, `TeamsModal.svelte`):**
    - Modal completo `TeamsModal.svelte` com 3 abas principais: *Escala do Culto*, *Membros* e *Departamentos*.
    - Seleção de Cargo (Líder, Vice-Líder, Membro) no cadastro e edição de voluntários, com badges cromáticos destacados nos cards da equipe.
    - Correção do erro de renderização reativa `TypeError: undefined is not an object` com mapeamento seguro de `department_ids` e atualização automática da listagem de voluntários após o cadastro.
    - Canvas interativo `RosterFlowCanvas.svelte` com nós customizados de Culto (`ServiceNode`), Departamentos (`DepartmentNode`) e Voluntários (`MemberNode`) conectados por arestas bezier informativas.
    - Modo alternativo em grade clássica responsiva (*Grade / Cards*) por departamento.
    - Suporte a múltiplos membros por departamento, distinção visual entre Titular e Auxiliar/Apoio, alternância de status de confirmação (Confirmado, Pendente, Não Comparece) com um clique e botão direto para WhatsApp com mensagem pré-formatada.
    - Exportação e cópia de escala para o WhatsApp com formatação elegante em Markdown/Emojis (`formatRosterWhatsApp`).
  - **Visualização de Escala no Controle Remoto Mobile (`RemoteView.svelte`):**
    - Nova 4ª aba "Equipe" na barra de navegação inferior do `/remote`, exibindo o culto ativo, departamentos, voluntários escalados e status de confirmação com suporte a alternância em tempo real pelo próprio voluntário em dispositivos móveis.

## [0.4.4] - 2026-11-05

### Destaques da Versão
A versão **0.4.4** eleva o padrão de ergonomia, segurança e customização do OpenPresenter para operadores ao vivo em cultos e transmissões:
- 🎵 **Menus de Contexto no Catálogo e Letras:** Operações completas de clique direito nos cartões de músicas e na gaveta lateral de slides, incluindo exclusão segura com endpoint backend dedicado.
- 🛡️ **Proteção Antiperda em Modais:** Fim do fechamento acidental de letras, avisos e programações por clique fora (backdrop bloqueado), com detecção inteligente de alterações não salvas (*dirty state*).
- 🔔 **Central de Notificações & Modo Não Perturbe:** Controle total sobre notificações no painel (modo silencioso para cultos ao vivo e posicionamento customizável na tela).
- 💬 **Mensagem no Retorno Autônoma:** Painel de avisos para o palco independente do cronômetro na barra lateral, com colapso, chips de mensagens rápidas e badge de status em tempo real.
- 🎛️ **Barra Lateral do Operador Otimizada:** Controle de Saídas padronizado e colapsável, além de monitores de preview (Public e Stage) com colapso individual e persistência em `localStorage`.
- ➕ **Menu Unificado "+ Adicionar ▾" na Aba Outros:** Interface compacta e organizada para criar Agendas, Textos, Avisos e Seções, ou importar da setlist ativa.
- 📖 **Command Palette Refinado:** Seletor de versões da Bíblia compacto (siglas com tooltip explicativo) e sem quebra de linhas na barra de abas.
- 📺 **Avisos de Palco em Espera Ultra Visíveis:** Leitura confortável de 5 a 15 metros no modo descanso, com tipografia configurável de 14px a 150px (padrão ampliado para 36px) e container expandido.

### Adicionado
- **Menus de Contexto no Catálogo de Músicas e Sheet de Preview (`BottomPanel.svelte`, `AdminView.svelte`, `routes.rs`):**
  - **Menu de Contexto nos Cards de Música:** Clique com botão direito no catálogo exibe menu contextual com opções de apresentar ao vivo, adicionar à setlist, visualizar letra/slides, editar no modal, copiar letra completa para o clipboard e excluir do catálogo.
  - **Menu de Contexto no Sheet de Preview e Slides:** Clique com botão direito em qualquer slide do sheet lateral permite apresentá-lo ao vivo diretamente a partir dele, adicionar a música à setlist, copiar o texto do slide específico ou editar a música.
  - **Menu de Contexto no Cabeçalho e Área Livre do Catálogo:** Ações agregadas para a música em exibição (com fechar visualização) e atalhos rápidos de criação, importação e recarga no espaço livre do catálogo.
  - **Rota DELETE `/api/songs/{id}` no Backend:** Suporte completo à exclusão física de músicas no banco de dados SQLite e no índice de busca textual FTS5, com auditoria em `action_logs` e diálogo de confirmação de segurança antes da exclusão.
- **Proteção contra Fechamento Acidental de Modais de Edição (`SongEditorModal.svelte`, `ScheduleEditorModal.svelte`, `QuickItemModal.svelte`, `SetlistModal.svelte`):**
  - **Bloqueio de Backdrop:** Clique fora do modal (área externa translúcida) não fecha a janela, prevenindo a perda involuntária de letras, slides de texto, programações de cultos ou avisos durante a operação.
  - **Fechamento Seguro:** Encerramento restrito ao botão "Fechar" (X), botão "Cancelar" ou pressionamento da tecla `Esc`.
  - **Detecção de Alterações Não Salvas (*Dirty State*):** Se houver dados modificados, o sistema intercepta a ação e exibe alerta de confirmação antes de descartar as alterações e fechar o modal.
- **Configurações de Notificações do Sistema e Modo Não Perturbe (`SettingsModal.svelte`, `settings.ts`, `toast.ts`, `App.svelte`):**
  - **Nova Seção de Notificações:** Aba *Aparência & Interface* ganha grupo dedicado "Notificações do Sistema (Toasts)".
  - **Modo Não Perturbe (Silenciar Toasts):** Switch interativo com persistência em `localStorage` para suprimir alertas flutuantes no painel do operador durante momentos solenes do culto ou transmissão.
  - **Posição Configurável dos Toasts:** Grade visual para definir o canto da tela onde as notificações surgem (*Superior Esquerdo*, *Superior Direito - Padrão*, *Inferior Esquerdo* e *Inferior Direito*).
  - **Notificação de Teste:** Botão para disparar um toast imediato demonstrando o posicionamento escolhido.
- **Separação do Controle de Mensagem no Retorno em Seção Própria (`TimerControlPanel.svelte`):**
  - **Seção Autônoma na Barra Lateral:** Desacoplamento do envio de avisos de palco do rodapé do cronômetro, transformando a "Mensagem no Retorno" em uma seção independente na lateral direita do painel do operador.
  - **Cabeçalho Padronizado e Colapsável:** Ícone `MessageSquare` em tom esmeralda, título claro, `ChevronDown` animado e estado de colapso salvo em `localStorage` (`stage_message_collapsed`).
  - **Badge de Status e Ação Rápida:** Indicador visual "Ativo" e botão "Limpar" no próprio cabeçalho quando houver mensagem ativa no palco, permitindo monitorar o status e remover avisos mesmo com a seção recolhida.
  - **Chips Rápidos de Mensagens Frequentes:** Atalhos de um clique para mensagens habituais de palco (*5 min restantes*, *Atenção ao tempo*, *Próximo louvor*, *Encerrar*).
- **Configuração de Tamanho do Aviso de Palco em Modo de Espera (`StageView.svelte`, `SettingsModal.svelte`, `StagePreviewBox.svelte`, `types.ts`, `displaySettings.ts`):**
  - **Controle Tipográfico Dedicado:** Nova configuração `standby_alert_font_size` em *Monitor de Palco (Stage) > Layout & Tempo*, com controle deslizante e input numérico (14px a 150px, padrão de 36px).
  - **Aviso em Destaque na Espera:** O banner de aviso do monitor de retorno (`/stage`) quando nenhum slide está sendo apresentado abandona a restrição fixa de 20px, aplicando a tipografia em tempo real via WebSocket.
  - **Visibilidade de Longo Alcance:** Ícone proporcional e container expandido (`max-w-4xl lg:max-w-5xl`) para leitura nítida e sem esforço visual a distâncias de 5 a 15 metros.
  - **Preview Contextual Fiel:** A caixa de pré-visualização do retorno no operador (`StagePreviewBox.svelte`) exibe a mensagem de espera em escala proporcional quando o monitor estiver em descanso.

### Melhorado
- **Controle de Saídas na Barra Lateral do Operador (`AdminView.svelte`):**
  - Padronização visual do cabeçalho com as seções adjacentes (`Radio` verde, tipografia font-bold e `ChevronDown` animado).
  - Capacidade de colapsar e expandir o grid de botões de saída (Ao Vivo, Parar, Black, Limpar, Fundo) com persistência em `localStorage`.
- **Previsões de Saída Public e Stage Independentes (`AdminView.svelte`):**
  - Títulos interativos com `ChevronDown` permitindo recolher e expandir individualmente as caixas de visualização 16:9 do projetor público e do monitor de palco, com preferências lembradas no `localStorage`.
- **Organização de Itens na Aba Outros (`BottomPanel.svelte`):**
  - Substituição de múltiplos botões dispersos por um menu suspenso unificado e compacto `+ Adicionar ▾` (Programação/Agenda, Texto Livre, Aviso/Comunicado, Divisor de Seção e Importar Itens da Setlist Ativa).
- **Ergonomia e Layout do Command Palette (`CommandPalette.svelte`):**
  - Abreviação automática para siglas nos seletores de versões bíblicas (ex: `ARA`, `AS`, `NTLH`) com tooltip exibindo o nome completo, liberando espaço nas abas.
  - Prevenção de quebra de linha com `whitespace-nowrap shrink-0` na aba Bíblia, mantendo altura simétrica e estável na barra de navegação superior.

## [0.4.3] - 2026-11-01

### Adicionado
- **Visualização de Setlist em Fluxo Contínuo estilo ProPresenter (`AdminView.svelte`, `SettingsModal.svelte`, `settings.ts`):**
  - Alternador direto no cabeçalho do operador e nas Configurações entre os modos "Item Focado (Tradicional)" e "Fluxo Contínuo (Estilo ProPresenter)" com persistência no `localStorage`.
  - Agrupamento reativo da programação em seções (`setlistGroups`) delimitadas pelos divisores de seção.
  - Cabeçalhos de seção estilizados com destaque visual (ícone de marcador, contagem de itens/slides e badges de status).
  - Controle de colapso/expansão individual e global ("Expandir Tudo" e "Recolher Tudo").
  - Marcação de seções e itens como concluídos/já apresentados (`completedSectionIds`, `completedItemIds`), recolhendo e atenuando os blocos com indicador visual de check.
  - Recurso **Apresentar Seção**: agrupa todos os slides de todos os itens daquela seção (ex: todos os louvores ou imagens de oferta) em uma super-apresentação sequencial para projeção contínua e ininterrupta.
  - Navegação inteligente de slides no modo contínuo: avançar além do último slide de uma música ou retroceder antes do primeiro slide salta naturalmente para os slides do item adjacente.
- **Customização de Cores e Fundo da Agenda na Tela Pública e Palco (`SettingsModal.svelte`, `PublicView.svelte`, `StageView.svelte`, `PublicPreviewBox.svelte`, `StagePreviewBox.svelte`, `types.ts`, `displaySettings.ts`):**
  - Opções configuráveis de cor do dia da semana (`schedule_day_color` / `stage_schedule_day_color`) e do horário (`schedule_time_color` / `stage_schedule_time_color`).
  - Opção para ativar ou desativar o fundo dos badges/pílulas (`schedule_badge_bg` / `stage_schedule_badge_bg`) de dia e horário.
  - Controles com color pickers e switches integrados na aba Tela Pública > Agenda e Monitor de Palco > Agenda do modal de configurações.
- **Fontes Customizadas e Equalização na Agenda (`SettingsModal.svelte`, `PublicView.svelte`, `StageView.svelte`):**
  - Campos numéricos `<input type="number">` acoplados aos sliders de tipografia da Agenda (Dia da Semana, Horário, Detalhes e limites de auto-scale de Título) nas configurações da Tela Pública e do Monitor de Palco.
  - Limite e range de sliders equalizados entre Dia da Semana e Horário (`min="12" max={Math.max(80, value)}`), evitando desproporção quando dispostos na mesma linha.
- **Relógio do Monitor de Palco sem Segundos e sem Data (`StageView.svelte`, `StagePreviewBox.svelte`, `SettingsModal.svelte`, `types.ts`, `displaySettings.ts`):**
  - Novas opções configuráveis `clock_show_seconds` e `clock_show_date` em `StageDisplaySettings`.
  - Suporte a formato limpo de horário `HH:MM` (sem segundos) tanto no rodapé do monitor de retorno quanto na tela de descanso.
  - Opção de ocultar a data abaixo do horário no rodapé e na tela de descanso.
- **Transição Suave (Fade) para Imagens e Volta ao Papel de Parede (`PublicView.svelte`, `PublicPreviewBox.svelte`, `SettingsModal.svelte`, `types.ts`, `displaySettings.ts`):**
  - Opções `image_fade_enabled` e `image_fade_duration_ms` nas configurações da Projeção Pública.
  - Transição suave nativa com `transition:fade` ao iniciar apresentação de imagens, alternar entre fotos e retornar para o papel de parede ao encerrar a mídia.
- **Fade Suave na Saída Lower Third (`LowerThirdView.svelte`):**
  - Transições `transition:fade` aplicadas à entrada e saída do Lower Third ao vivo, garantindo desvanecimento elegante no início, encerramento, blackout ou limpeza da tela no OBS.
  - Transição suave com `{#key currentSlide.content}` na troca entre slides.
- **Melhorias e Ajustes no Controle Remoto Mobile (`RemoteView.svelte`):**
  - Remoção do texto do logo "OpenPresenter" no cabeçalho mobile, mantendo apenas o ícone oficial da marca e o badge de status (Remoto / Offline).
  - Safe-area no iOS aprimorada com `max(calc(env(safe-area-inset-top, 0px) + 8px), 14px)`, evitando sobreposição com o entalhe (notch) e a Dynamic Island.
  - Renderização de divisores de seção (`kind === 'header'`) como linhas separadoras visuais estilizadas, alinhadas ao comportamento do painel do operador e sem contador de "0 slides".
  - Reindexação numérica automática para numerar apenas as mídias apresentáveis da setlist.
- **Agrupamento Temático das Abas de Configuração (`SettingsModal.svelte`):**
  - Barra lateral de configurações organizada em categorias conceituais: *Telas & Saídas*, *Conteúdo & Mídias* e *Geral & Sistema*.
  - Ampliação da largura do container de formulários para `max-w-4xl`.
- **Limpeza Global de Emojis na Interface:**
  - Remoção de emojis em botões, abas, badges e indicadores (`LowerThirdView.svelte`, `SettingsModal.svelte`, `BottomPanel.svelte`, `MediaItemRow.svelte`, `AdminView.svelte`, `StageView.svelte`, `RemoteView.svelte`), substituindo-os por ícones SVG do Lucide ou texto profissional limpo.

## [0.4.2] - 2026-11-01

### Adicionado
- **Aprimoramentos no Lower Third (`LowerThirdView.svelte`, `SettingsModal.svelte`, `types.ts`, `displaySettings.ts`):**
  - Opção dedicada para tamanho da fonte em versículos bíblicos (`scripture_font_size`), permitindo controle independente do tamanho para letras de músicas.
  - Correção do alinhamento do texto e posicionamento do box no tema Caixa Flutuante (`floating`), respeitando a configuração de alinhamento configurada (`left`, `center`, `right`).
  - Suavização do tema Gradiente Central (`gradient`) com máscara radial suave (`mask-image`), eliminando cortes retos nas bordas.
  - Suporte a imagem customizada de fundo (PNG/JPG) no box do Lower Third (`box_bg_type: 'image'`), com upload direto via modal, cantos arredondados configuráveis (`box_border_radius`) e efeito de fade suave nas bordas (`box_edge_fade` e `box_edge_fade_amount`).
  - Pré-visualização 16:9 em tempo real no `SettingsModal` refletindo fielmente as fontes bíblicas, o alinhamento da caixa flutuante e o fundo com imagem e bordas suaves.
- **Stage View com Imagem em Tela Cheia Acima do Rodapé (`StageView.svelte`, `StagePreviewBox.svelte`):**
  - Ao apresentar uma imagem, o bloco "A Seguir" é ocultado e o slide atual é expandido para preencher todo o espaço útil acima do rodapé de relógio, cronômetro e avisos.
  - Remoção da limitação rígida `max-h-[50vh]`, garantindo ajuste proporcional suave com `object-contain`.
- **Melhorias no Modal de Configurações (`SettingsModal.svelte`):**
  - Correção de importação do ícone `MessageSquare`, solucionando falha de acesso à sub-aba "Layout & Tempo" nas configurações do Monitor de Palco.
  - Ampliação da largura do modal para `w-[95vw] max-w-6xl 2xl:max-w-7xl h-[90vh] max-h-[860px]` para melhor ergonomia visual e aproveitamento do espaço de exibição.
- **Melhorias no Painel de Mídias e Seleção de Cards (`BottomPanel.svelte`):**
  - A aba "Outros" agora inicia com catálogo completo em grade, abrindo o sheet lateral de visualização de slides somente quando um item é clicado (com botão de fechar X), padronizando a experiência com a aba de Músicas.
  - Adição de padding interno (`p-1.5`) nos containers com rolagem nas abas de Músicas e Outros, corrigindo o corte das bordas e anéis de foco/seleção dos cartões nas listas.
- **Menu de Contexto e Exclusão de Papéis de Parede Locais no Painel de Fundos (`BottomPanel.svelte`, `routes.rs`):**
  - Novo endpoint backend `DELETE /api/media/wallpapers/{filename}` em `op-admin` com sanitização contra path traversal, validação de nome e proteção estrita contra remoção dos arquivos padrão do sistema (`dark-ambient.svg`, `worship-glow.svg`, `cross-subtle.svg`).
  - Restauração automática para o papel de parede padrão do sistema e broadcast WebSocket em tempo real caso o papel de parede excluído esteja ativo na apresentação ao vivo ou nas letras.
  - Botão de exclusão rápida direta (ícone lixeira `Trash2`) no rodapé dos cartões de papéis de parede locais, com confirmação e recarregamento imediato da lista.
  - Menus de contexto nativos personalizados ao clicar com o botão direito nos elementos do painel de fundos:
    - **Cartões de Papéis Locais:** Usar como Fundo das Letras (Ao Vivo), Copiar URL do Arquivo e Excluir Papel de Parede Local (ou Papel Padrão Protegido).
    - **Cartões de Presets CSS e Gradientes:** Usar como Fundo das Letras (Ao Vivo) e Copiar Código CSS.
    - **Área Vazia da Grade de Fundos:** Importar Fundo (Imagem / Vídeo)..., Recarregar Fundos Locais e Remover Fundo Ativo das Letras.
  - Supressão completa do menu de contexto padrão do navegador web em toda a grade de fundos.
  - Teste de integração automatizado `test_delete_wallpaper_endpoint` cobrindo tentativas de exclusão de arquivos padrão (403), arquivos inexistentes (404), tentativas de traversal (400) e fluxo de sucesso (204) com rollback do wallpaper ativo.


## [0.4.1] - 2026-11-01

### Adicionado
- **Menu de Contexto na Grade de Slides de Apresentação (`AdminView.svelte`):**
  - Supressão do menu padrão do navegador na grade central de slides do operador (`slide-card-${idx}`) e na área vazia da grade.
  - Ações contextuais completas nos slides: Apresentar Agora (Ao Vivo), Focar Slide (Sem Projetar), Blackout / Apagar Projeção (F1 / .), Limpar Letra / Ocultar Texto (F2 / ,), Copiar Letra deste Slide, Editar Item (Música/Agenda/Texto) e atalhos de navegação (Slide 1, Próximo e Anterior).
  - Ações contextuais na área vazia da grade: Apresentar do Início (Slide 1), Parar Apresentação (Esc), Blackout, Limpar Texto e Editar Apresentação.
- **Melhorias no Editor de Músicas e Apresentações de Texto (`SongEditorModal.svelte`):**
  - Inserção inteligente de tags de seção (`## Tag`) na exata posição do cursor no editor de texto, calculando prefixos e quebras de linha contextuais para manter a formatação limpa.
  - Botão compacto `+ Seção ▾` acionado via menu flutuante (`ContextMenu`), eliminando aprisionamento dentro do container e barras de rolagem na barra de ferramentas.
  - Remoção do rótulo de texto "Typeset:" na barra de formatação, tornando a toolbar mais limpa e focada nos ícones.
  - Opção `+ Nova Seção...` adicionada tanto ao menu de atalhos quanto ao menu de contexto de clique direito dos slides de prévia 16:9, permitindo nomear e criar seções personalizadas instantaneamente (ex.: Ministração, Espontâneo, Solo).
  - Menu de contexto nativo com botão direito nos cards de pré-visualização 16:9 dos slides para alternar seções, duplicar e excluir slides sem precisar editar o texto manualmente.
- **Menu de Contexto Completo na Aba "Outros" do Painel de Mídias (`BottomPanel.svelte`):**
  - Supressão do menu de contexto padrão do navegador web (`e.preventDefault()`) em toda a aba "Outros".
  - Menu de contexto personalizado para cards da lista: Apresentar Agora (Ao Vivo), Adicionar à Setlist, Editar Item, Duplicar Item e Excluir do Catálogo.
  - Menu de contexto para os slides na grade de prévia 16:9: Apresentar Este Slide Ao Vivo, Adicionar à Setlist e Editar Apresentação.
  - Menu de contexto para áreas vazias: atalhos rápidos para criar Nova Programação (Agenda), Nova Apresentação de Texto, Novo Aviso / Comunicado e Recarregar Catálogo.
- **Aprimoramentos de Acessibilidade e Rolagem no Componente `ContextMenu.svelte`:**
  - Limite de altura máxima (`max-h-[85vh]`) com rolagem vertical automática (`overflow-y-auto`) e cálculo seguro de coordenadas (`Math.max(10, ...)`), garantindo que menus longos nunca vazem das bordas da tela.
- **Nova Aba "Outros" no Painel de Mídias para Agenda, Textos Livres, Avisos e Seções:**
  - Adição da aba "Outros" (`id="tab-others"`) na barra de navegação do painel inferior (`BottomPanel.svelte`) com badge de quantidade de itens cadastrados.
  - Catálogo persistente via módulo `customItems.ts` integrado ao banco de dados SQLite (`app_settings` com chave `custom_media_items`) e sincronização reativa via WebSocket em tempo real.
  - Seeding inicial com modelos pré-configurados úteis para o culto (Programação Semanal com horários e cultos, Boas-Vindas aos Visitantes e Avisos Gerais).
  - Barra de ferramentas com busca textual instantânea, filtros por categoria (`Todos`, `📅 Agenda`, `📝 Textos`, `📢 Avisos`, `🔖 Seções`), botão recarregar, importação direta de itens da setlist ativa e atalhos rápidos `+ Agenda`, `+ Texto` e `+ Aviso`.
  - Layout dividido em painel resizable:
    - Lista de cards com badges coloridos de tipo, indicador de slides, resumo/detalhes e botões de ação rápida (`+ Setlist`, `Ao Vivo`, `Editar` e `Excluir`).
    - Pré-visualização detalhada com cabeçalho de ações e grade responsiva de miniaturas 16:9 estilizadas para cada tipo de conteúdo (card de agenda com badges de dia/hora ou texto formatado).
  - Ações rápidas: clique duplo no card ou no slide para apresentação imediata ao vivo via `quickPresentMedia`, e adição à setlist ativa com feedback visual via Sonner.
- **Configurações Visuais e Tipográficas da Agenda (Projeção Pública e Monitor de Palco):**
  - Controles visuais dedicados para o tipo de mídia Agenda (`MediaKind::Schedule`) em `SettingsModal.svelte` nas abas "Projeção Pública" e "Monitor de Palco".
  - **Projeção Pública (`/public` e preview do operador):**
    - Opção de exibir ou ocultar o container com fundo translúcido (`schedule_box_background`).
    - Ajuste de opacidade do fundo do card de 10% a 100% (`schedule_bg_opacity`).
    - Largura máxima do container de 50% a 100% (`schedule_max_width_percent`).
    - Espaçamento interno com modos Compacto, Normal e Amplo (`schedule_padding`).
    - Alinhamento horizontal do conteúdo: Esquerda, Centro e Direita (`schedule_align_h`).
    - Configuração fina da tipografia com auto-scale: título mín/máx (18-64px / 48-160px), badges de dia da semana (12-36px), horário (12-32px) e texto de detalhes (12-40px).
    - Opções para exibir ou ocultar os distintivos (badges) de dia/horário e o rodapé com o título geral da agenda.
  - **Monitor de Palco (`/stage` e preview):**
    - Ajuste das fontes do Slide Atual da Agenda: auto-scale do título mín/máx (20-60px / 60-240px), badges de dia da semana (12-36px), horário (12-32px) e texto de detalhes (12-32px).
    - Ajuste do bloco "A Seguir" para o próximo evento da agenda com auto-scale do título mín/máx (12-48px / 40-160px).
  - **Simulação em Tempo Real:**
    - Alternador de prévia `[📅 Agenda]` adicionado à visualização 16:9 na aba "Fundos de Letras & CSS" para teste de contraste em tempo real com os presets de plano de fundo.
    - Prévia interativa em tempo real com `StagePreviewBox` na aba do Monitor de Palco refletindo instantaneamente as alterações de fontes para o evento atual e o próximo evento.

## [0.4.0] - 2026-10-31

### Adicionado
- **Exibição e Seleção de Imagens no Lower Third para Transmissão OBS (`/lower-third`):**
  - Renderização gráfica de imagens no terço inferior da transmissão (`LowerThirdView.svelte`), substituindo a exibição de texto bruto do caminho do arquivo.
  - Opções configuráveis em `LowerThirdSettings` e na aba "Lower Third" do `SettingsModal.svelte`:
    - `image_display_mode`: `'fullscreen'` (imagem em tela cheia cobrindo a transmissão), `'lower_third'` (banner ajustado dentro da tarja do terço inferior) ou `'hide'` (ocultar imagem na saída do OBS mantendo o vídeo limpo).
    - `image_fit`: ajuste de preenchimento `'contain'` (preservar proporções sem corte) ou `'cover'` (preenchimento completo da área).
    - Simulação visual interativa de imagem na prévia 16:9 das configurações.
  - Suporte à imagem alternativa dedicada para o Lower Third via campo `lower_image_url` em `MediaItem` e `lower_content` em `Slide` no backend Rust (`op-core`, `op-db`, `op-admin`) e frontend Svelte.
  - Ações no menu de contexto da setlist no painel principal (`AdminView.svelte`) para vincular/alterar e desvincular uma imagem específica para o Lower Third via seletor modal com prévia, e badges indicadores `Lower 🖼️` em `MediaItemRow.svelte` e no cabeçalho do slide.
- **Tipo de Mídia Agenda (Schedule) para Programação de Cultos e Festividades:**
  - Novo tipo de mídia no backend (`MediaKind::Schedule`, `"schedule"`, rótulo `"Agenda"`) e frontend (`ScheduleEvent`), persistido nas setlists em memória e no banco SQLite.
  - Modal dedicado de criação e edição (`ScheduleEditorModal.svelte`) com atalhos de um clique para dias da semana (`+ Domingo`, `+ Quarta`, `+ Sábado`, etc.) e eventos festivos futuros com data livre, horários e locais/detalhes.
  - Opção "Agenda / Programação..." adicionada ao menu `+` da setlist no painel principal e ao menu de contexto de área vazia e reedição de itens.
  - Renderização imersiva na Tela Pública (`PublicView.svelte`) e no preview do operador (`PublicPreviewBox.svelte`) com card translúcido sobre o papel de parede selecionado, badges destacados para dia e horário com ícone e auto-scaling inteligente no título do evento.
  - Sincronização sequencial com o Monitor de Palco (`StageView.svelte`) e preview (`StagePreviewBox.svelte`): cada evento compõe um slide da agenda, exibindo o dia e culto atual no bloco Slide Atual e antecipando o dia e horário seguintes no bloco A Seguir.
- **Aviso para o Palco em Tela Cheia Temporária (Flash Pop-in):**
  - Ao receber uma nova mensagem do operador, o Monitor de Palco (`/stage`) exibe o aviso em tela cheia com fundo translúcido escuro (`bg-black/95 backdrop-blur-xl`), tipografia ampliada de alto impacto e badge de alerta pulsante.
  - Temporizador automático configurável (`alert_flash_duration_seconds`, padrão: 5 segundos) com transição suave e recolhimento para a miniatura/caixa de aviso do rodapé ou coluna lateral.
  - Opção nas configurações para ativar/desativar o pop-in em tela cheia (`alert_fullscreen_flash`) e fechar imediatamente por clique ou tecla `Escape`.
- **Seletor de Quantidade de Músicas no Painel de Catálogo (50, 100, 150, 200, Todas):**
  - Controle integrado na barra de ações da aba de Músicas (`BottomPanel.svelte`) permitindo filtrar e paginar dinamicamente a quantidade de músicas exibidas com opções de `50`, `100`, `150`, `200` ou `Todas`.
  - Parâmetro `limit` suportado na API backend `GET /api/songs?limit=...`, truncando resultados com segurança após aplicação de filtros de busca e tags.
  - Persistência automática da preferência do operador no `localStorage` (`open_presenter_song_limit`).
- **Importação de Músicas (JSON, TXT, MD), Instalação da Harpa Cristã, Tags e Padrão de 2 Linhas por Slide:**
  - Importação flexível de arquivos de músicas nos formatos JSON (estruturado ou Harpa Cristã), texto puro (.txt) e Markdown (.md), preservando seções ou dividindo estrofes no padrão configurado.
  - Instalação oficial com 1 clique da Harpa Cristã completa (540 hinos tradicionais) a partir do arquivo embutido `assets/songs/harpa-crista.json` com fallback para download resiliente via GitHub raw, formatada no padrão configurado e categorizada automaticamente com tags `#harpa`, `#hinos`, `#tradicional`.
  - Sistema de tags e grupos para músicas com persistência relacional SQLite (migração `0009_song_tags.sql`), agregação de tags, listagem e barra de filtros interativa no catálogo (`Todas`, `#tag`).
  - Configuração de padrão de linhas por slide (padrão: 2 linhas por slide) customizável nas configurações (`song_settings`), aplicado automaticamente a músicas importadas e capturadas online na web (Holyrics/Vagalume).
  - Botão dedicado "2 Linhas/Slide" no editor de músicas (`SongEditorModal.svelte`) para reformatar letras instantaneamente mantendo partes estruturais (Verso, Refrão, etc.).
  - Nova aba "Músicas & Harpa" no modal de configurações com cartões informativos para instalação da Harpa Cristã, seletor de linhas por slide e importador de arquivos com atribuição de tags.
- **Sistema de Notificações Toast com Sonner para Ações e Eventos em Tempo Real:**
  - Integração do componente Sonner via `svelte-sonner` adaptado com estilização Shadcn/Tailwind UI, posicionado no canto superior direito no painel administrativo e topo central no controle remoto mobile.
  - Notificações instantâneas e não invasivas para início e parada de apresentações, salvamento e atualização de músicas no catálogo, alteração de modos de exibição (blackout/ocultar texto) e conexões de novos aparelhos na rede local.
  - Sincronização automática com eventos WebSocket (`WsMessage::ActionLogged`), informando operadores de desktop quando uma ação foi realizada remotamente via celular/tablet.
  - Exclusão estrita de toasts nas telas públicas e de transmissão (`/public`, `/stage` e `/lower-third`), preservando a projeção e a saída de vídeo 100% limpas.
- **Opção de Reiniciar a Aplicação e o Servidor (Interface Web e System Tray):**
  - Implementação de função multiplataforma segura para spawn desanexado do novo executável mantendo argumentos da linha de comando original (`restart_application`).
  - Adição da opção "Reiniciar OpenPresenter" no menu nativo da bandeja do sistema operacional (System Tray), permitindo reinicialização ágil pelo operador na barra de tarefas / menu bar.
  - Endpoints HTTP `POST /api/system/restart` e `POST /api/updater/restart` com agendamento desacoplado, rastreabilidade nos logs auditáveis e entrega limpa da resposta HTTP antes da finalização graciosa do processo anterior.
  - Botão de ação "Reiniciar Aplicativo Agora" no modal de configurações ao concluir a instalação de uma nova versão via Auto-Updater (`ReadyToRestart`) e cartão "Reiniciar Servidor e Aplicação" na aba Sobre com overlay de transição e polling automático para recarregar a página assim que o servidor voltar a responder.
- **Sistema de Logs de Auditoria e Identificação de Dispositivos Conectados:**
  - Criação da tabela persistente `action_logs` via migração SQLite `0008_action_logs.sql` registrando ações de apresentação, setlists, catálogo de músicas, cronômetros, configurações e auditoria de conexões.
  - Identificador único persistente de instância (`instance_id`) e extração automática de metadados do navegador/dispositivo (`device_info`), permitindo rastreabilidade precisa de qual operador realizou cada ação em rede local.
  - Nova aba "Histórico e Logs de Auditoria" na modal de configurações com filtragem dinâmica por categoria, paginação, limpeza e sincronização em tempo real via evento WebSocket `action_logged`.
  - Exibição refinada no dropdown de status de rede do cabeçalho, mostrando tipo de aparelho com ícones dedicados (computador, smartphone, tablet), sistema operacional/navegador, IP, rota e atalho direto para os logs.

### Melhorado
- **Resiliência e Diagnóstico do Google Cast Sender SDK (`index.html`, `cast.ts`, `CastControl.svelte`):**
  - Registro precoce de `window.__onGCastApiAvailable` e injeção assíncrona do SDK no `<head>` de `index.html`, eliminando a race condition de injeção dinâmica sob demanda e permitindo inicialização imediata do Cast Framework.
  - Implementação do diagnóstico de ambiente (`getCastDiagnostic`) para detectar acessos via IP de rede local (`http://192.168.x.x`), em que o Google Chrome desativa o Cast Sender por política de Contexto Seguro (que exige `localhost` ou HTTPS), além de orientar usuários em navegadores incompatíveis (Safari/Firefox).
  - Preservação de mensagens de erro detalhadas em `startCasting`, evitando sobrescrever causas específicas com a mensagem genérica de indisponibilidade.
  - Aprimoramento do banner de aviso do Cast com atalhos rápidos de 1 clique para abrir `/public` e `/stage` em nova aba e instruções claras para transmissão nativa de aba via menu do Google Chrome.
- **Rótulos Flutuantes em Posicionamento Absoluto no Monitor de Palco (`StageView.svelte`):**
  - Reposicionamento dos cabeçalhos dos blocos "Slide Atual" e "A Seguir (Próximo)" com estilo flutuante em posicionamento absoluto (`absolute top-2 left-3 right-3`) e fundo translúcido sutil.
  - Eliminação do consumo vertical rígido de 30px–50px causado por barras estáticas de cabeçalho, liberando 100% da altura e largura útil dos blocos para o algoritmo de `autoScale`, permitindo que as letras de louvor e versículos bíblicos alcancem tamanhos muito maiores e mais legíveis.
  - Atualização correspondente no preview de palco (`StagePreviewBox.svelte`).
- **Fontes Maiores e Controles de Tamanho no Monitor de Palco (`/stage` e `SettingsModal.svelte`):**
  - Aumento significativo dos tamanhos de fonte do Relógio, Timer/Cronômetro e Aviso para o Palco, garantindo que preencham melhor o espaço útil da tela e sejam perfeitamente legíveis a 10–30 metros de distância.
  - Novos controles deslizantes na aba "Palco" das configurações com ajustes numéricos em tempo real para Relógio (`clock_font_size`: 24px a 96px, padrão 48px), Timer (`timer_font_size`: 28px a 120px, padrão 56px) e Aviso (`alert_font_size`: 16px a 64px, padrão 28px).
  - Paridade visual proporcional no preview do operador (`StagePreviewBox.svelte`).
- **Simplificação e Agrupamento das Saídas no Cabeçalho do Operador (`AdminView.svelte`):**
  - Substituição da fileira de 5 botões individuais (`Iniciar Public`, `Iniciar Stage`, `Cast`, `QR Code`, `Remoto`) por uma Central de Saídas Única com o menu dropdown `Saídas`.
  - Agrupamento semântico claro no menu suspenso em duas seções: "Telas do Computador" (Projeção Pública `/public`, Retorno de Palco `/stage` e Lower Third `/lower-third` para OBS) e "Sem Fio & Dispositivos" (Google Cast, Controle Remoto Mobile `/remote` e QR Codes de rede).
  - Indicador visual animado de conexão ativa no botão `Saídas` quando houver transmissão Google Cast em andamento (`castStore.isConnected`).
  - Redução drástica da densidade visual do cabeçalho, deixando apenas os controles essenciais no canto direito (`Online`, `Saídas`, `Configurações` e badge de atualização).
- **Exibição e Descoberta de IP na Rede Local (LAN) para Servidor e Vite:**
  - Atualização do banner de inicialização no terminal (`main.rs`) exibindo tanto o acesso local (`http://localhost:<PORTA>`) quanto o endereço na rede local (`http://<IP_LOCAL>:<PORTA>`), além das URLs de todas as telas (Admin, Pública, Palco, Controle Remoto, Lower Third e WebSocket).
  - Suporte à variável de ambiente `HOST` no servidor Axum (padrão: `0.0.0.0`), permitindo especificar a interface de escuta.
  - Sonda multi-alvo em `get_local_ip()` (`routes.rs`) cobrindo conexões sem internet externa (roteadores offline com sub-redes `192.168.x`, `10.x`, `172.x` e multicast `224.0.0.1`).
  - Configuração `server.host: true` e proxy para `/media` no `vite.config.ts`, permitindo expor o frontend em desenvolvimento na rede local para testes em smartphones, tablets e Chromecasts.
- **Remoção do Limite Fixo de 50 Músicas e Sincronização Dinâmica do Catálogo:**
  - Remoção do teto hardcoded de `LIMIT 50` em `search_songs` (`op-db`), permitindo exibir o catálogo integral com todos os louvores e os 540 hinos da Harpa Cristã tanto na listagem geral quanto em filtros por tag (`#harpa`).
  - Elevação do limite de busca FTS5 e LIKE para até 1.000 resultados, viabilizando pesquisas abrangentes em grandes acervos musicais.
  - Sincronização reativa instantânea através do evento `openpresenter:songs-changed` e no retorno à aba de músicas (`activeTab === 'songs'`), recarregando o catálogo automaticamente após salvar, editar ou instalar hinos nas configurações.
- **Resiliência e Agilidade na Busca de Músicas Online no Command Palette:**
  - Substituição do botão rotativo cíclico no cabeçalho do Command Palette por um controle segmentado direto com 3 modos dedicados (`[🎵 Músicas]`, `[📖 Bíblia]`, `[🌐 Web]`), permitindo alternar e pesquisar online com um único clique sem requerer cliques sucessivos.
  - Implementação de cancelamento atômico de buscas assíncronas com `AbortController` e identificador sequencial `searchId`, eliminando conflitos de concorrência e requisições duplicadas entre cliques diretos e o temporizador de debounce reativo.
  - Pré-seleção inteligente da Ação 2 ("Buscar na internet") ao digitar um título de louvor inexistente no catálogo local (`localResults.length === 0`), permitindo disparar a busca web diretamente com a tecla Enter sem desviar para a busca bíblica.
  - Preservação contínua de foco no campo de texto (`inputElement.focus()`) ao trocar de abas, contagem de resultados na aba Online e re-execução imediata ao pressionar Enter na aba Web.
- **Separação Correta de Slides e Redimensionamento com Resizable Shadcn no Catálogo de Músicas:**
  - Decomposição fidedigna das letras de músicas usando `parseRawLyrics(song.lyrics_raw)`, gerando slides 16:9 individuais para cada estrofe delimitada por linhas em branco (`\n\n`), evitando o problema onde dezenas de estrofes eram condensadas em um único card gigante.
  - Grade responsiva com quebra automática (*wrap*) em 1, 2, 3 ou 4 colunas (`grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-3`), adaptando o layout dos slides proporcionalmente à largura útil disponível.
  - Integração da suíte Shadcn `ResizablePaneGroup`, `ResizablePane` e `ResizableHandle` no painel de músicas (`BottomPanel.svelte`), permitindo ao operador redimensionar horizontalmente a proporção entre a lista do catálogo e o painel de pré-visualização de slides com alça de arraste visual (*drag handle*).
- **Ajuste Visual e Espaçamento do Resizer do Painel de Mídias:**
  - Desacoplamento do separador de redimensionamento do painel inferior de mídias (`BottomPanel.svelte`), posicionando-o no fluxo superior com margem dedicada para não sobrepor os botões de seleção de abas ("Músicas", "Imagens", etc.).
  - Unificação da cor de fundo do separador com o fundo do painel (`bg-card`), eliminando contraste indevido de faixa cinza.
  - Atualização da cor do indicador de arraste (*drag indicator*) para tom neutro com maior visibilidade (`bg-neutral-400 dark:bg-neutral-500`) e realce na cor primária durante interações e arraste ativo.
- **Importação de Múltiplas Versões da Bíblia Simultaneamente ("Um a Um"):**
  - Habilitação de seleção múltipla de arquivos (`multiple`) no diálogo nativo do sistema operacional com suporte às extensões `.sqlite`, `.db` e `.sqlite3`.
  - Processamento em fila sequencial ("um a um") com leitura assíncrona em Base64, requisição individual à API e notificação toast Sonner para cada versão instalada.
  - Card de progresso visual com indicador percentual, contagem de versões concluídas e nome do arquivo em processamento.
  - Suporte a múltiplos caminhos de arquivo separados por vírgula ou nova linha na importação manual por caminho ("Por Caminho...").
  - Adição de contador atômico sequencial no gerador de ID da versão (`BIBLE_IMPORT_COUNTER`) no backend `op-admin`, prevenindo colisões em uploads quase instantâneos.
- **Destaque Visual com Fundo Vermelho no Botão de Parar Apresentação no Header do Remote:**
  - Aplicação de fundo vermelho de alta visibilidade (`bg-red-600 hover:bg-red-500 text-white`) no botão de parar apresentação no cabeçalho do Controle Remoto Mobile (`/remote`), com ícone de quadrado preenchido e rótulo adaptativo ("Parar"), tornando a interrupção da projeção imediata e intuitiva em telas touch.
- **Layout de 3 Linhas no Monitor de Palco e Recálculo Automático de Proporções (Soma 100%):**
  - Implementação do layout de 3 linhas horizontais empilhadas (`stacked-rows`) no Monitor de Palco (`/stage`), posicionando Aviso para o Palco, Relógio e Cronômetro em uma barra horizontal inferior abaixo do Próximo Slide, garantindo 100% da largura útil da tela para os textos do slide atual e do próximo slide.
  - Seletor de layout ("3 Linhas Horizontais" vs "Coluna Lateral Direita") nas configurações com persistência local e no backend.
  - Algoritmo de rebalanceamento proporcional automático nos controles deslizantes de altura (`current_slide_percent`, `next_slide_percent` e `footer_time_percent`), mantendo a soma das três áreas invariavelmente em 100% com indicador visual em tempo real.
  - Atualização completa do componente de preview (`StagePreviewBox.svelte`) para refletir com paridade visual o modo de layout selecionado e suas respectivas proporções.
- **Redimensionamento Fluido do Painel de Mídias e Suíte Resizable Shadcn:**
  - Eliminação da latência e atraso perceptível no redimensionamento manual do painel inferior de mídias (`BottomPanel.svelte`) através da desativação condicional da transição CSS (`transition-[height]`) durante o arrasto, captura global do cursor `row-resize` e bloqueio de seleção acidental de texto.
  - Adição de indicador visual centralizado de grip bar estilizado no separador superior do painel inferior.
  - Introdução da biblioteca de componentes `ui/resizable` no padrão shadcn-svelte (`ResizablePaneGroup`, `ResizablePane`, `ResizableHandle`) baseada em `paneforge`.
- **Altura Otimizada ao Abrir a Aba de Bíblia:**
  - Expansão automática do painel inferior para 75% da altura útil da janela (`Math.round(window.innerHeight * 0.75)`) ao selecionar a aba "Bíblia" com o painel fechado ou com altura padrão reduzida.
  - Proporciona espaço ergonômico e amplo para consulta de livros, capítulos, versículos e buscas textuais, preservando a barra superior e o preview do slide ativo.

### Corrigido
- **Resolução Absoluta de URLs de Mídia e Polling Resiliente do SDK no Google Cast:**
  - Implementação da função canônica `resolveMediaUrl(url: string | null | undefined): string` no frontend (`cast.ts` e `backgrounds.ts`), garantindo que planos de fundo (imagens e vídeos), logotipos da igreja e slides de imagem direta recebam URLs absolutas apontando para o servidor local (`${window.location.origin}/...` ou parâmetro `?server=...`).
  - Adição da função `resolveCssUrls(style: string)` em `backgrounds.ts`, normalizando referências `url(...)` relativas embutidas em gradientes e propriedades CSS inline para URLs absolutas antes da aplicação no DOM.
  - Atualização dos componentes `PublicView.svelte` e `PublicPreviewBox.svelte` para utilizar consistentemente `resolveMediaUrl` em elementos `<video>`, `<img>` e em estilos `background-image`.
  - Reformulação do carregador do SDK do Google Cast (`loadCastSdk` em `cast.ts`) com sondagem assíncrona periódica a cada 250ms (com limite de 7s) e limpeza de cache de promessa em caso de falha, eliminando o bloqueio permanente que gerava a mensagem de indisponibilidade indevida ("Google Cast SDK indisponível no momento").
- **Estilização, CORS Irrestrito e Resolução de Mídia no Google Cast (Web Receiver):**
  - Configuração de cabeçalhos CORS explícitos (`Access-Control-Allow-Origin: *`, `Access-Control-Allow-Methods: GET, HEAD, OPTIONS`, `Access-Control-Allow-Headers: *`) em todos os manipuladores de arquivos estáticos (`static_files.rs`), arquivos de mídia (`routes.rs`) e middleware global no Axum (`main.rs`), garantindo que requisições de CSS, fontes e mídias sem cabeçalho `Origin` (como em inspeções com `curl -I`) recebam liberação irrestrita de CORS.
  - Adição da rota unificada `/media/{*subpath}` com resolução sequencial resiliente em subpastas conhecidas (`media/`, `media/wallpapers/`, `media/images/`, `media/church_brand/`).
  - Tag canônica `<base href="/" />` no `<head>` de `index.html` e suporte direto a query params (`?view=public`, `?view=stage`, `?view=remote`) no roteador do `App.svelte` para compatibilidade total com webviews e iframes do Chromecast.
  - Estilos críticos inline de fallback no container raiz `<main>` de `PublicView.svelte` e no `body`/`#app` de `index.html`, prevenindo flashes de tela branca e garantindo fundo preto e centralização imediata durante o carregamento inicial no receptor.
- **Sincronização de versículos bíblicos ao vivo no painel admin em múltiplas instâncias:**
  - Correção na validação de passagem ativa em `BiblePanel.svelte`, assegurando que a marcação em verde e o selo "Ao Vivo" sejam exibidos estritamente quando o livro e capítulo atualmente abertos corresponderem à passagem em projeção.
  - Eliminação de falso-positivo onde instâncias secundárias exibiam o mesmo número de versículo em verde em capítulos não relacionados (ex: 1Ts 1:7 aparecendo verde quando 1Ts 5:7 estava sendo apresentado).
- **Sentido na navegação de slides via teclado e sincronização em tempo real:**
  - Correção nas funções `nextSlide()` e `prevSlide()` em `AdminView.svelte`, assegurando que o cálculo do próximo slide utilize o índice ativo em tempo real (`active_slide_index`) quando a mídia estiver ao vivo, evitando retrocessos involuntários ao pressionar `ArrowRight`, `PageDown` ou `Espaço`.
  - Inicialização explícita de `focusedSlideIndex` ao disparar versículos bíblicos (`handlePresentScripture`), músicas e imagens.
  - Sincronização contínua do foco do operador quando outro aparelho conectado (ou controle remoto mobile) alterar o slide ativo.

## [0.3.1] - 2026-10-30

### Corrigido
- **Resolução de Mídia e Renderização na Saída Lower Third (`/lower-third`):**
  - Correção na resolução de slide ativo em `LowerThirdView`, expandindo a busca para `$mediaItemsList`, `$activeSetlist` e fallback assíncrono sob demanda `/api/songs/:id`, garantindo que músicas da biblioteca/setlist e textos bíblicos sejam projetados normalmente.
  - Correção da exibição no navegador convencional: inclusão de classes explícitas `is-lower-third` no `<html>` e `<body>`, eliminação da tela branca vazia com introdução de tela de status elegante quando não há slides em exibição e botão de alternar simulação de vídeo/transparência alfa para testes no desktop.
- **PWA no iOS apontando para `/remote`:**
  - Criação de manifesto dedicado `manifest-remote.webmanifest` com `start_url: "/remote"` e `scope: "/remote"`.
  - Alternância dinâmica do manifesto e tags de título do iOS (`apple-mobile-web-app-title`) em `App.svelte` de acordo com a rota ativa.
  - Redirecionamento automático de dispositivos móveis em modo standalone (PWA instalado) que abrirem na raiz `/` diretamente para o controle remoto `/remote`.

## [0.3.0] - 2026-10-30

### Adicionado
- **Ícone Nativo do Executável do OpenPresenter (Multiplataforma):**
  - No macOS, geração do arquivo de ícones oficial `.icns` com resolução Retina de 16x16 até 1024x1024 (`assets/branding/open-presenter-app-icon.icns`).
  - Criação de script de empacotamento (`scripts/package-macos.sh`) gerando o bundle nativo `OpenPresenter.app` com `Info.plist` e recursos de ícone completos.
  - Atribuição do ícone oficial da marca diretamente no arquivo executável Mach-O (`open-presenter`) via atributos estendidos do Finder (`com.apple.FinderInfo`), garantindo que o arquivo avulso exiba o ícone no Finder e desktop.
  - Configuração em tempo de execução no `main.rs` para registrar o ícone oficial no Cocoa `NSApplication`, assegurando exibição na Dock do macOS e no alternador de tarefas (Cmd+Tab).
  - No Windows, incorporação do ícone nos recursos PE do executável `.exe` via `winresource` apontando para `open-presenter-app-icon.ico`.
- **Suporte a Progressive Web App (PWA) e Instalação Standalone:**
  - Criação do manifesto web (`manifest.webmanifest`) com ícones oficiais de alta resolução (192x192 e 512x512), tema escuro e atalhos rápidos para o Painel, Remoto, Telão e Palco.
  - Implementação de Service Worker (`sw.js`) permitindo a instalação do OpenPresenter como aplicativo autônomo (standalone) no desktop e em smartphones (Android e iOS).
  - Suporte completo à área segura de dispositivos Apple (`viewport-fit=cover`, `safe-area-inset-top`, `safe-area-inset-bottom`) e meta tags de app em tela cheia.
- **Refinamento Ergonômico do Controle Remoto Mobile (`/remote`):**
  - **Navegação Bíblica com Sub-Abas em Grade:** Divisão em **Livros** (grade com 3 colunas e filtro AT/NT), **Capítulos** (grade touch com botões de 44px) e **Versículos** (leitura integral, navegação rápida e projeção direta com um toque).
  - **Input Group e Drawer Shadcn:** Seletor de versão bíblica elegante deslizando de baixo para cima (Drawer) integrado em grupo com o campo de busca.
  - **Card de Controle ao Vivo Retrátil (Collapsible):** Opção de recolher/expandir o card do slide atual, liberando 80% do espaço vertical da tela para leitura da Bíblia e seleção de músicas.
  - **Estados Ativos (Active States):** Indicação visual de "Ao Vivo" nas estrofes das músicas e nos versículos que estão projetados no telão público em tempo real.
  - **Header Otimizado para Touch com Branding Oficial:** Logotipo oficial SVG do OpenPresenter Minimal e botões de emergência com áreas de toque ampliadas.
  - **Correção da Setlist:** Carregamento detalhado via `/api/setlists/:id` com suporte a alternar entre múltiplos cultos cadastrados.
- **Saída Lower Third Transparente para Transmissão / OBS Studio (`/lower-third`):**
  - Nova tela dedicada e otimizada para software de transmissão ao vivo (OBS Studio, vMix, Wirecast) com canal alfa nativo e transparência total de fundo.
  - Projeção de letras de louvor e passagens bíblicas ancoradas no terço inferior da tela, sem obstruir o pastor, pregador ou ministro no enquadramento da câmera.
  - 4 temas visuais selecionáveis:
    - **Gradiente Central:** Máscara radial elíptica que escurece suavemente sob o texto e se dissipa nas extremidades para uma estética refinada de transmissão broadcast.
    - **Barra Inferior:** Faixa horizontal contínua de ponta a ponta com borda acentuada no estilo jornalístico/TV.
    - **Caixa Flutuante:** Pílula arredondada com efeito *glassmorphism* e desfoque de fundo (*backdrop blur*).
    - **Minimalista:** Apenas tipografia com contorno e sombras fortes para contraste máximo sem caixas visíveis.
  - Opções completas de personalização na nova aba **Transmissão (OBS / vMix)** nas Configurações:
    - Ativação/desativação independente da transmissão com um clique.
    - Personalização da cor de fundo (RGBA), opacidade (10% a 100%), distância da margem inferior e largura máxima.
    - Tipografia flexível: tamanho da fonte (20px a 56px), peso (Normal a Extra Negrito) e alinhamento (Esquerda, Centro, Direita).
    - Níveis de sombra de texto para contraste sobre cenas claras ou escuras (Nenhuma, Suave, Média, Forte).
    - Animações de transição configuráveis: Fade suave, Deslize vertical (Slide), Zoom leve ou Instantânea.
    - Badge opcional para identificação de referência bíblica ou título/autor da música.
    - Prévia interativa em proporção 16:9 com simulação de imagem de câmera de palco e alternador entre louvor e bíblia.
  - Integração no modal de compartilhamento (`ShareOutputsModal.svelte`) com instruções detalhadas para Browser Source do OBS Studio.
  - Atalho no menu do System Tray ("Abrir Lower Third (OBS / Live)") e exibição da rota no banner do console.
- **Controle Remoto Mobile para Smartphones (`/remote`):**
  - Nova interface web dedicada e otimizada para smartphones (mobile-first e touch ergonomics), permitindo aos operadores, pregadores e líderes de louvor controlarem o culto diretamente do celular via rede local Wi-Fi.
  - Navegação inferior fixa com 3 abas principais:
    - **Setlist:** Visualização da ordem de culto em tempo real com indicador visual do item ativo, expansão de slides e avanço imediato.
    - **Músicas:** Catálogo e busca instantânea de letras, prévia de estrofes e projeção rápida com um toque.
    - **Bíblia:** Seletor de traduções bíblicas ativas, livros e capítulos, busca rápida por referência ou palavras e projeção ao vivo de versículos.
  - Card de controle persistente no topo com visualização do slide ativo e botões grandes de Anterior e Próximo para o polegar.
  - Botões de emergência rápida: Blackout total, Limpar Texto e Parar Apresentação.
  - Aba dedicada no modal de compartilhamento (`ShareOutputsModal.svelte`) com QR Code para leitura rápida com a câmera de qualquer smartphone conectado ao Wi-Fi da igreja.
  - Atalho no menu do System Tray ("Abrir Controle Remoto (Mobile)") e exibição da rota no banner de inicialização.
- **Paridade Visual 100% no Preview da Projeção Pública do Painel Admin (`PublicPreviewBox.svelte`):**
  - Implementação de renderização virtual com resolução base HD 1080p (1920x1080) escalada dinamicamente via `transform: scale()` para o tamanho exato da coluna de preview.
  - O auto-scale (`autoScale.ts`), as quebras de linha de texto, proporções de margens, tipografia, logotipo da igreja e posicionamento de referência bíblica agora são 100% idênticos à tela pública real do projetor (`/public`).
- **Opções Avançadas de Referência Bíblica e Encaixe de Fundo na Projeção Pública:**
  - Adicionada opção de posicionamento da referência bíblica: **No Rodapé** (barra inferior com divisor elegante) ou **Abaixo do Texto** (acompanhando o versículo centralizado).
  - Controle deslizante para personalizar o tamanho da fonte da referência bíblica no rodapé (16px a 64px, padrão 28px).
  - Opção de Encaixe do Papel de Parede na Projeção (`wallpaper_fit`): `contain` (sem cortes em TV/Chromecast), `cover` (preenchimento completo) e `fill` (esticar sem bordas).
  - Margens seguras aplicáveis ao papel de parede (`wallpaper_safe_margins`) para proteger contra overscan de televisores HDMI e Chromecast.
- **Privacidade e Filtro de Imagens Importadas vs. Sistema na Galeria (`BottomPanel.svelte`):**
  - Por padrão, a galeria de imagens exibe apenas arquivos de pastas importadas/mapeadas (`is_external: true`), impedindo que fotos pessoais ou arquivos residuais do sistema apareçam acidentalmente em cultos.
  - Adicionado botão de alternância de privacidade na barra de ferramentas ("Pastas Importadas" vs. "Todas + Sistema"), persistido no armazenamento local do navegador.
- **Separação de Ajustes para Louvores e Textos Bíblicos na Projeção Pública e Retorno de Palco:**
  - Na aba **Projeção Pública**, inclusão de navegação por sub-seções independentes: `Letras de Louvor`, `Textos Bíblicos` e `Margens & Geral`. Permite configurar alinhamentos, limites de tamanho de fonte e aproveitamento de largura de tela de forma desacoplada para músicas e versículos.
  - Na aba **Monitor de Palco**, divisão em 3 seções: `Letras de Louvor no Palco`, `Textos Bíblicos no Palco` e `Layout & Tempo`, com personalização dedicada de cores (texto e moldura do versículo) e tamanho mínimo de fonte para garantir legibilidade no púlpito.
  - Na aba **Fundos de Letras & CSS**, inclusão de alternador na prévia 16:9 em tempo real entre `[🎵 Letra de Louvor]` e `[📖 Texto Bíblico]`, permitindo validar o contraste e o estilo em ambos os tipos de conteúdo.

### Corrigido
- **Busca Bíblica no Controle Remoto Mobile:**
  - Correção da rota de busca textual FTS para `/api/bibles/:id/search` e inclusão de parser de referências bíblicas instantâneas (ex: "Jo 3:16", "Sl 23") via `parseBibleReference`, permitindo navegar e projetar passagens digitadas diretamente na barra de busca.
- **Divisão de Estrofes e Estrutura de Músicas no Remoto:**
  - Substituição da lógica anterior pelo parser canônico `parseRawLyrics`, respeitando blocos separados por quebras de linha duplas (`\n\n`) e cabeçalhos de seção (`##`), dividindo músicas longas em estrofes adequadas para projeção e toque touch.
- **Projeção Contínua e Indicador de Slides na Bíblia:**
  - Correção do indicador de slides estático (`1/1`) na Bíblia: ao apresentar versículos pelo celular, todos os versículos do capítulo são carregados como slides do `MediaItem`, permitindo ao operador ou pregador avançar e recuar versículos com os botões Anterior/Próximo e acompanhar a contagem real (`Slide X/Total`).
- **Atualização do Catálogo de Músicas no Remoto:**
  - Adicionado botão de recarga instantânea (`RefreshCw`) ao lado do campo de busca de músicas.
- **Alinhamento e Geometria dos Toggles e Switches de Configuração:**
  - Substituição da geometria anterior com posicionamentos absolutos manuais por modelo robusto baseado no padrão Tailwind UI (`border-2 border-transparent` e translação `translate-x-5`), corrigindo o botão circular que vazava para fora da pílula verde.
  - Correção do contraste nas chaves de alternância que ficavam totalmente brancas quando ativas (`peer-checked:bg-primary`).
- **Priorização de Arquivos Estáticos Compilados do Frontend em Disco:**
  - Em `op-admin`, priorização dos arquivos estáticos locais em `frontend/dist` antes dos assets embutidos em tempo de compilação, permitindo que alterações recentes de interface, CSS e Chromecast sejam servidas imediatamente aos clientes sem necessidade de recompilar o binário Rust.
- **Centralização Vertical e Auto-scale de Versículos Bíblicos na Projeção Pública (`/public`):**
  - Correção da distribuição vertical de versículos bíblicos na tela pública, centralizando o texto harmoniosamente no viewport e garantindo o aproveitamento total de largura (`w-full`) para que a fonte expanda de maneira mais legível.
- **Contraste e Visibilidade em Toggles e Switches de Configuração:**
  - Substituição da cor primária monocromática nas chaves de alternância ativas (`role="switch"`) por fundo esmeralda de alto contraste (`bg-emerald-600`) e borda nítida quando inativo, eliminando a renderização totalmente branca que impedia identificar se as opções estavam ligadas ou desligadas.
- **Integração com Google Cast (Chromecast) para Telas Pública e Retorno de Palco:**
  - Carregamento sob demanda do Google Cast Web Sender SDK (`cast_sender.js`) com gerenciador centralizado em `frontend/src/lib/cast.ts`.
  - Transmissão sem fio com latência quase zero (< 30ms) utilizando Web Receiver Chromium e sincronização via WebSocket direto na rede local.
  - Suporte completo à transmissão tanto da Tela Pública (`/public`) quanto do Monitor de Retorno de Palco (`/stage`).
  - Nova aba "Chromecast" dentro do modal de compartilhamento de saídas na rede local (`ShareOutputsModal.svelte`) com componente dedicado `CastControl.svelte`.
  - Atalho de transmissão Cast com indicador de status no cabeçalho do painel do operador (`AdminView.svelte`).
  - Guia de contingência e orientações passo a passo para espelhamento nativo de aba via Chrome / Edge em ambientes 100% offline.
  - Registro de decisão arquitetural (ADR 0013) documentando a superioridade do Web Receiver com WebSocket local em relação a streams de vídeo HLS para projeção de cultos ao vivo.

## [0.2.0] - 2026-10-30

### Adicionado
- **Refinamento de Craft, Acessibilidade (A11y) e Design Tokens no Painel do Operador (Impeccable Audit):**
  - Eliminação de todos os anti-patterns de interface detectados pelo Impeccable (remoção de `gray-on-color` e substituição de `animate-bounce` por transições intencionais e suaves).
  - Suporte completo e nativo a `prefers-reduced-motion` no CSS global (`frontend/src/app.css`), honrando preferências de acessibilidade do usuário contra movimento excessivo.
  - Implementação completa do padrão WAI-ARIA em abas (`role="tablist"`, `role="tab"`, `aria-controls`, `aria-selected`, `role="tabpanel"`) e no redimensionador superior acessível por teclado com setas (`role="separator"`, `aria-orientation`) em `BottomPanel.svelte`.
  - Enriquecimento semântico com `aria-label`, `aria-expanded`, `aria-haspopup` e anéis de foco visíveis (`focus-visible:ring-2`) em todos os botões de ação, menus e modais do operador em `AdminView.svelte`.
  - Padronização de tokens de design semânticos no lugar de classes neutras estáticas (`bg-card`, `border-border`, `bg-muted`, `text-foreground`, `text-muted-foreground`).
  - Atualização do componente base `Button.svelte` para suportar e propagar atributos ARIA (`aria-label`, `aria-expanded`, `aria-haspopup`, `aria-controls`) de primeira classe.
  - Atualização do ecossistema de skills Impeccable para a versão mais recente (`v4.8.0`).
- **Painel Flutuante de Conexões WebSocket Ativas no Cabeçalho:**
  - O indicador "Online" no topo da interface agora é um botão interativo com contador de clientes conectados.
  - Ao clicar, exibe um dropdown moderno listando todas as conexões WebSocket ativas em tempo real, informando o tipo do cliente (Painel Operador, Projetor Público, Retorno de Palco), endereço IP do dispositivo, rota aberta (`/`, `/public`, `/stage`) e horário da conexão.
  - Adicionado endpoint `GET /api/connections` e sincronização instantânea via evento `ConnectionsUpdated`.
- **Busca Bíblica Integrada por Referência e Palavras no Command Palette Global:**
  - Adicionada aba dedicada **Bíblia Sagrada** no Command Palette global (`Ctrl+K` / `Cmd+K`), com navegação por teclado rápida e atalho `Tab`.
  - Suporte à busca de passagens bíblicas por referência (ex: `João 3:16`, `Sl 23:1-4`, `Romanos 8`), listando instantaneamente os versículos solicitados com opção de projetar passagem completa ou versículos individuais.
  - Suporte à busca textual por palavras-chave (ex: `luz do mundo`, `princípio`), consultando a API de pesquisa bíblica e listando resultados com livro, capítulo, versículo e texto.
  - Ações imediatas por teclado e mouse: `Enter` projeta o versículo ou passagem ao vivo, e `Shift+Enter` adiciona diretamente à setlist ativa.
  - Seletor rápido de versão bíblica instalada (ARA, NVI, etc.) integrado no cabeçalho do Command Palette.
- **Título Configurável para o Cronômetro no Stage Display:**
  - Adicionado campo de título editável e chips rápidos de sugestão ("Pregação", "Louvor", "Oração", "Avisos", "Palavra", "Ceia") no painel do cronômetro do operador.
  - O título definido é exibido em destaque no cabeçalho do bloco do cronômetro no monitor de palco (`/stage`), no modo standby e no preview do operador.
  - Presets de minutos e botões de incremento preservam o título customizado definido pelo operador.
- **Importação de Fundos de Imagens e Vídeos na Aba de Mídias > Fundos:**
  - Adicionado botão "Importar Fundo" na barra de ferramentas da aba de Fundos com suporte a imagens e clipes de vídeo (.mp4, .webm, .mov).
  - O backend passa a reconhecer e listar arquivos de vídeo na pasta de papéis de parede locais com streaming e detecção de MIME apropriada.
  - O sistema de resolução de planos de fundo identifica arquivos de vídeo e ativa reprodução em loop contínuo e silencioso (`autoplay`, `loop`, `muted`, `playsinline`) na tela pública (`/public`) e no preview do operador.
  - A galeria da aba de Fundos e o modal seletor exibem cartões interativos de vídeo com prévia em movimento e badge identificador `<Film /> Vídeo`.
- **Customização de Fundos de Letras, Estilos CSS e Cores de Texto nas Configurações:**
  - Adicionada a aba dedicada "Fundos de Letras & CSS" nas Configurações do OpenPresenter.
  - Permite configurar o CSS da propriedade `background` (gradientes lineares, radiais, mesh ou cores sólidas), classe de animação CSS e a cor específica do texto (`textColor`) para cada plano de fundo.
  - Simulador de Projeção 16:9 em tempo real dentro das Configurações, exibindo tipografia de letra e rodapé bíblico harmonizados na cor configurada para o fundo.
  - Criação de novos fundos customizados ilimitados com nome, estilos e cores próprias.
  - Seletor de cores hexadecimal com paleta rápida de cores de alto contraste recomendadas (Branco Puro, Off-White, Dourado/Ouro, Âmbar, Ciano Gelo, Menta Verde, Rosa Claro).
  - Ações para definir um fundo como padrão para letras de louvor, restaurar presets nativos ou excluir presets customizados.
  - A tela pública (`/public`) e o preview do operador renderizam instantaneamente o texto e rodapés utilizando a cor configurada para o fundo ativo com sincronização em tempo real via WebSocket.
- **Suporte a Sub-pastas na Aba de Imagens e Varredura Hierárquica de Mídias:**
  - O sistema de varredura de pastas de mídia locais agora percorre diretórios recursivamente, descobrindo automaticamente todas as sub-pastas e seus arquivos de imagem.
  - Na aba de Imagens do painel inferior, adicionada navegação expansível na árvore lateral de pastas, cards navegáveis de sub-pastas no topo da galeria e navegação por breadcrumbs para entrar e sair de sub-diretórios.
  - Imagens dentro de sub-pastas exibem identificador discreto de sua localização e podem ser apresentadas ao vivo ou adicionadas à setlist normalmente.
  - O modal de inserção de imagens para setlist passa a buscar e indicar sub-pastas na listagem de arquivos.
- **Auto-scale Dinâmico e Controle de Tamanho de Fonte na Tela Pública (/public):**
  - Implementado auto-scale responsivo para textos de músicas e versículos na projeção pública, ajustando dinamicamente o tamanho da fonte para preencher a tela de forma harmoniosa.
  - Quando a quebra de linha estiver desativada (`word_wrap: false`), eliminadas as reticências (`...`); o auto-scale reduz suavemente o tamanho da fonte para que todas as linhas caibam inteiramente na largura da tela.
  - Adicionadas configurações de **Tamanho Máximo da Fonte** (alvo de impacto para frases curtas, padrão 128px / 8rem) e **Tamanho Mínimo da Fonte** (padrão 24px) na aba de Projeção Pública.
- **Preset Grid Moderno Pro Padronizado, Auto-scale e Maximização de Espaço no Monitor de Palco (/stage):**
  - O monitor de palco e seu preview foram simplificados e unificados no preset **Grid Moderno Pro**, garantindo a melhor experiência visual para palco.
  - Implementado sistema de auto-scale dinâmico com medição e ajuste em tempo real (ResizeObserver e busca binária de font-size), fazendo com que o texto dos slides preencha todo o espaço do quadro sem transbordar.
  - Adicionada configuração de **Tamanho Mínimo da Fonte** (`min_font_size`, padrão 24px) nas Configurações de Palco para garantir legibilidade ideal mesmo em textos extensos.
  - Removidos gaps e cantos arredondados (`rounded-none`, `gap-0`, `p-0`) entre as caixas do palco para maximizar a área útil de visualização.
  - A caixa de mensagens e avisos para o palco agora permanece sempre visível na coluna lateral com estado neutro quando inativa, eliminando saltos bruscos de layout quando mensagens entram ou saem do ar.
- **Modo de Descanso (Standby) com Relógio e Cronômetro Gigantes no Monitor de Palco:**
  - Quando não há apresentação ativa (repouso com papel de parede da setlist no público), o monitor de palco (`/stage`) e seu preview exibem automaticamente um relógio em tipografia gigante, data por extenso e o cronômetro/timer centralizado com alertas de aviso e overtime.
  - Ao iniciar qualquer slide de música ou bíblia, a tela comuta instantaneamente para o preset configurado de slides.
- **Sincronização em Tempo Real de Configurações e Recarga Remota das Telas:**
  - Alterações salvas nas configurações agora disparam transmissão imediata via WebSocket (`WsMessage::SettingUpdated`), atualizando as telas `/public` e `/stage` instantaneamente sem necessidade de recarregar a página (F5).
  - Adicionados botões de ação rápida nos cabeçalhos de preview do painel do operador para recarga remota imediata das saídas de projeção e retorno de palco.
- **Ajuste de Margem para Logotipo da Igreja na Tela Pública:**
  - Adicionadas configurações deslizantes de margem horizontal e margem vertical na aba "Marca da Igreja" das Configurações.
  - O logotipo sobreposto na tela pública (`/public`) e no preview do operador agora respeita o distanciamento exato em pixels configurado para os quatro cantos da tela.
- **Ícone Oficial no System Tray e Executável Nativo:**
  - O ícone do System Tray agora carrega o bitmap da marca oficial derivado de `open-presenter-app-icon.svg`, garantindo traçado nítido e proporções perfeitas na bandeja do sistema.
  - Adicionado suporte a `winresource` via `build.rs` no Windows para embutir o arquivo `.ico` e metadados oficiais diretamente no executável `open-presenter.exe`.
- **Modo Compacto e Otimização Visual dos Botões da Interface:**
  - Os botões da barra de navegação de slides (Apresentar, Anterior, Próximo e Parar), da barra de saídas e do cabeçalho rápido operam por padrão em modo compacto (somente ícones) para economizar espaço de tela útil.
  - O botão "Apresentar" agora adota variante sóbria estável em repouso e variante pulsante apenas quando a apresentação estiver transmitindo ao vivo.
  - A opção na aba "Aparência & Cores" das Configurações permite ativar os rótulos de texto (labels) a qualquer momento.

### Alterado
- **Limpeza do Cabeçalho da Barra Lateral da Setlist:**
  - Removido o badge numérico com a contagem de itens ("X itens") do cabeçalho da setlist para evitar poluição visual.
  - Removido o botão de apagar todos os itens da setlist com ícone de borracha (`Eraser`) do cabeçalho, evitando limpezas acidentais durante o culto (a gestão de itens permanece nos menus contextuais e ações específicas).
- **Exibição do Cronômetro no Cabeçalho Somente Quando em Execução:**
  - O widget de cronômetro no cabeçalho do painel do operador agora é renderizado exclusivamente quando o timer estiver em execução (`isTimerRunning`), eliminando poluição visual quando pausado ou zerado.
- **Bíblia: Apresentação Rápida via Duplo Clique e Menu de Contexto Completo:**
  - O duplo clique em qualquer versículo bíblico agora ativa a projeção efêmera (`quick_media`) diretamente nas telas pública e de retorno de palco, sem poluir nem adicionar o item à setlist ativa.
  - Adicionado menu de contexto com botão direito nos versículos bíblicos com opções para "Adicionar à Setlist (selecionados)", "Adicionar Capítulo Completo à Setlist", "Apresentar ao Vivo" e "Copiar Texto com Referência".
  - Removido o efeito pulsante (`animate-pulse`) do badge "Ao Vivo" no card de versículo, mantendo um design estável e sem distrações visuais.
- **Barra de Setlist: Destaque de Item ao Vivo com Borda Verde:**
  - Removido o indicador pulsante/piscante (`animate-ping`) do item ativo para eliminar distrações visuais na barra lateral de setlist.
  - O item em apresentação ao vivo agora é destacado com uma borda verde nítida (`border-emerald-500 ring-1 ring-emerald-500/50`), fundo sutil esmeralda e indicador lateral verde sólido.
- **Modo de Descanso no Monitor de Palco (/stage):**
  - O bloco do cronômetro agora é exibido exclusivamente quando o timer estiver em execução (`running`) ou em overtime, evitando poluição visual quando inativo.
  - Removidos os badges de "Modo de Descanso (Standby)" e texto de orientação do rodapé, deixando o relógio gigante e a data centralizados de forma ultra limpa e minimalista.
- **System Tray e Abertura do Navegador:**
  - O ícone do System Tray agora utiliza a versão oficial com fundo preto e traçado branco (`open-presenter-icon-dark-32.png`), integrando-se perfeitamente com temas escuros da barra de tarefas e menu bar.
  - O navegador agora abre automaticamente apenas uma única vez na inicialização da aplicação, eliminando a reabertura indesejada da aba do painel em interações com a bandeja do sistema. A reabertura sob demanda continua disponível a qualquer momento pelo menu nativo ("Abrir Painel de Controle").
- **Interface do Operador:**
  - Removidos os botões duplicados de alternância de sidebars (Setlist e Previews) do cabeçalho superior; o controle de recolher e expandir agora fica centralizado exclusivamente nos botões nativos dos cabeçalhos dos painéis e nos rails laterais colapsados.
  - Removido o subtítulo "Projeção para igrejas e eventos" do cabeçalho superior para deixar a barra de ferramentas mais limpa e compacta.

### Corrigido
- **Ícone e Transparência do System Tray (macOS Menu Bar e Bandeja do Sistema):**
  - Corrigido o visual do ícone da aplicação no System Tray, eliminando o bloco quadrado escuro e os cantos brancos opacos na barra de menus.
  - Implementado novo asset bitmap transparente da marca (`open-presenter-icon-tray-32.png` e `@2x` 64x64) com fundo 100% transparente e silhueta preenchida com botão play vazado em espaço negativo.
  - Ativado o modo template nativo no macOS (`with_icon_templated`), permitindo que o sistema operacional aplique automaticamente a cor apropriada (branca ou preta) e gerencie estados de seleção de acordo com a aparência do sistema (modo claro ou escuro).
- **Design da Referência Bíblica na Projeção Pública (/public) e Monitores de Retorno:**
  - Eliminada a duplicação de versão (ex.: "ARA ARA") na barra de referência bíblica através de sanitização automática de rótulo e metadado de versão.
  - Removido o emoji `📖` e a tipografia amarela estridente, adotando visual branco refinado com drop-shadow integrado ao tema da projeção.
  - A barra de referência bíblica agora fica ancorada elegantemente no rodapé da área de texto (`mt-auto`), com distribuição horizontal (`justify-between`) entre a referência (à esquerda) e a sigla da tradução (à direita).
- **Espremimento no Catálogo de Músicas com Prévia Aberta:**
  - Corrigido o espremimento e quebra dos cards de música quando o painel de visualização/preview de letra está aberto.
  - Implementado layout adaptativo mestre-detalhe: o catálogo de músicas à esquerda se ajusta em coluna única com largura estável (`w-80 sm:w-96`), botões protegidos contra quebra e destaque para a música ativa, enquanto o painel de prévia preenche fluentemente o espaço restante com slides em proporção 16:9.
- **Monitor de Palco (/stage):**
  - Corrigido erro de execução JavaScript no modo Standby (`ReferenceError`) provocado por identificadores incorretos de timer e overtime, eliminando a tela preta e restaurando a exibição do relógio e cronômetro gigantes.
- **Aplicação e Contenção de Margens na Projeção Pública:**
  - O container de projeção pública (`/public`) agora adota `box-sizing: border-box` e contenção fluida `w-full` (eliminando o limite rígido de `max-w-[96vw]`), garantindo que as margens superior, inferior e laterais sejam fielmente respeitadas sem vazamentos ou cortes de texto.
- **Separação de Papel de Parede da Setlist vs. Fundo das Letras:**
  - O papel de parede selecionado na setlist agora é mantido na tela pública durante os momentos de repouso (sem apresentação ativa).
  - Ao iniciar a projeção de uma música ou versículo bíblico, o projetor comuta automaticamente para o fundo padrão configurado para letras, restaurando o contraste visual do texto.
  - Ao encerrar a apresentação (Esc / Parar Projeção / Limpar), a tela pública retorna automaticamente ao papel de parede da setlist.

## [0.1.0] - 2026-10-29

### Adicionado

- **Sistema de Atualização Automática Completa (Auto-Updater Multiplataforma):**
  - Módulo backend [`crates/op-admin/src/updater.rs`] com verificação contínua e sob demanda de novas releases via API oficial do GitHub (`open-mission/openpresenter`).
  - Comparação semântica de versões (`semver`) garantindo que apenas releases estritamente mais recentes disparem alertas.
  - Mapeamento inteligente de assets de download conforme arquitetura e SO (`.zip` no Windows, `.tar.gz` no macOS e Linux).
  - Download em background com relatório de progresso percentual via endpoint `/api/updater/status` e `/api/updater/install`.
  - Substituição atômica e segura do executável (`std::env::current_exe()`), contornando locks de arquivo em execução no Windows via renomeação temporária `.old.exe` e mantendo permissões executáveis Unix (`0o755`).
  - 100% de preservação de dados: o banco SQLite (`open-presenter.db`), mídias e bíblias continuam intactos no diretório de dados do usuário.
  - Interface no Painel de Controle e no System Tray com changelog detalhado da nova versão e botão de atualização em 1 clique.
- **Executável Nativo Autocontido com System Tray (Windows, macOS e Linux):**
  - Distribuição do OpenPresenter como binário executável único, pronto para uso com duplo clique sem necessidade de instalação de Node.js, Bun ou ferramentas de terminal.
  - Ícone nativo na bandeja do sistema operacional (System Tray / Menu Bar) com menu de contexto rápido para abrir o Painel de Controle, a Tela Pública (Projetor), o Retorno de Palco (Stage), configurar a porta do servidor e encerrar o aplicativo com segurança.
  - Abertura automática do navegador padrão na tela do operador ao iniciar a aplicação.
  - Suporte à flag `--headless` e variável `OPENPRESENTER_HEADLESS=1` para execução em servidores sem interface gráfica ou contêineres.
- **Porta Padrão Segura (18080) e Configuração Interativa:**
  - Alteração da porta padrão do servidor para `18080`, eliminando conflitos frequentes com outros serviços web e ferramentas de desenvolvimento locais (`3000`, `8080`, `8000`).
  - Diálogo nativo interativo para alterar a porta do servidor diretamente pelo menu do System Tray, com persistência automática no banco SQLite (`app_settings.server_port`) e precedência sobre variável de ambiente `PORT`.
- **Assets de Frontend Embutidos no Binário (`rust-embed`):**
  - Incorporação completa da aplicação SPA Svelte compilada (`frontend/dist`) no interior do executável Rust em tempo de compilação, permitindo transporte do binário sem pastas adicionais.
  - Estratégia híbrida com fallback em tempo de desenvolvimento para recarga rápida do disco.
- **Automação de CI/CD e Publicação de Releases Multiplataforma (GitHub Actions):**
  - Workflow `.github/workflows/release.yml` com compilação automatizada em matriz para Windows x64 (`.zip`), macOS Apple Silicon e Intel (`.tar.gz`) e Linux x64 (`.tar.gz`).
  - Step final com `softprops/action-gh-release@v2` para publicação de release oficial anexando todos os arquivos de build gerados.
- **Comando no Command Palette e Atalhos de Teclado para Abrir Bíblia Sagrada:**
  - Novo comando rápido "Abrir Bíblia Sagrada" (`BookOpen`) nas ações do `CommandPalette` (⌘K).
  - Atalho global de teclado `⌘B` / `Ctrl+B` e tecla de função `F4` no painel administrativo (`AdminView`) para expandir o painel inferior e focar na aba de Bíblia instantaneamente.
- **Visualização dos Livros Bíblicos em Grade (Grid) no Modo de Siglas:**
  - Ao alternar para o modo de siglas canônicas (`bookViewMode === 'abbreviations'`), os livros da Bíblia são dispostos em formato de grade compacta (`grid-cols-3 sm:grid-cols-4`) com botões táteis e tooltips informativos, facilitando a escolha rápida sem rolagem vertical extensa.
- **Suporte a Versão Bíblica na Busca com Ativação Automática:**
  - O parser de referências bíblicas (`parseBibleReference` e `parse_bible_reference`) agora reconhece a sigla da versão ao final da passagem (ex: `Salmos 91 ARA`, `João 3:16 NVI`, `1 Co 13:4-7 arc`).
  - Digitar uma passagem com versão instalada ativa a versão correspondente na hora no seletor de versões e carrega os versículos da tradução informada. Digitar a sigla da versão isoladamente também ativa a versão imediatamente.
- **Busca de Versículos por Palavra Exata (Whole Word) com Input Group e Aspas:**
  - Botão toggle `[Ab]` integrado na barra de busca em formato de input group para alternar entre busca por substring (`LIKE '%amor%'`) e palavra inteira isolada (`matches_whole_word`).
  - Suporte automático a sintaxe de busca com aspas (ex: `"amor"`), garantindo que termos como "amor" não tragam falsos positivos como "amorreus" ou "desamor".
- **Coluna de Capítulos Ampliada e Grade Readequada:**
  - Aumento da largura padrão da segunda coluna de 140px para 180px no `BiblePanel`, com grade expandida (`grid-cols-4 sm:grid-cols-5`) e botões numéricos mais confortáveis para clique rápido em cultos ao vivo.
- **Ação Rápida de Limpeza de Itens da Setlist Ativa:**
  - Novo endpoint HTTP `POST /api/setlists/items/clear` para remover todos os itens (músicas, versículos, avisos e imagens) da setlist ativa com um único clique.
  - Finalização segura da apresentação caso um item removido estivesse em exibição ao vivo, sincronizando o novo estado via WebSocket.
  - Botão de ação rápida com ícone de borracha (`Eraser`) diretamente no cabeçalho do painel de Setlist no painel operacional (`AdminView`).
  - Opção "Limpar Itens da Setlist" no dropdown de gerenciamento de setlists, com confirmação prévia para evitar acionamentos acidentais.
- **Componente Dedicado de Preview Fiel da Projeção Pública (`PublicPreviewBox`):**
  - Espelhamento idêntico 16:9 da tela pública no painel operacional (`AdminView`), respeitando papel de parede (cores gradientes CSS ou imagens em modos `cover`, `contain`, `repeat`, `center`), margens proporcionais, modos de quebra (`word_wrap`), preenchimento (`fill_space`), logo da igreja com posicionamento e opacidade, blackout e clear text.
- **Configuração de Escurecimento Geral de Fundo e Placa de Leitura nos Textos:**
  - Opção `darken_background` (Padrão: desligado / `false`): película translúcida escura sobre todo o plano de fundo apenas quando houver slide ativo.
  - Opção `text_box_background` (Padrão: desligado / `false`): placa translúcida com cantos arredondados posicionada diretamente atrás do texto e versículos bíblicos para contraste seletivo sem escurecer a imagem inteira.
  - Controles e textos explicativos profissionais na aba "Tela Pública" das configurações.

### Alterado

- **Widget de Cronômetro & Palco Colapsável na Coluna Lateral de Saídas:**
  - O painel de controle de cronômetro e mensagens de palco (`TimerControlPanel`) no rodapé da coluna de saídas agora conta com opção de recolher/expandir com chevron animado, exibindo um cabeçalho compacto com relógio e tempo restante quando colapsado para maximizar a área de trabalho.
- **Barra de Busca da Setlist com Input Group e Filtros Retráteis:**
  - O campo de pesquisa da Setlist (`AdminView.svelte`) foi integrado a um botão toggle de filtros em formato de input group (`Filter`), mantendo as pílulas de categorias (Todos, Louvores, Bíblia, Avisos) recolhidas por padrão e reveladas apenas sob demanda.
- **Ajustes de Proporções e Tipografia no Preset Grid Moderno do Monitor de Palco (`/stage`):**
  - Equiparação da escala tipográfica do próximo slide ao slide atual (`text-4xl sm:text-5xl md:text-6xl lg:text-7xl font-black`), eliminando a diferença excessiva de tamanho de fonte.
  - Distribuição equilibrada da coluna lateral em repouso: 50% para Horário e 50% para Cronômetro.
  - Distribuição com aviso de palco ativo: 60% para o card de Aviso com tipografia gigante (`text-2xl sm:text-3xl md:text-4xl lg:text-5xl font-black`), 20% para Horário e 20% para Cronômetro.
  - Atualização do componente `StagePreviewBox` para refletir fielmente as mesmas proporções de 50%/50% e 60%/20%/20%.

- **Ampliação da Referência Bíblica na Projeção Pública:**
  - Aumento significativo da escala tipográfica das referências bíblicas na tela pública (`PublicView.svelte`) e no preview operacional (de `text-sm` para `text-2xl sm:text-3xl md:text-4xl lg:text-5xl font-black`), com badge da versão bíblica em alto contraste para legibilidade nítida à distância em telões e projetores de alta resolução.
- **Remoção do Backdrop Escuro Fixo Padrão na Tela Pública:**
  - O papel de parede agora mantém sua luminosidade e cores originais por padrão, ativando escurecimento somente se explicitamente habilitado nas preferências pelo operador.
- **Preview Dinâmico do Stage nas Configurações:**
  - Integração do componente real `StagePreviewBox` na área de simulação de retorno do modal de configurações, refletindo instantaneamente as alterações de presets, cores e sliders de proporções (atual, próximo, rodapé) em tempo real.

- **Módulo Completo de Bíblias Sagradas (SQLite) e Projeção de Escrituras:**
  - Suporte nativo a versões da Bíblia Sagrada em formato SQLite (`.sqlite`, ex: Almeida Revista e Atualizada - ARA, NVI, ARC, NVT), com armazenamento e cópia automática para `<data_dir>/bibles/`.
  - Migração de schema v7 (`0007_bibles.sql`) adicionando tabela `bibles` com rastreamento de versões, abreviações canônicas e definição de versão padrão.
  - Leitor de SQLite otimizado (`BibleReader`) com criação automática de índices (`idx_verse_book_chap`), validação de integridade e consultas de livros, capítulos, versículos e busca textual.
  - Aba de configurações "Bíblias Sagradas" em `SettingsModal` para importação de arquivos `.sqlite`, importação por caminho local, definição de versão padrão, exclusão e edição/renomeação de nomes e siglas canônicas.
  - Nova aba "Bíblia" no painel inferior (`BottomPanel` / `BiblePanel`) com layout de três colunas redimensionáveis:
    - Coluna 1: Livros da Bíblia (com filtro Antigo/Novo Testamento, busca rápida e alternância entre nomes completos e abreviações canônicas).
    - Coluna 2: Lista de capítulos do livro selecionado.
    - Coluna 3: Grade de slides de versículos em 2 colunas com tipografia clara, identificação visual e indicação de status Ao Vivo.
  - Interação e navegação ao vivo de versículos:
    - Duplo clique em qualquer versículo projeta instantaneamente o texto na tela pública e no monitor de palco (`quickPresentMedia`).
    - Navegação com setas do teclado (`ArrowLeft` e `ArrowRight`) para avançar ou recuar versículos consecutivamente.
    - Duplo clique em outro slide navega automaticamente a projeção para o novo versículo.
  - Seleção de múltiplos versículos com `Shift + Clique` para adição de versículos individuais ou intervalos inteiros à setlist ativa com contexto/ação dedicada.
  - Parser inteligente de referências bíblicas em português (`parseBibleReference` e `parse_bible_reference`):
    - Reconhecimento automático de formatos variados: `joao 3.16`, `joão 3:16`, `jo 3 16`, `1 co 13:4-7`, `Salmos 91`, `sl 91`.
    - Suporte a disambiguação canônica refinada (ex: `Jó` vs `João`).
    - Quando apenas livro e capítulo são informados (ex: `Salmos 91`), o texto abre focando diretamente no verso 1.
    - Integração no `CommandPalette` (⌘K): digitação de passagem bíblica exibe card dedicado de ação imediata; pressionar `Enter` navega até a passagem e `Shift + Enter` projeta o versículo instantaneamente ao vivo na tela.
  - Suporte aprimorado no Monitor de Palco (`/stage`) e no telão público (`/public`):
    - Emblema/badge em destaque para escrituras bíblicas (`📖 {livro} {cap}:{verso} ({versão})`) no slide atual e prévia clara do próximo versículo.
    - Metadados e referência bíblica destacados na projeção pública.

### Removido

- **Botões Redundantes "Abrir Janela" nos Previews da Barra Lateral:**
  - Remoção dos botões "Abrir Janela do Public" e "Abrir Janela do Stage" que ficavam abaixo das caixas de preview 16:9 na barra lateral de saídas (`AdminView.svelte`), mantendo a abertura de telas e janelas centralizada na barra superior do operador (header) e no modal de conexões/QR Code.

### Corrigido
- **Monitor de Palco (/stage):**
  - Corrigido erro de execução JavaScript no modo Standby (`ReferenceError`) provocado por identificadores incorretos de timer e overtime, eliminando a tela preta e restaurando a exibição do relógio e cronômetro gigantes.

- **Sincronização Reativa Automática das Versões da Bíblia ao Fechar Configurações:**
  - Criação da store reativa `biblesStore` e do utilitário `refreshBibles()`, garantindo que importações, renomeações, exclusões e alterações de versão padrão feitas no modal de configurações atualizem imediatamente o seletor do painel de Bíblias sem necessidade de recarregar a página.
- **Suporte a Upload de Arquivos SQLite Grandes de Bíblias (Body Limit no Axum):**
  - Configuração de `DefaultBodyLimit::max(128MB)` nas rotas HTTP do backend Axum, eliminando o erro `Failed to buffer the request body: length limit exceeded` ao importar bancos SQLite de Bíblias (geralmente entre 3MB e 10MB) via upload de arquivo no navegador.
- **Correção da Simulação Gráfica dos Presets do Monitor de Palco nas Configurações:**
  - A amostra interativa de distribuição de espaço em `SettingsModal` agora reflete fielmente o layout do preset ativo selecionado (`split-50-50`, `modern-grid`, `video-focus` e `horizontal-stack`).
  - Aplicação visual das proporções configuradas (atual, próximo, rodapé) e das cores de borda e texto em tempo real na prévia do modal.

- **Compartilhamento de Saídas com QR Code e URLs de Rede Local:**
  - Novo modal `ShareOutputsModal` acessível diretamente pelo cabeçalho do operador via botão "QR Code".
  - Geração dinâmica de QR Code escaneável com o IP da máquina na rede local para conexão imediata de smartphones e tablets de músicos, pregadores e equipe técnica.
  - Abas dedicadas para o Monitor de Palco (`/stage`) e Projeção Pública (`/public`), com botão de cópia de link e abertura no navegador.
  - Novo endpoint `GET /api/system/network-info` no backend Rust com descoberta automática de IP local via sockets de rota.
- **Ajustes de Projeção de Imagem (Edge-to-Edge e Encaixe Customizável):**
  - Opção para ignorar margens de texto para imagens e vídeos (`ignore_margins_for_media`), permitindo projeção 16:9 de ponta a ponta sem bordas pretas adicionais.
  - Seletor de modo de encaixe de imagens (`contain`, `cover`, `fill`, `center`) configurável nas preferências globais e em barra de ferramentas rápida na aba de imagens.
- **Apresentação Rápida de Mídias Avulsas e Modal de Prévia:**
  - Botão "Apresentar" na galeria projeta a imagem instantaneamente ao vivo (`POST /api/presentation/quick-media`) sem poluir a setlist salva do culto.
  - Novo modal `ImagePreviewModal` com botão de visualização (`Eye`), exibindo a imagem em alta resolução, cálculo automático de resolução e proporção (16:9, 4:3, etc.), dados de origem e ações rápidas.
  - Botão dedicado `+ Setlist` para inclusão intencional de imagens no repertório.
- **Reprodução Fiel de Mídia e Tipografia Gigante no Monitor de Palco (`/stage`):**
  - O palco agora renderiza a imagem propriamente dita (`<img>`), eliminando a exibição incorreta do caminho de arquivo em texto puro.
  - Exibição de miniatura gráfica para o próximo slide caso também seja uma imagem.
  - Aumento expressivo das escalas tipográficas dos slides (atual e próximo) e redução de paddings no preset vertical (`modern-grid`) e demais layouts para visibilidade nítida a longa distância (10 a 20 metros).
- **Preview Fidedigno do Stage no Painel Administrativo:**
  - Novo componente `StagePreviewBox` que reproduz fielmente na barra lateral do operador o preset ativo, cores de texto e borda, proporções configuradas, relógio, contagem do timer e mensagens de palco.
- **Controle Preciso de Parada do Timer em 00:00:**
  - O cronômetro regressivo agora para automaticamente ao atingir zero (`running = false; remaining_seconds = 0`), evitando contagem negativa não solicitada.
  - Opção `allow_overtime` para permitir overtime contínuo sob demanda do operador.
- **Widget de Cronômetro Persistente no Header do Operador:**
  - Mostrador digital integrado ao cabeçalho principal do painel administrativo (`AdminView`), exibindo a contagem regressiva em tempo real com tipografia tabular mono.
  - Indicadores visuais de status (ativo em cor primária, alerta em amarelo nos 60s finais e contagem negativa em vermelho pulsante durante overtime).
  - Ações rápidas de Play/Pause e Reset (`RotateCcw`) diretamente no header, permitindo controle imediato do tempo mesmo com o painel lateral de previews recolhido.
- **Distribuição Dinâmica de Espaço no Monitor de Palco (`Stage Display`):**
  - Configuração de proporções percentuais entre o Slide Atual, Próximo Slide e Rodapé de Tempo/Relógio na aba de Configurações de Stage.
  - Prévia gráfica interativa com simulação da distribuição de tela e botão "Restaurar Proporções" (padrão 60% atual / 30% próximo / 10% rodapé).
  - Aplicação responsiva das proporções personalizadas nos 4 presets de layout do palco (`split-50-50`, `modern-grid`, `video-focus` e `horizontal-stack`).

### Modificado

- **Estabilização do Modal de Configurações e Salvamento Centralizado:**
  - Resolução do problema onde alterações na aba de Tela Pública ou outras opções causavam o reset automático da aba de navegação.
  - Leitura segura em snapshot das stores no momento de abertura do modal e adição de botão explícito "Salvar Alterações" no rodapé com feedback visual de confirmação.

- **Timer Global Sincronizado, Avisos de Palco e Overtime ProPresenter:**
  - Motor de cronômetro e timer regressivo executando em background no backend Rust via task Tokio assíncrona, com broadcast de ticks de 1s via WebSocket para todas as conexões (Admin, Public, Stage).
  - Alerta visual no último minuto (< 60s) e contagem negativa contínua em Overtime (`-01:30`, `-02:30`) em vermelho pulsante quando o tempo expira.
  - Painel de controle integrado na barra lateral direita do operador (`TimerControlPanel`), com mostrador digital, controles de Play/Pause/Reset/Stop, presets rápidos (`5m`, `10m`, `15m`, `+1m`, `+5m`) e campo para envio de mensagens e alertas de palco (`stage_message`).
- **Layouts e Presets do Monitor de Palco (`/stage`) com Cores Customizáveis:**
  - Quatro presets estruturais configuráveis:
    - `split-50-50` (Divisão Equilibrada): Caixas de slide atual e próximo lado a lado com etiquetas em destaque e rodapé de tempo.
    - `modern-grid` (Grid Moderno Pro): Slide atual em destaque no topo, próximo abaixo e coluna lateral para aviso de palco, relógio de parede e timer regressivo proeminente.
    - `video-focus` (Foco em Projeção): Centro expandido para leitura e barra inferior compacta de contadores.
    - `horizontal-stack` (Faixas Horizontais): Header superior com relógio/timer, centro em tipografia máxima e próximo slide em faixa na base.
  - Personalização de cores com seletores para slide atual (texto e borda), próximo slide (texto e borda), relógio e timer.
- **Configurações da Projeção Pública (`/public`):**
  - Opção para maximizar a escala tipográfica das letras na tela pública (`fill_space`).
  - Opção para controle de quebra de linhas longas (`word_wrap`), permitindo manter cada verso em linha única sem quebra (`whitespace-nowrap`).
  - Controle de exibição de metadados (`show_metadata`: nome do louvor e cantor/compositor).
  - Edição de margens personalizadas do slide público (topo, base e laterais) com prévia gráfica de safe area no modal de configurações.
- **Identidade Visual e Marca da Igreja (`Church Brand`):**
  - Upload e armazenamento local no servidor dos logotipos da igreja (`logo_primary`, `logo_dark`, `logo_light`, `logo_full`) servidos em `/media/church_brand/`.
  - Sobreposição de logotipo configurável no slide público com suporte a 4 cantos (`top-left`, `top-right`, `bottom-left`, `bottom-right`), escala de tamanho e opacidade.
- **Persistência de Preferências com Nova Tabela de Configurações:**
  - Migração `0006_app_settings.sql` (schema v6) com métodos `get_setting`, `set_setting` e `list_settings` no SQLite para salvar opções de exibição, marca e stage de forma persistente.
- **Favicon Oficial do Aplicativo:**
  - Vinculação do ícone minimalista oficial do OpenPresenter como favicon SVG e apple-touch-icon no `index.html`.

- **Cancelamento Completo de Apresentação e Limpeza de "Ao Vivo":**
  - Novo comando `StopPresentation` via WebSocket e endpoint `POST /api/presentation/stop`.
  - Pressionar a tecla `Esc` ou clicar em "Parar" desativa instantaneamente a apresentação ao vivo, zerando `active_media_id` e `active_slide_index`.
  - Remoção imediata do badge pulsante "AO VIVO" nos slides e limpeza de projeção de imagens e textos nas saídas públicas e nos previews de tela do operador.
- **Tree Navigation Vertical e Breadcrumbs nas Abas de Mídia:**
  - Coluna lateral de navegação em árvore vertical para a aba de Imagens (Todas, Pasta do App, e Pastas Mapeadas expansíveis) e para a aba de Fundos.
  - Barra de Breadcrumbs dinâmica no topo do painel inferior para navegação hierárquica e retorno em um clique.
- **Aba de Fundos com Gradientes, Mesh e Animações CSS:**
  - Nova aba "Fundos & Gradientes" no painel inferior com biblioteca visual para projeção em cultos e eventos: Gradientes Lineares escuros, Mesh Gradients multicamadas e Animações CSS suaves (`@keyframes` de aurora boreal, nebulosa e fluxo cósmico).
  - Aplicação instantânea ao vivo no projetor (`/public`) com 1 clique (mesmo sem apresentação ativa ou durante slides) via endpoint `POST /api/presentation/wallpaper` e WebSocket.
  - Modal seletor visual `BackgroundSelectorModal` integrado também ao modal de edição de Setlist (`SetlistModal`).
- **Sheet de Letras de Música Ampliado em 2 Colunas:**
  - Abertura direta do Sheet ao clicar em qualquer parte do cartão da música no catálogo.
  - Largura expandida do Sheet lateral e exibição dos slides formatados em grade de 2 colunas no aspecto 16:9.
- **Seletor Gráfico Nativo de Pastas (File Picker):**
  - Diálogo gráfico nativo do sistema operacional (`osascript` no macOS com fallback web via `input[webkitdirectory]`) para seleção direta de diretórios de mídia em Configurações.
  - Endpoint `POST /api/system/pick-folder` no backend Rust para integração com o Finder.
- **Exibição e Abertura do Diretório de Dados do Sistema:**
  - Card em destaque na aba "Arquivos e Pastas" exibindo o caminho absoluto da pasta raiz de dados do app (`data_dir`), com botões para "Copiar Caminho" e "Abrir no Finder".
  - Endpoint `POST /api/system/open-path` para revelação direta de diretórios e arquivos no gerenciador do sistema operacional.
- **Inserção de Imagens e Pastas de Imagens na Setlist:**
  - Novo modal `ImageSelectorModal` acessível pelo menu suspenso `+` e menu de contexto da Setlist.
  - Suporte à seleção múltipla de imagens avulsas ou de uma pasta inteira (interna ou mapeada), criando apresentações ordenadas de slides visuais.
- **Ações Rápidas de Apresentação em Imagens:**
  - Botão visível de "Apresentar" (Play) e "+ Setlist" em cada miniatura da galeria do painel inferior de mídia, além do suporte a duplo clique.
- **Sheet Lateral de Visualização de Letras de Música:**
  - Gaveta lateral (Sheet) deslizante na aba de Músicas do painel de mídia para conferência rápida e leitura da letra completa estruturada por seções musicais, com ações de projetar ao vivo ou adicionar à setlist.
- **Atalhos Dedicados Livres de Conflito:**
  - Atalhos globais sem colisão com partes musicais: `.` / `Alt+B` / `F1` para Blackout, `,` / `Alt+C` / `F2` para Limpar Texto, e `/` / `Alt+W` / `F3` para Papel de Parede.
  - Novo botão de ação rápida "Fundo" (Papel de Parede) na barra de controle de saídas.

### Modificado

- **Aplicação Completa de Temas e Cores Shadcn UI:**
  - Mapeamento explícito no `@theme` do Tailwind v4 de tokens semânticos (`--color-background`, `--color-primary`, `--color-border`, etc.) apontando para as variáveis do `:root`.
  - Padrão do sistema configurado como `neutral` com suporte fiel aos modos escuro e claro.
  - Componentes `Button` e `Badge` atualizados para renderizar as variáveis do tema e destaque ativas.
- **Layout e Responsividade do Modal de Configurações:**
  - Largura expandida para `max-w-4xl xl:max-w-5xl`, prevenindo colisão de textos com badges e aplicando truncamento e quebra de linha segura em caminhos longos de diretórios.

## [0.7.0] - 2026-10-29

### Adicionado

- **Cores e Temas no Padrão Shadcn UI:**
  - Configuração independente de **Base Color** (Neutral, Stone, Zinc, Mauve, Olive, Mist, Taupe) para tonalidade de fundo, cartões, bordas e textos neutros.
  - Configuração de **Theme / Accent Color** (Neutral, Amber, Blue, Cyan, Emerald, Fuchsia, Green, Indigo, Lime, Orange, Pink, Purple, Rose, Violet, Yellow) para destaques operacionais, botões primários e anéis de foco.
  - Injeção dinâmica de variáveis CSS no `:root` com persistência em `localStorage`.
- **Sidebars Colapsáveis (Setlist e Previews):**
  - Possibilidade de recolher a barra lateral da Setlist (esquerda) e o painel de Previews do Public/Stage (direita) com botões dedicados no cabeçalho e nas próprias barras laterais.
  - Modos rail estreito colapsado com rótulos verticais e botões de restauração em um único clique, liberando largura total para a grade central de slides.
- **Reorganização de Itens por Arrastar e Soltar (Drag and Drop):**
  - Reordenação intuitiva de itens na Setlist arrastando os manipuladores `GripVertical`.
  - Indicadores visuais de drop zone e sincronização automática via WebSocket e persistência no SQLite.
- **Editor Unificado para Músicas e Textos Livres / Avisos:**
  - Layout modal ocupando 95% da tela com editor de texto à esquerda e prévia 16:9 de slides à direita.
  - Criação rápida de apresentações de avisos, anúncios ou orações sem necessidade de metadados musicais.
- **Suporte a Markdown Typeset e Alinhamento nos Slides:**
  - Barra de ferramentas typeset com formatação de **negrito** (`**`), *itálico* (`*`), <u>sublinhado</u> (`<u>` / `__`) e 🟨 **realce/highlight** (`==` / `<mark>`).
  - Alinhamento horizontal (Esquerda, Centro, Direita, Justificado) e vertical (Topo, Centro, Base) dos slides.
  - Renderização consistente da formatação na tela operacional, na tela pública e no retorno de palco.
- **Painel Inferior Colapsável e Redimensionável (Bottom Panel):**
  - Aba "Músicas": catálogo completo do banco com busca instantânea e ações de apresentação imediata ou adição à setlist.
  - Aba "Imagens": galeria de mídias com visualização em grade, upload para a pasta interna do app e projeção direta.
  - Borda superior redimensionável por arrasto, botão de recolher em barra discreta de ~36px e botão de maximização em 100%.
- **Aba "Arquivos e Pastas" nas Configurações:**
  - Exibição transparente das pastas do sistema do app (`data_dir`, banco de dados, `media/images`, `media/videos`, `media/wallpapers`, `fonts`).
  - Mapeamento de pastas externas de imagens do usuário no disco sem duplicação de arquivos (zero-copy), servidas com segurança pela API REST.
  - Nova tabela SQLite `media_folders` (migração `0005_media_folders.sql`) com schema versão 5.

### Adicionado

- **Menus de Contexto na Setlist:**
  - Clique direito em itens da setlist com ações de Fixar no topo, Editar (música, seção ou texto), Renomear e Remover da Setlist (com interrupção automática da projeção se o item estiver ao vivo).
  - Clique direito em área vazia da sidebar Setlist para adicionar rapidamente Música, Seção ou Texto Livre / Aviso.
  - Menu suspenso integrado no botão `+` do cabeçalho da Setlist para criação rápida de Música, Seção e Texto Livre.
- **Múltiplas Setlists:**
  - Nova migração `0004_setlists.sql` no SQLite com tabela `setlists` para persistência de múltiplas programações com Título, Descrição, Papel de Parede, Modo de Ajuste e itens ordenados.
  - Seletor de Setlist com menu dropdown no topo da barra lateral para alternar cultos/eventos, criar novas programações ou gerenciar a atual.
  - Modal de gerenciamento de Setlist (`SetlistModal`) com seleção de wallpapers e upload local.
- **Papel de Parede da Projeção e Modos de Ajuste:**
  - Projeção do papel de parede da setlist ativa na tela pública (`/public`) quando em repouso ou em modo `cleartext`.
  - Suporte a 4 modos de ajuste: Preencher (`cover`), Ajustar (`contain`), Centralizar (`center`) e Repetir (`repeat`).
  - Configuração do modo padrão de ajuste na aba de Telas e Saídas do painel de Configurações.
- **Armazenamento de Mídias em Pasta do Sistema:**
  - Subpasta `<data_dir>/media/wallpapers/` criada e gerenciada diretamente no sistema de arquivos, incluindo papéis de parede padrão na inicialização.
  - Endpoints REST para listagem de papéis de parede (`/api/media/wallpapers`), upload (`/api/media/upload`) e entrega estática (`/api/media/files/*`).
- **Correção Visual do Header:**
  - Eliminação da duplicação do logotipo no cabeçalho e exibição do ícone oficial em proporção nítida acompanhado de tipografia elegante.
- **Cores Neutras do Shadcn-UI:**
  - Adoção da paleta Neutra (`neutral`) como padrão do sistema.
  - Suporte à customização de famílias neutras (Neutral, Zinc, Slate, Stone, Gray) na aba de Aparência das Configurações.


## [0.5.0] - 2026-10-29

### Adicionado

- **Controle de Apresentação e Foco de Slides:**
  - O clique simples em um slide no painel central agora seleciona e foca o slide sem colocá-lo imediatamente no ar (prevenindo disparos acidentais ao vivo).
  - Adicionado botão dedicado **Apresentar (Enter)** com ícone Play e suporte a duplo clique no slide.
  - Tecla `Enter` no slide focado dispara a projeção imediatamente.
  - Tecla `Escape` (`Esc`) encerra a apresentação imediatamente e oculta o texto projetado (`cleartext`).
  - Navegação contínua por teclado (`←`, `→` ou `Espaço`) respeitando o estado ao vivo da projeção.
- **Atalhos Rápidos de Seções e Buffer Numérico:**
  - Atalhos de letras individuais para saltar instantaneamente entre partes da música: `V` para Verso, `R` para Refrão, `P` para Ponte, `I` para Intro, `F` para Final, etc.
  - Ao pressionar a letra repetidamente, a navegação cicla sequencialmente entre todos os slides daquela seção (ex: Verso 1 → Verso 2 → Verso 3 → Verso 1).
  - Buffer numérico com feedback visual flutuante (HUD): digitar o número do slide (ex: `2`) e pressionar `Enter` projeta diretamente o slide ordinal indicado.
- **Painel de Configurações com Abas Verticais (`SettingsModal`):**
  - Modal de configurações com navegação vertical lateral, inspirado no padrão macOS e ProPresenter.
  - **Aparência:** alternância em tempo real entre temas Sistema, Escuro (Dark) e Claro (Light), com persistência local.
  - **Partes e Cores:** personalização completa das seções de música, com customização do nome, atalho de teclado e paleta de cores (Esmeralda, Azul, Âmbar, Ciano, Teal, Roxo, Rosa, Índigo) com reflexo imediato nos cartões da grade central.
  - **Telas e Saídas:** monitoramento de status e atalhos diretos para abrir as janelas Public e Stage.
  - **Atalhos Rápidos:** guia interativo e documentado de atalhos de teclado do operador.
  - **Sobre o App:** informações de versão, arquitetura e licença do OpenPresenter.
- **Identidade Visual Oficial:**
  - Aplicação dos logotipos e ícones oficiais vetoriais (`open-presenter-app-icon.svg`, `open-presenter-wordmark-dark.svg`, `favicon.svg`) no cabeçalho do painel do operador, na tela de projeção pública (`/public`) e na tela de retorno (`/stage`).


## [0.4.0] - 2026-10-28

### Adicionado

- **Command Palette Global (`⌘K` / `Ctrl+K`):**
  - Acessível via atalho global de teclado, clique na barra de busca superior ou no botão `+` da Setlist.
  - Busca instantânea em tempo real no banco de dados local com **SQLite FTS5** (`unicode61 remove_diacritics 2`) pesquisando simultaneamente por título e letra completa, com geração de snippets contextualizados.
  - Ação rápida para adicionar qualquer música encontrada diretamente à Setlist ativa com o atalho `Shift + Enter` ou botão dedicado, disparando sincronização WebSocket em tempo real.
  - Ações rápidas de criação manual e busca na web integradas na mesma paleta.
- **Busca de Músicas Online (Holyrics e Vagalume):**
  - Módulo `online_lyrics` em Rust com suporte nativo aos provedores Holyrics e Vagalume.
  - Implementação de handshake, token HMAC-SHA512 + MD5 e descompressão gzip (`.txt.gz`) para o CDN do Holyrics.
  - Importação de letras da internet diretamente para o formulário de cadastro com metadados pré-preenchidos (Título, Artista, Tom, BPM e Compositor).
- **Modal de Cadastro e Edição de Músicas:**
  - Interface ampla ocupando 95% da tela (`95vw x 95vh`) com layout dividido em dois painéis.
  - **Painel esquerdo:** formulário de metadados completos e editor de texto da letra com suporte à sintaxe padrão do Holyrics (`## Verso 1`, `## Refrão`, `## Ponte`, quebra de slides por linha em branco) e botões rápidos para inserção de partes.
  - **Painel direito:** visualização em tempo real dos slides gerados como cartões 16:9 (`aspect-video`), com tags de seções coloridas inspiradas no ProPresenter e numeração sequencial.
  - Opção para adicionar à Setlist automaticamente ao salvar.
- **Renomeação da barra lateral para Setlist:**
  - Painel lateral renomeado de "Biblioteca de Mídias" para "Setlist".
  - Botão `+` no cabeçalho da Setlist para abertura rápida da paleta de comandos.
- **Migração do Banco de Dados v3:**
  - Migração `0003_songs_fts.sql` criando as tabelas relacionais `songs`, `song_sections`, `song_lyrics` e a tabela virtual `songs_fts` via SQLite FTS5.
  - Funções de repositório `save_song`, `get_song`, `search_songs` e `delete_song` com suporte a busca fonética/sem acentos e fallback resiliente.

## [0.3.0] - 2026-10-28

### Adicionado

- **Arquitetura Web completa:** transição para backend em Rust + Axum e frontend em Svelte 5 + TypeScript + Vite.
- **Painel do Operador (Admin) via navegador:**
  - Layout de 3 colunas inspirado em ProPresenter e Holyrics.
  - **Sidebar de mídias:** catálogo de itens de mídia (louvores, textos bíblicos, avisos) com busca, filtros por categoria e itens no estilo shadcn-svelte (`MediaItemRow`).
  - **Painel central:** grade de slides da mídia selecionada com proporção 16:9, numeração de estrofes/versos, indicador visual de slide ao vivo e navegação rápida por teclado (`←`, `→`, `Espaço`).
  - **Painel de saídas e preview:** previews do **Public** e do **Stage** com aspect ratio 16:9 estrito, botões de ação para abrir as telas dedicadas em novas janelas do navegador e controles rápidos de projeção (**Ao Vivo**, **Blackout (F1)**, **Limpar Texto (F2)**).
- **Tela de Projeção Pública (`/public`):**
  - Rota dedicada e limpa para projetores e captura em OBS, com proporção 16:9, fundo escuro, tipografia de alto contraste e suporte a tela cheia nativa (`F`).
  - Atualização em tempo real via WebSocket a partir dos disparos do operador.
- **Tela de Retorno de Palco (`/stage`):**
  - Rota dedicada para monitor de retorno com relógio digital em tempo real (HH:MM:SS), data por extenso em português, slide atual destacado e pré-visualização do próximo slide a ser cantado/lido.
- **Backend Rust + Axum (`op-admin`):**
  - Servidor HTTP com rotas REST (`/api/status`, `/api/media`, `/api/presentation/live`, etc.).
  - Servidor WebSocket bidirecional em `/ws` com sincronização inicial e broadcast de eventos em tempo real (`tokio::sync::broadcast`).
  - Estado global em memória (`AppState`) thread-safe.
  - Serviço de entrega de estáticos compilados do frontend (`frontend/dist`) com fallback SPA.
- **Limpeza do projeto:** remoção definitiva dos arquivos de UI desktop legados (Slint, componentes vendorizados e scripts de build).

## [0.2.0] - 2026-10-28

### Adicionado

- Saídas **Public** e **Stage** como janelas independentes, com placeholders de marca; o Stage inclui relógio e data por extenso.
- Janela de **Configurações** independente, com a aba **Saídas**.
- Ativação, escolha de monitor e escolha de modo de exibição por saída, com aplicação imediata.
- Restauração das saídas habilitadas na inicialização, cada uma no monitor salvo.
- Migração v2 com a tabela `output_config` e as operações `load_outputs`/`save_output`.
- Estados degradados para banco indisponível, falha ao salvar e falha ao abrir saídas.

## [0.1.0] - 2026-10-28

### Adicionado

- Workspace Rust com `op-core`, `op-db` e `op-admin`.
- Banco SQLite com PRAGMAs WAL, integridade referencial e migrações numeradas.
- Registro de metadados da aplicação e controle de primeira e última execução em `app_meta`.
