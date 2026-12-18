# ADR 0017 — Confirmação de setlists e entrega dos comandos ao vivo

Aceito em 17/12/2026.

## Contexto e decisão

Alterações de programação precisam sobreviver à reinicialização. A operação mantém o acesso exclusivo ao banco até publicar o estado confirmado. Itens continuam em JSON ordenado. Uma falha de conversão é erro de dados. A sucessora é a mais recentemente atualizada, com desempate por ID crescente. A última programação é protegida.

Na projeção o prazo é diferente. Comandos usam o socket aberto ou, quando indisponível, HTTP em ordem de envio. Ações exclusivas de HTTP continuam em HTTP. Não reenviar uma operação de resultado incerto. Os dois adaptadores compartilham as oito ações auditáveis. A fila limitada a 256 trabalhos recebe a auditoria e a preferência de fundo após atualizar o estado ao vivo. O encerramento normal aguarda os trabalhos anteriores.

## Consequências

A confirmação de exibição de um fundo não garante que a preferência já foi gravada. Falha de escrita é registrada. A fila cheia impõe espera. O protocolo WS atual não confirma cada comando individualmente. A reconexão recebe o estado presente, sem reproduzir ações antigas. A edição integral de uma setlist ainda não tem controle de versão entre clientes.
