# Evolução da arquitetura do OpenPresenter

Diagnóstico histórico anterior à implementação. Consulte o plano para o andamento e os ADRs 0016 e 0017 para as decisões aceitas.

Proposta para revisão em 17/12/2026 sobre `2b6d06c` (0.6.4 com a fila de auditoria posterior à release). [Plano de execução](../plans/2026-12-17-evolucao-arquitetura.md).

## Objetivo e limites

Permitir que uma pessoa altere uma função, como ativar uma setlist, conhecendo o dono da regra, o contrato que precisa preservar e o teste que comprova o resultado. Priorizar continuidade da projeção, preservação do acervo e controle de acesso. Esta análise estática cobre fluxos representativos. Não houve teste de intrusão, simulação de carga ou medição de latência. As falhas possíveis abaixo são deduções do código, sem afirmação de incidentes em produção.

Manter o monólito modular, execução offline, binário com frontend embutido, modo headless, SQLite, Axum e Svelte. Preservar a direção op-admin → op-db → op-core. O projeto já tem migrações, transações, FTS5, testes de integração e componentes com controladores próprios. O custo prioritário está nas regras divididas entre camadas. Não há evidência para justificar microsserviços, ORM, outro banco ou reformulação visual.

## Diagnóstico por fluxo

### P0 · Quem pode operar a mesa

