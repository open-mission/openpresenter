# Desempenho ao vivo

O operador deve conseguir projetar enquanto o SQLite está ocupado. Os oito comandos auditados do WebSocket aplicam a ação antes de enfileirar o registro em ordem, com fila limitada e espera em caso de saturação. A saída normal aguarda a fila. O horário do registro deve refletir o evento.

Cada ping deve retornar apenas à origem. Após atraso no canal, o cliente deve voltar a receber o estado corrente. No catálogo, a tag deve ser aplicada antes do limite e a consulta vazia com limite deve evitar ordenação temporária. Preservar a busca parcial e o contrato JSON.

A listagem em banco de arquivo deve funcionar com o mutex de escrita ocupado. Usar leitor somente leitura e manter a conexão original como reserva para bancos em memória. Para testes offline, localizar o acervo do repositório ao executar na pasta do crate.

Cada comando com duas rotas deve usar WebSocket aberto ou recorrer ao HTTP se o envio local não for possível. Preservar os comandos exclusivamente HTTP. Evitar cópias de slides não selecionados. Clientes que solicitam timer compacto devem receber apenas o timer nos pulsos, preservando snapshots e o protocolo anterior para os demais.

Alterar somente a lista deve evitar o reenvio da apresentação. Trocar de slide deve consultar apenas os metadados necessários e respeitar o fundo, a duração e a mensagem do timer. Evitar escrever em setlists inativas. Permitir ao navegador adiar a pintura de cards fora da tela sem retirar botões da navegação por teclado.

## Distribuição para teste

A pré-release 0.6.5-rc.1 deve incluir as seis otimizações, gerar arquivos nas quatro plataformas do fluxo de release e preservar a versão estável. O prefixo de tag teste- evita o fluxo Docker. Usar dados isolados devido à migração 0014.
