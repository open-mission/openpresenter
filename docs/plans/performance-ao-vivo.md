# Plano de validação

1. Enfileirar auditoria e verificar persistência com banco temporariamente ocupado.
2. Isolar respostas e testar recuperação após saturação do canal de transmissão.
3. Migrar o índice do catálogo e testar filtro e limite com busca vazia, FTS e busca parcial.
4. Comparar os planos SQL e executar os testes do workspace.
5. Testar a rota de músicas com o escritor bloqueado e a instalação local da Harpa sem rede.
6. Verificar envio único com WebSocket aberto e fallback HTTP sem conexão.
7. Conferir timer compacto e legado, transição de slide e interface nos dois temas.
8. Testar renomeação sem reenvio do estado e revalidar o catálogo nos dois temas.
9. Validar versão dos pacotes, gatilho restrito à tag de teste e publicação marcada como pré-release.
