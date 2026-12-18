use super::{Database, DbError, format_timestamp};
use chrono::Utc;
use op_core::{MediaItem, Setlist, SetlistSummary};

fn decode_setlist_items(json: &str) -> rusqlite::Result<Vec<MediaItem>> {
    serde_json::from_str(json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(error))
    })
}

impl Database {
    /// Salva ou atualiza uma Setlist completa com seus itens.
    pub fn save_setlist(&mut self, setlist: &Setlist) -> Result<(), DbError> {
        let tx = self.conn.transaction().map_err(DbError::Write)?;

        let items_json = serde_json::to_string(&setlist.items).map_err(DbError::SetlistEncoding)?;
        let now_str = format_timestamp(Utc::now());
        let created_at = if setlist.created_at.is_empty() {
            now_str.clone()
        } else {
            setlist.created_at.clone()
        };
        let updated_at = now_str;

        // Se estiver marcando como ativa, desmarca as outras
        if setlist.is_active {
            tx.execute("UPDATE setlists SET is_active = 0", [])
                .map_err(DbError::Write)?;
        }

        tx.execute(
            r#"
            INSERT INTO setlists (
                id, title, description, wallpaper_path, wallpaper_mode,
                items_json, is_active, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                description = excluded.description,
                wallpaper_path = excluded.wallpaper_path,
                wallpaper_mode = excluded.wallpaper_mode,
                items_json = excluded.items_json,
                is_active = excluded.is_active,
                updated_at = excluded.updated_at
            "#,
            rusqlite::params![
                setlist.id,
                setlist.title,
                setlist.description,
                setlist.wallpaper_path,
                setlist.wallpaper_mode,
                items_json,
                if setlist.is_active { 1 } else { 0 },
                created_at,
                updated_at,
            ],
        )
        .map_err(DbError::Write)?;

        tx.commit().map_err(DbError::Write)?;
        Ok(())
    }

    /// Busca uma Setlist pelo seu ID.
    pub fn get_setlist(&self, id: &str) -> Result<Option<Setlist>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                r#"
                SELECT id, title, description, wallpaper_path, wallpaper_mode,
                       items_json, is_active, created_at, updated_at
                FROM setlists
                WHERE id = ?1
                "#,
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt
            .query_map(rusqlite::params![id], |row| {
                let id: String = row.get(0)?;
                let title: String = row.get(1)?;
                let description: Option<String> = row.get(2)?;
                let wallpaper_path: Option<String> = row.get(3)?;
                let wallpaper_mode: Option<String> = row.get(4)?;
                let items_json: String = row.get(5)?;
                let is_active_int: i32 = row.get(6)?;
                let created_at: String = row.get(7)?;
                let updated_at: String = row.get(8)?;

                let items: Vec<MediaItem> = decode_setlist_items(&items_json)?;

                Ok(Setlist {
                    id,
                    title,
                    description,
                    wallpaper_path,
                    wallpaper_mode,
                    items,
                    is_active: is_active_int == 1,
                    created_at,
                    updated_at,
                })
            })
            .map_err(DbError::Read)?;

        match rows.next() {
            Some(res) => Ok(Some(res.map_err(DbError::Read)?)),
            None => Ok(None),
        }
    }

    /// Lista todas as Setlists cadastradas ordenadas por ativa e data de atualização.
    pub fn list_setlists(&self) -> Result<Vec<SetlistSummary>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                r#"
                SELECT id, title, description, wallpaper_path, wallpaper_mode,
                       items_json, is_active, updated_at
                FROM setlists
                ORDER BY is_active DESC, updated_at DESC, id ASC
                "#,
            )
            .map_err(DbError::Read)?;

        let summaries = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let title: String = row.get(1)?;
                let description: Option<String> = row.get(2)?;
                let wallpaper_path: Option<String> = row.get(3)?;
                let wallpaper_mode: Option<String> = row.get(4)?;
                let items_json: String = row.get(5)?;
                let is_active_int: i32 = row.get(6)?;
                let updated_at: String = row.get(7)?;

                let items: Vec<MediaItem> = decode_setlist_items(&items_json)?;

                Ok(SetlistSummary {
                    id,
                    title,
                    description,
                    wallpaper_path,
                    wallpaper_mode,
                    item_count: items.len(),
                    is_active: is_active_int == 1,
                    updated_at,
                })
            })
            .map_err(DbError::Read)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::Read)?;

        Ok(summaries)
    }

    /// A exclusão e a escolha da sucessora são confirmadas juntas.
    pub fn delete_setlist(&mut self, id: &str) -> Result<Option<Setlist>, DbError> {
        let tx = self.conn.unchecked_transaction().map_err(DbError::Write)?;
        if tx
            .execute("DELETE FROM setlists WHERE id=?1", [id])
            .map_err(DbError::Write)?
            == 0
        {
            return Err(DbError::SetlistNotFound);
        }
        let successor = if self.get_active_setlist()?.is_none() {
            let changed=tx.execute("UPDATE setlists SET is_active=1 WHERE id=(SELECT id FROM setlists ORDER BY updated_at DESC, id ASC LIMIT 1)",[]).map_err(DbError::Write)?;
            if changed == 0 {
                return Err(DbError::LastSetlist);
            }
            Some(self.get_active_setlist()?.ok_or(DbError::SetlistNotFound)?)
        } else {
            None
        };
        tx.commit().map_err(DbError::Write)?;
        Ok(successor)
    }

    /// Valida os itens antes de confirmar a troca.
    pub fn set_active_setlist(&mut self, id: &str) -> Result<Setlist, DbError> {
        let tx = self.conn.unchecked_transaction().map_err(DbError::Write)?;
        tx.execute("UPDATE setlists SET is_active=0 WHERE is_active=1", [])
            .map_err(DbError::Write)?;
        let affected = tx
            .execute(
                "UPDATE setlists SET is_active=1, updated_at=?2 WHERE id=?1",
                rusqlite::params![id, format_timestamp(Utc::now())],
            )
            .map_err(DbError::Write)?;
        if affected != 1 {
            return Err(DbError::SetlistNotFound);
        }
        let active = self.get_active_setlist()?.ok_or(DbError::SetlistNotFound)?;
        tx.commit().map_err(DbError::Write)?;
        Ok(active)
    }

    /// Busca a Setlist atualmente ativa.
    pub fn get_active_setlist(&self) -> Result<Option<Setlist>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                r#"
                SELECT id, title, description, wallpaper_path, wallpaper_mode,
                       items_json, is_active, created_at, updated_at
                FROM setlists
                WHERE is_active = 1
                LIMIT 1
                "#,
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let title: String = row.get(1)?;
                let description: Option<String> = row.get(2)?;
                let wallpaper_path: Option<String> = row.get(3)?;
                let wallpaper_mode: Option<String> = row.get(4)?;
                let items_json: String = row.get(5)?;
                let is_active_int: i32 = row.get(6)?;
                let created_at: String = row.get(7)?;
                let updated_at: String = row.get(8)?;

                let items: Vec<MediaItem> = decode_setlist_items(&items_json)?;

                Ok(Setlist {
                    id,
                    title,
                    description,
                    wallpaper_path,
                    wallpaper_mode,
                    items,
                    is_active: is_active_int == 1,
                    created_at,
                    updated_at,
                })
            })
            .map_err(DbError::Read)?;

        match rows.next() {
            Some(res) => Ok(Some(res.map_err(DbError::Read)?)),
            None => Ok(None),
        }
    }
}
