use super::{Database, DbError};
use ring::{
    pbkdf2::{self, PBKDF2_HMAC_SHA256},
    rand::{SecureRandom, SystemRandom},
};
use rusqlite::{OptionalExtension, Transaction, params};
use std::num::NonZeroU32;

const ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();

pub(super) fn store(tx: &Transaction<'_>, id: &str, pin: &str) -> Result<(), DbError> {
    if pin.is_empty() {
        tx.execute("DELETE FROM member_credentials WHERE member_id=?1", [id])
            .map_err(DbError::Write)?;
        return Ok(());
    }
    let mut salt = [0; 16];
    SystemRandom::new()
        .fill(&mut salt)
        .map_err(|_| DbError::Credential)?;
    let mut verifier = [0; 32];
    pbkdf2::derive(
        PBKDF2_HMAC_SHA256,
        ITERATIONS,
        &salt,
        pin.as_bytes(),
        &mut verifier,
    );
    tx.execute(
        "INSERT OR REPLACE INTO member_credentials(member_id,salt,verifier) VALUES (?1,?2,?3)",
        params![id, salt, verifier],
    )
    .map_err(DbError::Write)?;
    Ok(())
}

pub(super) fn migrate(tx: &Transaction<'_>) -> rusqlite_migration::HookResult {
    {
        let mut stmt =
            tx.prepare("SELECT id,pin FROM team_members WHERE pin IS NOT NULL AND pin <> ''")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, pin) = row?;
            store(tx, &id, &pin).map_err(|_| {
                rusqlite_migration::HookError::Hook("Falha ao migrar credenciais".into())
            })?;
        }
    }
    tx.execute_batch("ALTER TABLE team_members DROP COLUMN pin;")?;
    Ok(())
}

impl Database {
    pub fn verify_member_pin(&self, id: &str, pin: &str) -> Result<bool, DbError> {
        let stored=self.conn.query_row("SELECT c.salt,c.verifier FROM team_members m LEFT JOIN member_credentials c ON c.member_id=m.id WHERE m.id=?1 AND m.is_active=1",[id],|r|Ok((r.get::<_,Option<Vec<u8>>>(0)?,r.get::<_,Option<Vec<u8>>>(1)?))).optional().map_err(DbError::Read)?;
        Ok(match stored {
            Some((Some(salt), Some(hash))) if salt.len() == 16 && hash.len() == 32 => {
                pbkdf2::verify(PBKDF2_HMAC_SHA256, ITERATIONS, &salt, pin.as_bytes(), &hash).is_ok()
            }
            Some((None, None)) => pin.is_empty(),
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_migrates_legacy_pin_and_removes_operator_secret() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.db");
        let mut legacy = rusqlite::Connection::open(&path).unwrap();
        Database::migrations().to_version(&mut legacy, 15).unwrap();
        legacy.execute_batch("INSERT INTO team_members(id,name,color,pin,created_at,updated_at) VALUES('user','Teste','#000','0123','','');
            INSERT INTO app_settings VALUES('remote_operator_pin','9988','');").unwrap();
        drop(legacy);
        let mut db = Database::open(&dir.path().join("restored.db")).unwrap();
        db.restore_from_file(&path).unwrap();
        assert!(db.verify_member_pin("user", "0123").unwrap());
        assert!(!db.verify_member_pin("user", "1234").unwrap());
        assert!(!db.verify_member_pin("missing", "").unwrap());
        assert!(db.get_setting("remote_operator_pin").unwrap().is_none());
        assert!(db.conn.prepare("SELECT pin FROM team_members").is_err());
        let json = serde_json::to_value(db.get_team_member("user").unwrap().unwrap()).unwrap();
        assert_eq!(json["has_pin"], true);
        assert!(json.get("pin").is_none());
    }
}
