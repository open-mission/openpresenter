# Plano de evolução por entregas pequenas

[Diagnóstico e critérios de aceite](../specs/2026-12-17-evolucao-arquitetura.md) · Proposta de 17/12/2026 · Execução em andamento.

## Estado da implementação

- F1–F3 e S1–S4 têm código, inventário e testes locais. A imagem Docker foi validada localmente em Linux ARM64. A execução do workflow em um runner do GitHub permanece pendente. Consulte o [ADR 0016](../decisions/0016-controle-local-e-remoto.md).
- D1–D4, A1–A2 e C1–C2 cobrem a programação ativa, erros de leitura, ativação e exclusão. Edições integrais simultâneas ainda podem sobrescrever dados sem uma revisão por cliente.
- L1–L4 e Q1 incluem envio único, recuperação do socket, auditoria comum e busca com filtro antes do limite. Veja o [ADR 0017](../decisions/0017-setlists-e-projecao.md) e as [medições locais](performance-ao-vivo.md).
- M1 começou por setlists. A separação de outros domínios permanece pendente. M2 ainda precisa medir tamanho da sincronização, custo da listagem e espera pelo banco com acervos reais. M3 compara registros literais de rotas, inventário e métodos publicados no OpenAPI. Faltam 70 operações no OpenAPI e validação dos exemplos dos demais domínios.

### Validação em contêiner

A imagem de produção de `dd17dcb` foi construída com o Dockerfile do projeto. O Compose usou uma porta em loopback, volume descartável e chave temporária. O processo executou sem privilégios de root e o healthcheck passou antes e depois da recriação. Uma setlist de teste persistiu no volume.

Sem o IP da ponte configurado, o servidor recusou o login administrativo. Com o IP observado no contêiner, recusou uma chave incorreta e aceitou a correta. No Chrome, a mesa manteve a sessão após recarga. O controle pareado conseguiu operar, mas não gerar códigos, reutilizar o código ou operar após revogação. As três saídas receberam a sincronização e não puderam parar a apresentação. O controle e as saídas usaram um nome de host separado no mesmo computador. O ensaio não cobre redes físicas externas nem outras arquiteturas.

A sequência abaixo registra o plano original.

## Como coordenar

Começar por F1 e D1. Em paralelo, um responsável técnico decide S1. A primeira entrega funcional deve fechar o ciclo de setlists entre SQLite, API e painel. O trabalho de acesso é prioritário e deve avançar em paralelo em arquivos independentes. Antes de ampliar exposição em rede, concluir a trilha S. Não misturar movimentação de arquivos com mudança de comportamento.

Cada linha é uma unidade de revisão. **R** exige decisão ou revisão técnica especializada. **E** é execução delimitada para modelo leve. Para linhas com vários recursos, abrir uma tarefa por recurso na ordem indicada. Tratar os arquivos citados como área de edição, incluindo os testes correspondentes. Serializar edições de routes.rs, state.rs, main.rs, ws.ts e do registro de migrações. Rebasear e executar os testes após cada integração. Seguir o fluxo de branches do repositório, com um commit por objetivo.

## Fundação e segurança

