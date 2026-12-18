<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/open-presenter-wordmark-dark.svg" />
    <img src="docs/brand/open-presenter-wordmark.svg" alt="OpenPresenter" width="400" />
  </picture>
</p>

<p align="center">
  Software open source para projeção em igrejas e eventos.<br />
  Setlists, louvores, fundos visuais, monitor de palco com 4 presets, timer com overtime e multi-tela via web — 100% offline e local.
</p>

<p align="center">
  <a href="https://github.com/open-mission/openpresenter/releases">
    <img src="https://img.shields.io/badge/release-v0.6.7-blue?style=flat-square" alt="Versão v0.6.7" />
  </a>
  <a href="https://github.com/open-mission/openpresenter/blob/main/LICENSE">
    <img src="https://img.shields.io/badge/license-GPL--3.0-green?style=flat-square" alt="Licença GPL-3.0" />
  </a>
  <img src="https://img.shields.io/badge/Rust-2024%20(1.95+)-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/Axum-v0.8-black?style=flat-square" alt="Axum v0.8" />
  <img src="https://img.shields.io/badge/Svelte-v5-FF3E00?style=flat-square&logo=svelte&logoColor=white" alt="Svelte 5" />
  <img src="https://img.shields.io/badge/Tailwind-v4-06B6D4?style=flat-square&logo=tailwindcss&logoColor=white" alt="Tailwind CSS v4" />
  <img src="https://img.shields.io/badge/SQLite-FTS5-003B57?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite FTS5" />
</p>

<p align="center">
  <img src="docs/screenshots/main.png" alt="Painel do Operador do OpenPresenter com Setlist, Catálogo de Louvores, Previews de Tela e Timer de Palco" width="100%" />
</p>

## Por que OpenPresenter?

O **OpenPresenter** foi construído para quem opera projeção em igrejas e eventos ao vivo. Desenvolvido com foco em estabilidade incondicional, latência zero e interface refinada:

- **100% Offline e Local.** Servidor Axum em Rust com banco de dados SQLite local (WAL mode); funciona perfeitamente sem qualquer conexão de internet durante os cultos.
- **Multi-tela via Navegador.** Projeção pública (`/public`) e retorno de palco (`/stage`) acessíveis diretamente por qualquer navegador ou captura de tela no OBS Studio.
- **Fluxo do Operador Pro.** Disparo desacoplado (selecione sem projetar, apresente com `Enter`, pare com `Esc`), atalhos diretos para refrão (`R`), verso (`V`), ponte (`P`) e números ordinais, blackout instantâneo (`.`), limpar texto (`,`) e papel de parede (`/`).
- **Retorno de Palco Avançado.** 4 presets visuais (Split 50/50, Modern Grid, Video Focus e Horizontal Stack), relógio de parede e timer regressivo com alerta no último minuto e modo Overtime ProPresenter em vermelho pulsante.
- **Identidade da Igreja.** Sobreposição configurável da logomarca oficial da sua igreja nos 4 cantos da projeção pública, com ajuste de opacidade e tamanho.
- **Zero-Copy Media.** Mapeie pastas de imagens e vídeos existentes no seu computador através de diálogo nativo do sistema operacional sem duplicar arquivos no disco.

---

## Principais Recursos

### Culto e Setlists

- Criação e gerenciamento de múltiplas Setlists com título e descrição.
- Adição de Louvores, Textos Rápidos, Imagens Avulsas ou Pastas Inteiras de Imagens.
- Reordenação intuitiva de itens por arrastar e soltar (drag & drop).
- Menu de contexto completo: Renomear, Duplicar, Fixar no topo e Remover.
- Definição de papel de parede padrão por setlist, com modos Preencher, Ajustar, Centralizar ou Mosaico.

### Músicas, Letras e Editor Formatado