- `op-admin/src/main.rs:152–169` aceita qualquer origem e escuta todas as interfaces por padrão. `ws.rs:27–130` envia estado e conexões antes de Identify. A identificação informada pelo cliente serve para presença. Não encontrei autorização equivalente no despacho de comandos. O alcance efetivo depende da rede.
- `frontend/src/lib/remoteData.ts:19–46` lê o PIN de operador por uma configuração genérica e usa um valor padrão. `RemoteLogin.svelte` compara o PIN recebido no membro. A migração 0012 armazena PIN em texto e define permissão inicial ativa. `routes.rs:1003–1040` lê chaves arbitrárias e transmite o valor salvo em SettingUpdated. Proteger só a tela de login deixaria outros caminhos de leitura e escrita.
- Proposta para discussão com o produto. A mesa administra pareamento, arquivos, backups e atualização. Operadores autenticados controlam projeção. Voluntários consultam a própria escala e respondem por si. Saídas recebem apenas o conteúdo necessário, sem lista de conexões ou credenciais. Especificar acesso de integrações, QR, Cast e Docker antes de exigir sessão. Não presumir que o endereço de rede identifica uma pessoa.
- Aceite. Verificação de PIN no servidor com proteção contra tentativas repetidas, segredo armazenado com hash adequado, expiração e revogação. Remover o padrão conhecido. Nunca devolver PIN ou hash em DTOs, eventos, logs ou exemplos. Validar origem e permissão por operação HTTP e mensagem WS, inclusive após revogação. Definir transporte protegido para acesso em rede e recuperação local offline. CORS sozinho não concede permissões. Referências de revisão [OWASP Authorization](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html) e [OWASP WebSocket](https://cheatsheetseries.owasp.org/cheatsheets/WebSocket_Security_Cheat_Sheet.html).

### P0 · O que significa salvar uma setlist

- `op-db/migrations/0004_setlists.sql` guarda uma cópia ordenada de MediaItem em items_json. A [visão atual](../architecture/overview.md) cita uma tabela setlist_items inexistente e resume migrações até v6 na árvore, embora haja 13 arquivos. Preservar a cópia permite manter a programação independente de edições futuras no catálogo. Confirmar a semântica de atualização antes de trocar por referências.
- `op-db/src/lib.rs:839–1033` converte erros de JSON em listas vazias e confirma a desativação anterior mesmo se o novo ID não existir. `state.rs:84–96` trata erro de leitura como ausência e tenta salvar dados iniciais. Corrigir o leitor isoladamente pode acionar esse caminho. A inicialização deve distinguir instalação nova, banco existente sem ativa e leitura inválida.
- `state.rs:193–212,323–350,413–422` mantém itens, setlist ativa e apresentação em travas distintas. Ao adicionar, altera memória, ignora falha de gravação e publica SyncState. Uma troca concorrente pode associar itens à lista errada. `AdminView.svelte:1130–1150` decide se pode excluir a última lista e tenta ativar outra após DELETE sem conferir o status. A regra depende do cliente e de duas requisições.
- Aceite. Uma operação de edição identifica a lista esperada, valida versão quando houver concorrência, grava em transação e só então atualiza a visão em memória e publica. Serializar edição e troca até a publicação, sem bloquear o avanço de slides por I/O. Se a gravação falhar, preservar o último estado confirmado. Se falhar a publicação após commit, reconstruir do banco e ressincronizar. Garantir no máximo uma ativa no banco e exatamente uma após inicialização normal com listas. Exclusão da última retorna conflito. ID ausente mantém a anterior. JSON inválido permanece recuperável, sem sobrescrita automática.

### P1 · Uma intenção de apresentação e várias telas

- `frontend/src/lib/ws.ts:249–290` envia seleção, modo, parada e wallpaper por WS e HTTP mesmo com socket aberto. Blackout e limpar texto usam só HTTP nesse trecho. `routes.rs:727–753` chama o estado diretamente, enquanto `ws.rs:132–213` também enfileira auditoria. Uma seleção tardia pode superar uma parada posterior. Remover um envio sem unificar a regra pode perder auditoria.
- `ws.rs:52–90,312–313` assina o canal após enviar o estado inicial, encerra o emissor em qualquer erro de recepção e difunde Pong. Há janela para perder atualização. O canal comporta 128 mensagens. A fila de auditoria separada já existe. Retomar os itens pendentes da [spec de desempenho](performance-ao-vivo.md) e do [plano](../plans/performance-ao-vivo.md).
- Aceite. Ambos os adaptadores invocam a mesma operação autorizada e auditada. Para os quatro comandos duplicados, testar HTTP como envio único com resultado explícito e WS para distribuição. Manter clientes WS existentes autorizados. Ordenar intenções por sessão, evitar repetir comandos de alternância após timeout e reconciliar com o estado corrente. Medir antes de fixar o transporte. Ao entrar ou atrasar, recuperar um estado coerente sem regressão, inclusive durante a sincronização. Pong apenas para a origem.

### P1 · Dados consultáveis e contratos verificáveis

- Em `routes.rs:1287–1310`, a tag e o limite são aplicados depois da busca. Em `op-db/src/lib.rs:698–818`, FTS e busca parcial têm teto interno de mil resultados. Uma música compatível pode ficar fora. Aplicar filtro antes do limite em cada caminho e preservar ordenação, acentos, busca parcial e significado de limite zero. Comparar planos SQL com acervo sintético antes de adicionar índice.
- `routes.rs:1967–1995` devolve lista vazia em erro e ecoa a entrada ao salvar. Já o catálogo Outros distingue JSON inválido de ausência em `routes.rs:1054`. Usar essa distinção nas demais leituras. Manter preferências tipadas por chave e versão. Isolar Outros atrás de operações próprias. Migrar o vetor em app_settings para linhas apenas se medições de escrita integral, concorrência ou necessidade de consulta justificarem.
- Contagem estática de caminhos distintos em `crates/op-admin/src` por literais de .route iniciados em /api/ em routes.rs e chaves de paths em api_docs.rs. Dos 89 caminhos encontrados, 25 aparecem no OpenAPI offline. Os 64 restantes incluem infraestrutura. Não é contagem por método nem prova de que os 25 schemas correspondam. Por exemplo, ativação de setlist e configurações não aparecem. Classificar cada método como público, interno ou infraestrutura, com permissão, entrada, saída e erros. Preservar Scalar e Swagger offline.
- Aceite. DTOs de transporte explícitos na borda de op-admin, exemplos serializados pelo Rust e lidos pelo cliente TS, contrato separado para eventos WS. Erros com código estável, mensagem segura e identificador de correlação. Diferenciar vazio (200), inválido (400/422 conforme contrato), ausente (404), conflito (409), indisponível (503) e falha interna (500). Manter compatibilidade com erros em texto durante transição. Testar rejeições do framework e respostas sem corpo. Evoluir de forma aditiva e versionar rupturas deliberadas.

## Organização proposta

| Área | Responsabilidade | Limite verificável |
|---|---|---|
| op-core | Regras puras de apresentação, catálogo, setlists e equipes | Testar transições sem servidor ou SQLite. Separar módulos mantendo reexportações existentes |
| op-db | Conexão, migrações e consultas por domínio | Manter Database como fachada. Transações e conversão de JSON em um único lugar por domínio |
| op-admin | Adaptadores HTTP/WS, operações de aplicação, sessão e integrações | Handler traduz pedido e erro. Operação coordena regra, persistência, auditoria e evento. Um construtor de router para testes e produção |
| frontend/src/lib | Transporte HTTP, conexão WS, contratos e módulos funcionais | Cliente por domínio. Controlador interpreta resultado. Store reflete estado confirmado. Componente cuida de interação e acessibilidade |

`routes.rs` tem 4.822 linhas. Das 3.500 de `main.rs`, o bloco de testes começa na linha 400. Separar testes por cenário preservando a montagem real do servidor. Em `op-db/src/lib.rs` os testes começam na linha 2.742. Evitar metas de redução de linhas que misturem testes e produção. O acesso síncrono ao SQLite sob mutex assíncrono compartilhado merece medição de espera e duração por operação antes de adotar executor dedicado. Incluir backup, restauração e encerramento na análise de exclusividade.

No cliente há 119 ocorrências textuais de `fetch(` em 29 arquivos de src. AdminView tem 4.274 linhas e concentra atalhos, seleção, rede e edição. Extrair primeiro o ciclo de setlists, reaproveitando o padrão de controladores do editor. Separar conexão, interpretação de eventos e comandos de ws.ts. Unificar tratamento de erro e cancelamento de leituras, mantendo caminhos próprios para upload e streaming. Estado local de modal fica no controlador, preferências do dispositivo ficam locais e a projeção é do servidor. Preservar os [padrões de frontend](../architecture/frontend-standards.md).

As propostas ainda não são ADRs aceitos. Registrar decisões sobre acesso, transporte e consistência antes de mudar contratos. Atualizar visão, exemplos e changelog junto com a entrega correspondente.

### Limite da leitura de mídia

Para preservar as saídas por link, permitir imagem, áudio e vídeo suportados nas raízes de mídia internas e cadastradas. Antes da entrega, resolver o caminho real e conferir a raiz e o formato. Testar arquivo válido, arquivo de outro tipo e destino fora da pasta, inclusive por link simbólico em sistemas Unix.

### Separação dos canais e da ponte administrativa

Restringir o login por chave e o uso da sessão administrativa ao Host local sem encaminhamento e ao IP de origem explicitamente configurado para a ponte do contêiner. Por padrão, aceitar apenas loopback. Reservar a identificação como tela e os eventos de projeção sem sessão ao canal de saída solicitado pelo aplicativo. Permitir que o socket de login acompanhe a conexão sem registrar uma saída. Verificar as negativas para origem remota e perfil de voluntário.
