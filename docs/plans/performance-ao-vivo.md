# Plano de validação

1. Enfileirar auditoria e verificar persistência com banco temporariamente ocupado.
2. Isolar respostas e testar recuperação após saturação do canal de transmissão.
3. Migrar o índice do catálogo e testar filtro e limite com busca vazia, FTS e busca parcial.
4. Comparar os planos SQL e executar os testes do workspace.

## Ensaio local de 17/12/2026

Binário de desenvolvimento com banco descartável e três clientes WebSocket em loopback. Um cliente enviou 40 comandos sequenciais por cenário, alternando seleção de slide, modo, parada e fundo. Para cada amostra, o tempo começa no envio e termina quando os outros dois clientes recebem `state_updated`. A resposta HTTP foi aguardada antes do próximo comando. Na segunda rodada uma conexão SQLite separada manteve `BEGIN IMMEDIATE` até o fim da série. O teste isolou o efeito da fila antes da integração da autenticação.

| Transporte | SQLite | p95 anterior em ms | p95 após a mudança em ms |
|---|---|---:|---:|
| WebSocket | livre | 1,61 | 0,28 |
| HTTP | livre | 5,28 | 2,31 |
| WebSocket | escrita bloqueada | 10431,87 | 0,24 |
| HTTP | escrita bloqueada | 10707,86 | 1,86 |

A espera pela persistência deixou de atrasar a entrega nesses cenários curtos. A fila pode saturar sob bloqueio prolongado. Os números não medem renderização, durabilidade da gravação, Wi-Fi ou desempenho em produção. Repetir com acervos reais e medir o tamanho de `sync_state`, tempo de listagem, espera pelo banco e profundidade da fila antes de alterar a estratégia de armazenamento.
