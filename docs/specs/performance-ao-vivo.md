# Desempenho ao vivo

O operador deve conseguir projetar enquanto o SQLite está ocupado. Os oito comandos auditados do WebSocket aplicam a ação antes de enfileirar o registro em ordem, com fila limitada e espera em caso de saturação. A saída normal aguarda a fila. O horário do registro deve refletir o evento.

Cada ping deve retornar apenas à origem. Após atraso no canal, o cliente deve voltar a receber o estado corrente. No catálogo, a tag deve ser aplicada antes do limite e a consulta vazia com limite deve evitar ordenação temporária. Preservar a busca parcial e o contrato JSON.

A listagem em banco de arquivo deve funcionar com o mutex de escrita ocupado. Usar leitor somente leitura e manter a conexão original como reserva para bancos em memória. Para testes offline, localizar o acervo do repositório ao executar na pasta do crate.
