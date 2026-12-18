CREATE TABLE network_admin (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    salt BLOB NOT NULL CHECK(length(salt) = 16),
    verifier BLOB NOT NULL CHECK(length(verifier) = 32)
);
