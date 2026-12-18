# ADR 0018 — Acesso à mesa pelo IP

Aceito em 18/12/2026. Substitui a restrição de mesa exclusivamente local do [ADR 0016](0016-controle-local-e-remoto.md). As regras de celular e saídas continuam vigentes.

A instalação começa sem acesso à mesa em rede. O administrador local configura um PIN separado dos membros e do pareamento. Guardar apenas salt e verificador. Trocar ou excluir o PIN revoga as mesas em rede. A restauração desativa o PIN para evitar reativar credenciais antigas. A sessão dura até 12 horas. A gestão do PIN, restauração de backup e instalação de atualizações permanecem locais.

Um PIN curto tem baixa resistência a tentativas. Limitar logins por endereço e no servidor. Usar em rede confiável e proteger o transporte com HTTPS fora dela.