| ID | Após | Responsabilidade e escopo | Evidência para aceitar |
|---|---|---|---|
| F1 E | — | Inventariar método, caminho, handler, consumidores, papel esperado e presença no OpenAPI em docs. Incluir mensagens de entrada e saída de WsMessage | Cada método de rotas encadeadas tem linha própria. Exceções internas justificadas. Conferir as 89 rotas de referência e explicar diferenças |
| F2 E | F1 | Extrair de main.rs a montagem comum do router com camadas reais, mantendo inicialização e tray fora. Migrar só os testes de contrato piloto | Mesmos status, cabeçalhos, limites, fallback SPA e upgrade WS antes/depois. Testes com diretórios temporários isolados |
| F3 E | — | Criar verificação de PR em .github/workflows sem alterar publicação. Reutilizar preparação do frontend embutido e dependências nativas da release | Checkout limpo executa check, build, Impeccable e portões Rust sem segredos de publicação. Registrar falhas preexistentes |
| S1 R | F1 | Especificar matriz por operação, cadastro inicial da mesa, pareamento, recuperação, origens, proxy confiável, acesso em LAN, headless e integrações | ADR revisado com cenários positivos e negativos, revogação, migração de dispositivos existentes e plano de reversão |
| S2 R | S1 | Desenhar armazenamento e migração de credenciais em op-db, separando PIN de membro e de operador das preferências. Revisar padrão de permissão legado | Banco novo e cópia v13 sintética migram. Testar restauração de backup antigo e falha intermediária. Sem PIN padrão ou texto em novas gravações |
| S3 R | S2, F2 | Implementar emissão e validação de sessão no servidor. Aplicar a política por grupo HTTP e por mensagem WS. Filtrar também saídas, configurações e presença | Testar sem sessão, papel insuficiente, origem não permitida, sessão expirada e revogada com socket aberto, além de mesa e saídas válidas |
| S4 E | Contrato S3 aprovado | Adaptar RemoteLogin, remoteAuth e remoteData. Em tarefa separada adaptar edição de membros e configurações. Usar dados fictícios | Alterar estado local não concede acesso. Nenhuma resposta ou evento contém PIN/hash. Validar login, consulta, desbloqueio e logout offline |

Integrar S2–S4 em conjunto para distribuição. Testar instalação limpa, atualização, QR de saída e recuperação de administrador antes da liberação. Não reintroduzir leitura pública de credenciais para compatibilidade. Se a migração for irreversível, ensaiar restauração local protegida em versão compatível.

## Primeira fatia completa · Setlists

| ID | Após | Responsabilidade e escopo | Evidência para aceitar |
|---|---|---|---|
| D1 E | — | Em op-db, corrigir set_active_setlist para confirmar apenas quando o destino existir | Criar A ativa e B inativa, tentar ID ausente, reabrir arquivo e obter A. Ativar B duas vezes mantém só B |
| D2 E | D1 | Em state.rs separar ausência, erro e instalação nova na inicialização. Depois tornar leitura e escrita de items_json falíveis em op-db | JSON truncado não cria demonstração nem altera bytes. Lista vazia válida e banco novo continuam funcionando. Cobrir detalhe, resumo e ativa |
| D3 R | D2 | Definir política para duplicidade, ausência de ativa e exclusão. Implementar transação de exclusão com sucessora determinística. Em tarefa própria adicionar índice único parcial via próxima migração disponível | Dados legados ambíguos são tratados conforme decisão registrada. Última lista protegida. Falha de troca reverte exclusão. Testar upgrade e restauração |
| D4 R | D3 | Coordenar ativação e edição em state.rs. Migrar uma operação por vez, começando por adicionar. Incluir remoção, limpeza, reordenação, renomeação e salvamento integral | Intercalar troca A→B e edição de A com barreiras controladas. B intacta. Erro de escrita não publica sucesso. Reinício e cliente reconectado concordam |
| A1 E | F2, D2 | Criar erro HTTP comum e aplicá-lo primeiro a GET /api/setlists. Atualizar api_docs.rs e exemplos reais anonimizados | Testes distinguem 200 vazio, 503 sem banco e erro de dados inválidos. Resposta não expõe caminho local ou SQL |
| A2 E | D4, A1 | Adaptar ativação e exclusão no router, uma por vez. Documentar respostas e manter URLs existentes | 404 preserva ativa, 409 protege a última, sucesso reflete a sucessora persistida. Testar também via router sem UI |
| C1 E | A1 | Adotar testes TS de acordo com o ferramental escolhido no projeto. Criar transporte em lib/api e cliente de leitura de setlists | Exemplos Rust passam no cliente. Testar JSON, texto legado, 204, cancelamento, resposta inválida e erro de rede sem repetição automática |
| C2 E | A2, C1 | Extrair listagem, seleção e exclusão de AdminView para controlador de setlists. Remover segunda ativação após excluir | DELETE recusado preserva seleção. Resposta antiga não substitui a nova. Uma exclusão gera uma mutação. Validar atalhos, foco e duas telas |