- Segmentação inteligente de versos no padrão Holyrics (`## Refrão`, `## Verso 1`, etc.).
- Editor de músicas e apresentações rápidas de texto com suporte a formatação rica (negrito, itálico, sublinhado e destaque) e alinhamento horizontal e vertical.
- Busca instantânea no catálogo com SQLite FTS5 (busca full-text sem acentos por título e trechos de versos).
- Gaveta lateral (Sheet) deslizante com visualização da letra completa em 2 colunas antes de projetar.

### Monitor de Retorno do Palco (`/stage`)

Painel completo para cantores, músicos e pregador, com 4 presets configuráveis:

1. **Divisão Equilibrada (50/50):** Caixas de slide atual e próximo lado a lado com molduras estilizadas, etiquetas de seção e rodapé de tempo.
2. **Grid Moderno Pro:** Slide atual em destaque no topo, próximo abaixo e coluna lateral para aviso da equipe técnica, relógio de parede e timer grande.
3. **Foco em Vídeo / Multimídia:** Área ampla central de leitura para projeção e barra inferior minimalista com contadores.
4. **Faixas Horizontais:** Barra superior com relógio/timer, centro em tipografia máxima e próximo slide na base.

Personalização completa de cores para texto do slide atual, próximo slide, bordas, relógio e timer.

<p align="center">
  <img src="docs/screenshots/stage.png" alt="Monitor de Retorno de Palco do OpenPresenter" width="100%" />
</p>

### Tela Pública e Margens de Projeção (`/public`)

- **Preencher Máximo de Espaço:** Amplia a escala tipográfica das letras até o limite da tela para máxima legibilidade no auditório.
- **Controle de Quebra de Linha:** Opção para preservar versos inteiros na mesma linha sem quebra forçada.
- **Metadados do Louvor:** Exibição discreta do título e cantor/compositor no rodapé.
- **Margens de Segurança (Safe Area):** Ajuste fino de margem superior, inferior e laterais para evitar cortes causados por overscan de projetores.
- **Marca da Igreja:** Sobreposição do logo oficial nos cantos Superior Esquerdo, Superior Direito, Inferior Esquerdo ou Inferior Direito.

<p align="center">
  <img src="docs/screenshots/public.png" alt="Tela Pública de Projeção do OpenPresenter" width="100%" />
</p>

### Timer Global e Alertas de Palco

- Motor de contagem regressiva em tempo real com broadcast via WebSocket a cada segundo.
- Alerta visual suave quando restarem menos de 60 segundos.
- **Overtime ProPresenter:** Quando o tempo se esgota, a contagem continua para valores negativos (`-01:30`, `-02:30`) piscando em vermelho vivo pulsante.
- Painel de controle no operador com mostrador digital, controles Play/Pause/Reset/Stop, presets rápidos (`5m`, `10m`, `15m`, `+1m`, `+5m`) e campo para envio de avisos de palco.

### Fundos Dinâmicos, Mesh e Animações CSS

- Nova aba de "Fundos" no painel inferior com navegação em árvore vertical e breadcrumbs.
- Gradientes lineares escuros, Mesh Gradients multicamadas e Animações CSS contínuas (Aurora, Nebulosa, Fluxo Cósmico).
- Aplicação ao vivo no projetor em 1 clique.

### Aparência e Temas Shadcn UI

- Modo Escuro, Claro ou Automático (conforme o sistema operacional).
- Base Colors: **Neutral** (padrão), Slate, Gray, Zinc e Stone.
- Temas de destaque (Theme Accents): Emerald, Blue, Violet, Amber, Rose, etc.

---

## Como Executar Localmente

### Pré-requisitos

- **Rust 1.95+** (`rustup update`)
- **Bun** (ou Node.js 20+)

### 1. Compilar o Frontend

```bash
cd frontend
bun install
bun run build
cd ..
```

### 2. Iniciar o Servidor

```bash
cargo run -p op-admin
```

O OpenPresenter iniciará imediatamente e exibirá as URLs de acesso no terminal:

