use super::{Database, DbError};
use ring::{
    digest,
    pbkdf2::{self, PBKDF2_HMAC_SHA256},
    rand::{SecureRandom, SystemRandom},
};
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::json;
use std::num::NonZeroU32;

const ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
pub const MASTER_PASSWORD_SETTING_KEY: &str = "remote_master_password";
pub const TRUSTED_DEVICES_SETTING_KEY: &str = "trusted_remote_devices";
const MAX_TRUSTED_DEVICES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedDeviceRecord {
    pub id: String,
    pub name: String,
    pub token_hash: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let s = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        out.push(u8::from_str_radix(s, 16).ok()?);
        i += 2;
    }
    Some(out)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn sha256_bytes(input: &str) -> [u8; 32] {
    let d = digest::digest(&digest::SHA256, input.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

fn random_hex<const N: usize>() -> Result<String, DbError> {
    let mut buf = [0u8; N];
    SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| DbError::Credential)?;
    Ok(hex_encode(&buf))
}

pub(super) fn store(tx: &Transaction<'_>, id: &str, pin: &str) -> Result<(), DbError> {
    if pin.is_empty() {
        tx.execute("DELETE FROM member_credentials WHERE member_id=?1", [id])
            .map_err(DbError::Write)?;
        return Ok(());
    }
    let (salt, verifier) = derive_pin(pin)?;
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

fn derive_pin(pin: &str) -> Result<([u8; 16], [u8; 32]), DbError> {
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
    Ok((salt, verifier))
}

impl Database {
    pub fn set_network_pin(&self, pin: &str) -> Result<(), DbError> {
        if pin.is_empty() {
            self.conn
                .execute("DELETE FROM network_admin", [])
                .map_err(DbError::Write)?;
        } else {
            let (salt, verifier) = derive_pin(pin)?;
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO network_admin VALUES(1,?1,?2)",
                    params![salt, verifier],
                )
                .map_err(DbError::Write)?;
        }
        Ok(())
    }
    pub fn network_pin_enabled(&self) -> Result<bool, DbError> {
        self.conn
            .query_row("SELECT EXISTS(SELECT 1 FROM network_admin)", [], |r| {
                r.get(0)
            })
            .map_err(DbError::Read)
    }
    /// Permite liberar o banco antes da derivação do PIN.
    pub fn network_pin_check(&self) -> Result<impl FnOnce(&str) -> bool + Send + use<>, DbError> {
        let record = self
            .conn
            .query_row(
                "SELECT salt, verifier FROM network_admin WHERE id=1",
                [],
                |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()
            .map_err(DbError::Read)?;
        Ok(move |pin: &str| {
            record.is_some_and(|(salt, hash)| {
                pbkdf2::verify(PBKDF2_HMAC_SHA256, ITERATIONS, &salt, pin.as_bytes(), &hash).is_ok()
            })
        })
    }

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

    pub fn set_remote_master_password(&self, password: &str) -> Result<(), DbError> {
        if password.is_empty() {
            self.conn
                .execute(
                    "DELETE FROM app_settings WHERE key=?1",
                    [MASTER_PASSWORD_SETTING_KEY],
                )
                .map_err(DbError::Write)?;
            return Ok(());
        }
        let (salt, verifier) = derive_pin(password)?;
        let value = json!({
            "salt": hex_encode(&salt),
            "verifier": hex_encode(&verifier),
        })
        .to_string();
        self.set_setting(MASTER_PASSWORD_SETTING_KEY, &value)
    }

    pub fn remote_master_password_enabled(&self) -> Result<bool, DbError> {
        Ok(self
            .get_setting(MASTER_PASSWORD_SETTING_KEY)?
            .is_some_and(|v| !v.trim().is_empty()))
    }

    /// Permite liberar o banco antes da derivação PBKDF2 da senha master.
    pub fn remote_master_password_check(
        &self,
    ) -> Result<impl FnOnce(&str) -> bool + Send + use<>, DbError> {
        let raw = self.get_setting(MASTER_PASSWORD_SETTING_KEY)?;
        let record = raw.and_then(|value| {
            let v: serde_json::Value = serde_json::from_str(&value).ok()?;
            let salt = hex_decode(v.get("salt")?.as_str()?)?;
            let hash = hex_decode(v.get("verifier")?.as_str()?)?;
            (salt.len() == 16 && hash.len() == 32).then_some((salt, hash))
        });
        Ok(move |password: &str| {
            record.is_some_and(|(salt, hash)| {
                pbkdf2::verify(
                    PBKDF2_HMAC_SHA256,
                    ITERATIONS,
                    &salt,
                    password.as_bytes(),
                    &hash,
                )
                .is_ok()
            })
        })
    }

    fn load_trusted_devices_raw(&self) -> Result<Vec<TrustedDeviceRecord>, DbError> {
        let Some(raw) = self.get_setting(TRUSTED_DEVICES_SETTING_KEY)? else {
            return Ok(Vec::new());
        };
        let Ok(serde_json::Value::Array(items)) = serde_json::from_str(&raw) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let Some(id) = item.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(token_hash) = item.get("token_hash").and_then(|v| v.as_str()) else {
                continue;
            };
            let created_at = item
                .get("created_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let last_used_at = item
                .get("last_used_at")
                .and_then(|v| v.as_str())
                .map(str::to_owned);
            out.push(TrustedDeviceRecord {
                id: id.to_owned(),
                name: name.to_owned(),
                token_hash: token_hash.to_owned(),
                created_at,
                last_used_at,
            });
        }
        Ok(out)
    }

    fn save_trusted_devices_raw(&self, list: &[TrustedDeviceRecord]) -> Result<(), DbError> {
        let arr: Vec<serde_json::Value> = list
            .iter()
            .map(|d| {
                json!({
                    "id": d.id,
                    "name": d.name,
                    "token_hash": d.token_hash,
                    "created_at": d.created_at,
                    "last_used_at": d.last_used_at,
                })
            })
            .collect();
        let serialized = serde_json::Value::Array(arr).to_string();
        self.set_setting(TRUSTED_DEVICES_SETTING_KEY, &serialized)
    }

    pub fn list_trusted_devices(&self) -> Result<Vec<TrustedDeviceRecord>, DbError> {
        self.load_trusted_devices_raw()
    }

    pub fn add_trusted_device(&self, name: &str) -> Result<(TrustedDeviceRecord, String), DbError> {
        let mut list = self.load_trusted_devices_raw()?;
        if list.len() >= MAX_TRUSTED_DEVICES {
            return Err(DbError::Credential);
        }
        let id = random_hex::<8>()?;
        let token = random_hex::<32>()?;
        let token_hash = hex_encode(&sha256_bytes(&token));
        let created_at = chrono::Utc::now().to_rfc3339();
        let record = TrustedDeviceRecord {
            id,
            name: name.trim().to_owned(),
            token_hash,
            created_at,
            last_used_at: None,
        };
        list.push(record.clone());
        self.save_trusted_devices_raw(&list)?;
        Ok((record, token))
    }

    pub fn revoke_trusted_device(&self, id: &str) -> Result<bool, DbError> {
        let mut list = self.load_trusted_devices_raw()?;
        let before = list.len();
        list.retain(|d| d.id != id);
        if list.len() == before {
            return Ok(false);
        }
        self.save_trusted_devices_raw(&list)?;
        Ok(true)
    }

    pub fn check_trusted_device_token(
        &self,
        token: &str,
    ) -> Result<Option<TrustedDeviceRecord>, DbError> {
        if token.len() < 32 {
            return Ok(None);
        }
        let candidate_hash = sha256_bytes(token);
        let list = self.load_trusted_devices_raw()?;
        for record in list {
            if let Some(stored_bytes) = hex_decode(&record.token_hash)
                && stored_bytes.len() == 32
                && ct_eq(&stored_bytes, &candidate_hash)
            {
                return Ok(Some(record));
            }
        }
        Ok(None)
    }

    pub fn touch_trusted_device(&self, id: &str) -> Result<(), DbError> {
        let mut list = self.load_trusted_devices_raw()?;
        let now = chrono::Utc::now().to_rfc3339();
        let mut changed = false;
        for record in &mut list {
            if record.id == id {
                record.last_used_at = Some(now.clone());
                changed = true;
                break;
            }
        }
        if changed {
            self.save_trusted_devices_raw(&list)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn network_pin_survives_restart_but_not_restore() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("panel.db");
        let backup = dir.path().join("backup.db");
        let db = Database::open(&path).unwrap();
        assert!(!db.network_pin_enabled().unwrap());
        db.set_network_pin("0234").unwrap();
        drop(db);
        let mut db = Database::open(&path).unwrap();
        assert!(db.network_pin_check().unwrap()("0234"));
        assert!(!db.network_pin_check().unwrap()("234"));
        db.backup_to_file(&backup).unwrap();
        db.restore_from_file(&backup).unwrap();
        assert!(!db.network_pin_enabled().unwrap());
    }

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
