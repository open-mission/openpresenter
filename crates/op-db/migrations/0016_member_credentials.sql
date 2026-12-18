-- O hook da mesma transação deriva as credenciais e remove a coluna legada.
CREATE TABLE member_credentials (
    member_id TEXT PRIMARY KEY REFERENCES team_members(id) ON DELETE CASCADE,
    salt BLOB NOT NULL CHECK(length(salt) = 16),
    verifier BLOB NOT NULL CHECK(length(verifier) = 32)
);
DELETE FROM app_settings WHERE key = 'remote_operator_pin';