- **Painel do Operador:** [http://localhost:18080](http://localhost:18080)
- **Tela Pública (Projetor / OBS):** [http://localhost:18080/public](http://localhost:18080/public)
- **Monitor do Palco:** [http://localhost:18080/stage](http://localhost:18080/stage)
- **Controle Remoto (Mobile):** [http://localhost:18080/remote](http://localhost:18080/remote)
- **API Status:** [http://localhost:18080/api/status](http://localhost:18080/api/status)

### Como abrir a mesa em outro computador

1. No computador que executa o OpenPresenter, abra [a mesa local](http://localhost:18080) e entre em **Configurações → Acesso em rede**.
2. Crie e confirme o PIN. São aceitos de 3 a 12 dígitos. Prefira pelo menos seis. Não existe PIN de fábrica.
3. No outro computador da mesma rede, abra o endereço mostrado na configuração, por exemplo `http://192.168.1.10:18080`, e informe o PIN. A raiz e `/admin` abrem a mesa. Para sair, use **Configurações → Acesso em rede → Sair da mesa neste computador**.

O PIN permanece após reiniciar. Trocar ou desativar o PIN desconecta as outras mesas. Restaurar um backup desativa o PIN. A sessão dura até 12 horas. A troca do PIN, a restauração de backup e a instalação e reinicialização pelo atualizador ficam no servidor. Use uma rede de confiança. HTTP transmite o PIN sem criptografia. Não exponha a porta à internet.

### Como autorizar um controle remoto

1. Abra a mesa no computador do servidor em [localhost](http://localhost:18080). A conexão direta local dá acesso administrativo. Proteja o acesso a esse computador.
2. No painel de compartilhamento, escolha **Controle Remoto Mobile** e **Gerar código**. No celular abra o link de controle da mesa e informe os seis dígitos. O código vale por cinco minutos e só funciona uma vez.
3. Repita para cada controle, inclusive os autorizados antes da atualização. A sessão dura até 12 horas. **Revogar acessos** encerra as sessões remotas e cancela o código pendente. Reiniciar o servidor também encerra as sessões.

O PIN de membro serve para acessar a própria escala. Perfis sem PIN continuam selecionáveis. O PIN global antigo deixa de funcionar. Antes da atualização guarde um backup protegido, pois cópias antigas podem conter PINs em texto.

As saídas `/public`, `/stage` e `/lower-third` continuam acessíveis por link sem login. Quem alcança o servidor pela rede pode ler a programação e acessar mídias compartilhadas. Mapeie apenas pastas destinadas à projeção. O servidor não ativa TLS automaticamente. Restrinja HTTP a uma rede de confiança e use HTTPS para transportar credenciais fora dela. Em um proxy, preserve o Host original e informe o encaminhamento. Nunca encaminhe a rede como se fosse a mesa local.

### Modo de Desenvolvimento (com Hot Reload)

Em um terminal:
```bash
cargo run -p op-admin
```

Em outro terminal:
```bash
cd frontend
bun run dev
```

O Vite atende apenas em `127.0.0.1:5173` com proxy automático para a API e WebSocket do Rust na porta 18080.

---

## Executando via Docker e Servidores

O OpenPresenter oferece suporte nativo para implantação em servidores Linux, mini-PCs dedicados ou VPS através de contêineres Docker, sem qualquer dependência gráfica de System Tray, X11 ou Wayland:

Quando a conexão chegar pela ponte do Docker, defina `OPENPRESENTER_ADMIN_KEY` e `OPENPRESENTER_ADMIN_PEER` no ambiente antes de iniciar o contêiner. Informe em `OPENPRESENTER_ADMIN_PEER` o IP exato de origem do host visto pelo contêiner. Confirme o endereço da ponte na instalação. Se a ponte ocultar a origem de outros clientes atrás desse mesmo IP, restrinja a porta administrativa ao host por firewall ou túnel. Use uma chave aleatória de pelo menos 32 caracteres e mantenha-a fora do repositório. Abra a mesa via `localhost:18080` no host e informe a chave. Em servidor sem interface gráfica, use um túnel local até essa porta. Para trocar a chave, recrie o contêiner com o novo valor.

### 1. Com Docker Compose (Recomendado)

```bash
docker compose up -d
```

O contêiner iniciará com reinício automático (`restart: unless-stopped`), persistência de dados no volume nomeado `openpresenter_data` (mapeado para `/data`) e porta `18080`.

### 2. Com Docker CLI

```bash
# Compilar a imagem oficial localmente
docker build -t openpresenter:latest .

# Executar contêiner com persistência de dados
docker run -d \
  --name open-presenter \
  --restart unless-stopped \
  -e OPENPRESENTER_ADMIN_PEER \
  -e OPENPRESENTER_ADMIN_KEY \
  -p 18080:18080 \
  -v openpresenter_data:/data \
  openpresenter:latest
```

### Variáveis de Ambiente no Docker

| Variável | Padrão | Descrição |
|---|---|---|
| `OPENPRESENTER_ADMIN_PEER` | Ausente | IP de origem autorizado a usar a chave pela ponte. Sem essa variável, a administração fica restrita ao loopback. |
| `OPENPRESENTER_ADMIN_KEY` | Ausente | Habilita o login administrativo via endereço local quando o contêiner não recebe a conexão por loopback. |
| `PORT` | `18080` | Porta TCP do servidor HTTP e WebSocket |
| `HOST` | `0.0.0.0` | Endereço de rede para escuta de conexões |
| `OPENPRESENTER_DATA_DIR` | `/data` | Diretório de persistência do banco SQLite e mídias |
| `OPENPRESENTER_HEADLESS` | `1` | Ativa explicitamente o modo servidor headless |
| `RUST_LOG` | `open_presenter=info` | Nível de detalhamento dos logs estruturados |

### 3. Publicação Automática no Docker Hub & GHCR (CI/CD)

O repositório conta com a pipeline `.github/workflows/docker-publish.yml` para compilação multi-arquitetura (`linux/amd64` e `linux/arm64`) e publicação automática no Docker Hub e GitHub Container Registry (`ghcr.io`):

- **Gatilhos:** criação de tags de versão (`git tag v0.6.7 && git push origin v0.6.7`) ou disparo manual em **Actions > Docker Publish**.
- **Configuração de Segredos:**
  - `DOCKERHUB_USERNAME`: seu nome de usuário ou organização no Docker Hub.
  - `DOCKERHUB_TOKEN`: Personal Access Token gerado no Docker Hub (*Account Settings > Security > New Access Token*).

---

## Portões de Qualidade

Antes de qualquer commit ou release, execute a suíte de validação:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd frontend && bun run check && bun run build
```

---

## Dados e Diretórios

Os dados do usuário (banco de dados SQLite, logotipos da igreja e papéis de parede) são armazenados na pasta padrão do sistema operacional:

- **macOS:** `~/Library/Application Support/OpenPresenter`
- **Linux:** `~/.local/share/OpenPresenter`
- **Windows:** `%LOCALAPPDATA%\OpenPresenter`

Para executar em um diretório temporário isolado:

```bash
OPENPRESENTER_DATA_DIR=/tmp/openpresenter-dev cargo run -p op-admin
```

---

## Estrutura do Workspace

```text
crates/
├── op-core/    # Domínio puro: modelos de mídia, slides, timer, setlists, tema e mensagens WsMessage
├── op-db/      # Persistência SQLite: PRAGMAs, migrações numeradas (v1 a v6), FTS5 e app_settings
└── op-admin/   # Servidor Axum: WebSocket (/ws), APIs REST, timer loop e arquivos estáticos
frontend/       # Interface SPA em Svelte 5 + TypeScript + Vite + Tailwind CSS + Shadcn
docs/           # Documentação, especificações (specs), planos de implementação e ADRs
```

Direção de dependências: `frontend` → `op-admin` → `op-db` → `op-core`.

---

## Licença

Distribuído sob a licença [GPL-3.0](LICENSE). Código aberto, livre para uso, estudo e modificação por qualquer igreja, ministério ou desenvolvedor.

---

## Open Mission

O **OpenPresenter** é parte da [Open Mission](https://github.com/open-mission) — tecnologia aberta e de alta qualidade para o Reino de Deus.