**Primeira ordem pronta para delegar — D1.** Leia a spec, o método set_active_setlist e o teste save_and_manage_multiple_setlists_works. Restrinja a edição a op-db e seus testes. Adicione primeiro o cenário de ID ausente e registre a falha anterior. Preserve a assinatura pública se o tipo de erro existente permitir distinguir ausência. Caso contrário, apresente o impacto nos chamadores para revisão. Não altere schema, rotas nem frontend. Execute o teste focado e os portões gerais. Entregue diff, resultado e limitações.

## Projeção, catálogo e manutenção

| ID | Após | Responsabilidade e escopo | Evidência para aceitar |
|---|---|---|---|
| L1 E | F2 | Caracterizar seleção, modo, parada e wallpaper nos dois transportes. Medir evento, auditoria e tempo entre comando e tela com duas saídas | Registrar cenário reproduzível com banco livre e ocupado, volume, ambiente, p50/p95 e contagem de mensagens. Sem dados pessoais |
| L2 R | L1, S1 | Escolher transporte por comando e ordem por sessão. Centralizar operação em op-admin, começando por seleção. Preservar a fila de auditoria existente | Cada adaptador autorizado produz mesma transição e um registro por ação auditável. Seleção seguida de parada termina parada. Medir fila saturada e desligamento |
| L3 E | L2, C1 | Alterar um comando por vez em ws.ts para envio único. Separar conexão, eventos recebidos e comandos sem alterar imports públicos | Espiões de HTTP e WS somam um envio por gesto. Testar timeout, desconexão e reconciliação sem repetir alternância |
| L4 R | L1 | Resolver janela de sincronização e atraso do broadcast em ws.rs. Definir revisão de estado ou outro mecanismo demonstrável de ordenação. Isolar Pong em tarefa separada | Dois clientes, ping privado, evento durante conexão e receptor atrasado além da capacidade. Estado final converge e próximo evento chega |
| Q1 E | — | Retomar busca de músicas em op-db e routes.rs conforme plano de desempenho. Primeiro consultas, depois integração HTTP | Massa com mais de mil correspondências e única tag além do corte. Cobrir consulta vazia, parcial, FTS, ordem e limite. Comparar EXPLAIN QUERY PLAN |
| M1 E | A2, C2 | Replicar por domínio o padrão validado. Extrair testes de main.rs, router de setlists e operações de Database em commits separados. Depois músicas e equipes | Mesma superfície pública e testes. Atualizar overview com árvore real, esquema e links. Nenhuma alteração funcional no commit de movimentação |
| M2 R | L1, Q1 | Medir espera pelo banco, tempo de consulta, tamanho de SyncState e custo de listar setlists. Comparar acervos pequeno e grande | Registrar decisão de manter ou mudar executor, armazenamento JSON e granularidade de eventos com métricas. Evitar mudanças estruturais sem benefício demonstrado |
| M3 E | F1, A1, C1 | Automatizar comparação de método e caminho com OpenAPI e validar exemplos por domínio. Começar por setlists e registrar dívida restante | CI acusa nova divergência, alteração incompatível e exemplo inválido. Verificar documentação offline no binário |

## Critério de integração

- Antes de cada pacote, atualizar a spec correspondente, conferir conflitos com [desempenho ao vivo](performance-ao-vivo.md) e registrar decisões duradouras em novo ADR. Para cada mudança visível atualizar o changelog. Migrações aplicadas são imutáveis.
- Executar `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace`. Com frontend executar também `npm run check`, `npm run build`, `npx impeccable detect --json` e validar 1440×900 e 1024×768 nos temas Escuro e Claro pelas configurações reais.
- Para mudanças de protocolo ensaiar cliente anterior, cliente novo, desconexão e retorno. Para dados ensaiar backup, migração e restauração em cópias sintéticas. Reverter código isoladamente só se o formato persistido continuar compatível.
- Encerrar cada tarefa com arquivos alterados, teste que cobre a regressão, resultados dos portões e risco restante. O coordenador revisa mudanças de permissão, concorrência, migração e contrato antes de liberar a tarefa seguinte.
