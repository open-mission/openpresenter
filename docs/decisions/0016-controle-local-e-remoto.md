# ADR 0016 — Mesa local, dispositivos pareados e saídas de leitura

Aceito em 17/12/2026. A política escolhida pelo responsável pelo produto exige nova autorização de dispositivos existentes. A [matriz de rotas](../architecture/inventario-api.md) descreve os consumidores.

## Contexto

O navegador guardava a permissão e verificava PINs recebidos da mesa. A mesma rede atende saídas, voluntários e operadores. Uma tela conectada não comprova identidade.

## Decisão

A mesa exige conexão direta de loopback com Host local e origem compatível. Não confiar em cabeçalhos de encaminhamento para conceder acesso. No modo isolado em contêiner, a instalação pode provisionar uma chave local de administração, fora do banco e dos backups. Nunca expor essa chave no QR. Usar HTTPS com proxy que preserve Host ao transportar credenciais fora do computador e restringir acesso direto ao processo.

A mesa gera código de seis dígitos, válido por cinco minutos e um uso. Cada controle remoto precisa de novo pareamento, mesmo quando um perfil prévio indica permissão. Sessões expiram em doze horas ou ao sair, revogar ou reiniciar. O servidor verifica o direito em cada requisição e mensagem. Um perfil de voluntário permite consultar a própria escala e alterar apenas sua participação. Um perfil sem PIN continua acessível por seleção e não dá poder de projeção. A lista pública de seleção omite contato, notas e credenciais.

Preservar links existentes de saída para leitura na rede. Quem alcançar o link pode ver material de projeção. Não enviar configurações privadas, histórico ou lista de dispositivos às saídas. Administração de acervo, configurações, arquivos, backups, atualização e emissão de códigos fica restrita à mesa. Negar novas operações por padrão.

## Recuperação e transição

Sem sessão antiga válida após atualização. Gerar outro código na mesa em caso de perda e revogar sessões ao trocar equipe. Em headless, trocar a chave local e reiniciar. Para reverter uma migração, usar cópia anterior protegida e versão compatível, sem converter hashes em texto. Não distribuir parcialmente a migração e os clientes de login. Testar negativa por HTTP e WS, sessão revogada em conexão aberta e login dos operadores e saídas.

Referências de revisão [OWASP Session Management](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html) e [WebSocket Security](https://cheatsheetseries.owasp.org/cheatsheets/WebSocket_Security_Cheat_Sheet.html).
