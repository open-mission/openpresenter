use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use op_core::{
    ActionLog, AppMeta, BibleBook, BibleSearchResult, BibleVerse, BibleVersionSummary,
    CreateActionLog, DEFAULT_LOCALE, MediaFolder, MediaItem, MonitorSelection, OutputConfig,
    OutputKind, OutputMode, OutputsConfig, SectionType, ServiceRoster, ServiceRosterItem,
    ServiceRosterSummary, SessionInfo, Setlist, SetlistSummary, Song, SongSection, SongSummary,
    TeamDepartment, TeamMember, Theme, UpsertServiceRoster, UpsertServiceRosterItem,
    UpsertTeamDepartment, UpsertTeamMember,
};
use rusqlite::{Connection, OptionalExtension};
use rusqlite_migration::{M, Migrations};
use thiserror::Error;

/// Erros da camada de banco de dados.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("não é possível excluir a última setlist")]
    LastSetlist,
    #[error("não foi possível serializar os itens da setlist")]
    SetlistEncoding(#[source] serde_json::Error),
    #[error("setlist não encontrada")]
    SetlistNotFound,
    #[error("não foi possível abrir o banco de dados")]
    Open(#[source] rusqlite::Error),
    #[error("falha ao aplicar as migrações do banco de dados")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("falha ao ler o estado do banco de dados")]
    Read(#[source] rusqlite::Error),
    #[error("falha ao gravar o estado do banco de dados")]
    Write(#[source] rusqlite::Error),
    #[error("data inválida no banco de dados: {0}")]
    InvalidTimestamp(String),
    #[error(
        "o backup possui schema ({0}) mais recente que o suportado ({1}); atualize o OpenPresenter"
    )]
    SchemaTooNew(u32, u32),
    #[error("falha na verificação de integridade do banco de dados SQLite: {0}")]
    CorruptDatabase(String),
    #[error("erro de E/S no banco de dados: {0}")]
    Io(#[from] std::io::Error),
}

fn decode_setlist_items(json: &str) -> rusqlite::Result<Vec<MediaItem>> {
    serde_json::from_str(json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(error))
    })
}

fn parse_timestamp(value: String) -> Result<DateTime<Utc>, DbError> {
    match DateTime::parse_from_rfc3339(&value) {
        Ok(dt) => Ok(dt.with_timezone(&Utc)),
        Err(_) => Err(DbError::InvalidTimestamp(value)),
    }
}

fn format_timestamp(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Conexão SQLite já migrada, com o caminho do arquivo para diagnóstico.
pub struct Database {
    conn: Connection,
    path: PathBuf,
}

impl Database {
    /// Número total de migrações registradas.
    pub const MIGRATIONS_COUNT: u32 = 14;

    /// Lista de migrações gerenciadas do banco de dados.
    pub fn migrations() -> Migrations<'static> {
        Migrations::new(vec![
            M::up(include_str!("../migrations/0001_initial.sql")),
            M::up(include_str!("../migrations/0002_output_config.sql")),
            M::up(include_str!("../migrations/0003_songs_fts.sql")),
            M::up(include_str!("../migrations/0004_setlists.sql")),
            M::up(include_str!("../migrations/0005_media_folders.sql")),
            M::up(include_str!("../migrations/0006_app_settings.sql")),
            M::up(include_str!("../migrations/0007_bibles.sql")),
            M::up(include_str!("../migrations/0008_action_logs.sql")),
            M::up(include_str!("../migrations/0009_song_tags.sql")),
            M::up(include_str!("../migrations/0010_teams.sql")),
            M::up(include_str!("../migrations/0011_team_member_role.sql")),
            M::up(include_str!(
                "../migrations/0012_team_member_remote_access.sql"
            )),
            M::up(include_str!("../migrations/0013_song_audio_url.sql")),
            M::up(include_str!("../migrations/0014_single_active_setlist.sql")),
        ])
    }

    /// Abre o banco, aplica os PRAGMAs e roda as migrações pendentes.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        let mut conn = Connection::open(path).map_err(DbError::Open)?;

        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(DbError::Open)?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(DbError::Open)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(DbError::Open)?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(DbError::Open)?;

        let migrations = Self::migrations();
        migrations
            .to_latest(&mut conn)
            .map_err(DbError::Migration)?;

        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Exporta o banco de dados atual para um arquivo destino de forma atômica
    /// e consistente usando a SQLite Online Backup API.
    pub fn backup_to_file(&self, target_path: &Path) -> Result<(), DbError> {
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if target_path.exists() {
            let _ = std::fs::remove_file(target_path);
        }

        let mut dst = Connection::open(target_path).map_err(DbError::Open)?;
        let backup = rusqlite::backup::Backup::new(&self.conn, &mut dst).map_err(DbError::Write)?;
        backup
            .run_to_completion(100, Duration::from_millis(5), None)
            .map_err(DbError::Write)?;
        Ok(())
    }

    /// Restaura o banco de dados a partir de um arquivo SQLite de backup.
    /// Valida integridade via `PRAGMA integrity_check`, checa versão do schema,
    /// transfere as páginas atomicamente para a conexão ativa via SQLite Online Backup API
    /// e aplica as migrações pendentes.
    pub fn restore_from_file(&mut self, source_path: &Path) -> Result<(), DbError> {
        let mut src = Connection::open(source_path).map_err(DbError::Open)?;

        // 1. Verifica integridade física do SQLite do backup
        let check: String = src
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(DbError::Read)?;
        if check != "ok" {
            return Err(DbError::CorruptDatabase(check));
        }

        // 2. Checa versão de schema do arquivo de backup
        let src_version: i64 = src
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(DbError::Read)?;
        if (src_version as u32) > Self::MIGRATIONS_COUNT {
            return Err(DbError::SchemaTooNew(
                src_version as u32,
                Self::MIGRATIONS_COUNT,
            ));
        }

        // 3. Aplica migrações na origem temporária se for necessário, para garantir compatibilidade
        let migrations = Self::migrations();
        migrations.to_latest(&mut src).map_err(DbError::Migration)?;

        // 4. Transfere os dados para a conexão ativa via SQLite Backup API
        {
            let backup =
                rusqlite::backup::Backup::new(&src, &mut self.conn).map_err(DbError::Write)?;
            backup
                .run_to_completion(100, Duration::from_millis(5), None)
                .map_err(DbError::Write)?;
        }

        // 5. Garante PRAGMAs ativos na conexão principal
        self.conn
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(DbError::Open)?;
        self.conn
            .pragma_update(None, "synchronous", "NORMAL")
            .map_err(DbError::Open)?;
        self.conn
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(DbError::Open)?;

        Ok(())
    }

    /// Contagem total de músicas no catálogo.
    pub fn count_songs(&self) -> Result<usize, DbError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM songs", [], |row| row.get(0))
            .unwrap_or(0);
        Ok(count as usize)
    }

    /// Contagem total de setlists cadastradas.
    pub fn count_setlists(&self) -> Result<usize, DbError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM setlists", [], |row| row.get(0))
            .unwrap_or(0);
        Ok(count as usize)
    }

    /// Contagem total de voluntários/membros da equipe.
    pub fn count_team_members(&self) -> Result<usize, DbError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM team_members", [], |row| row.get(0))
            .unwrap_or(0);
        Ok(count as usize)
    }

    /// Contagem total de módulos de bíblias cadastrados.
    pub fn count_bibles(&self) -> Result<usize, DbError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM bibles", [], |row| row.get(0))
            .unwrap_or(0);
        Ok(count as usize)
    }

    /// Versão atual do schema, controlada por `PRAGMA user_version`.
    pub fn schema_version(&self) -> Result<u32, DbError> {
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(DbError::Read)?;
        Ok(version as u32)
    }

    /// Caminho do arquivo de banco aberto.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Lê o estado persistido, se já existir.
    fn load_meta(&self) -> Result<Option<AppMeta>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT app_version, first_run_at, last_run_at, theme, locale, updated_at
                 FROM app_meta WHERE id = 1",
            )
            .map_err(DbError::Read)?;
        let mut rows = stmt.query([]).map_err(DbError::Read)?;

        let Some(row) = rows.next().map_err(DbError::Read)? else {
            return Ok(None);
        };

        let app_version: String = row.get(0).map_err(DbError::Read)?;
        let first_run_at = parse_timestamp(row.get(1).map_err(DbError::Read)?)?;
        let last_run_at = parse_timestamp(row.get(2).map_err(DbError::Read)?)?;
        let theme_value: String = row.get(3).map_err(DbError::Read)?;
        let locale: String = row.get(4).map_err(DbError::Read)?;
        let updated_at = parse_timestamp(row.get(5).map_err(DbError::Read)?)?;

        Ok(Some(AppMeta {
            app_version,
            first_run_at,
            last_run_at,
            // Uma preferência de tema desconhecida não deve impedir a abertura;
            // nesse caso, volta ao padrão do sistema.
            theme: Theme::from_db_str(&theme_value).unwrap_or_default(),
            locale,
            updated_at,
        }))
    }

    /// Registra a sessão atual, preservando a primeira execução e as preferências.
    pub fn begin_session(
        &self,
        app_version: &str,
        now: DateTime<Utc>,
    ) -> Result<SessionInfo, DbError> {
        let previous = self.load_meta()?;
        let previous_last_run_at = previous.as_ref().map(|meta| meta.last_run_at);
        let first_run_at = previous.as_ref().map_or(now, |meta| meta.first_run_at);
        let theme = previous.as_ref().map_or(Theme::System, |meta| meta.theme);
        let locale = previous
            .as_ref()
            .map_or_else(|| DEFAULT_LOCALE.to_string(), |meta| meta.locale.clone());

        let first_run_at_text = format_timestamp(first_run_at);
        let last_run_at_text = format_timestamp(now);
        let updated_at_text = format_timestamp(now);

        let current = AppMeta {
            app_version: app_version.to_string(),
            first_run_at,
            last_run_at: now,
            theme,
            locale,
            updated_at: now,
        };

        self.conn
            .execute(
                "INSERT INTO app_meta (id, app_version, first_run_at, last_run_at, theme, locale, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                     app_version = excluded.app_version,
                     last_run_at = excluded.last_run_at,
                     theme = excluded.theme,
                     locale = excluded.locale,
                     updated_at = excluded.updated_at",
                rusqlite::params![
                    &current.app_version,
                    &first_run_at_text,
                    &last_run_at_text,
                    current.theme.as_str(),
                    &current.locale,
                    &updated_at_text,
                ],
            )
            .map_err(DbError::Write)?;

        Ok(SessionInfo {
            current,
            previous_last_run_at,
        })
    }

    /// Lê a configuração das saídas, preenchendo ausências com os padrões.
    pub fn load_outputs(&self) -> Result<OutputsConfig, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT output, enabled, monitor_key, monitor_name, mode
                 FROM output_config",
            )
            .map_err(DbError::Read)?;
        let mut rows = stmt.query([]).map_err(DbError::Read)?;
        let mut outputs = OutputsConfig::default();

        while let Some(row) = rows.next().map_err(DbError::Read)? {
            let output_value: String = row.get(0).map_err(DbError::Read)?;
            // Linhas com saída desconhecida não devem impedir a abertura.
            let Some(kind) = OutputKind::from_db_str(&output_value) else {
                continue;
            };
            let enabled: i64 = row.get(1).map_err(DbError::Read)?;
            let monitor_key: String = row.get(2).map_err(DbError::Read)?;
            let monitor_name: String = row.get(3).map_err(DbError::Read)?;
            let mode_value: String = row.get(4).map_err(DbError::Read)?;

            let config = outputs.get_mut(kind);
            config.enabled = enabled != 0;
            // Valores inválidos, possíveis apenas por edição manual, caem para Auto.
            config.monitor = MonitorSelection::from_db_key(&monitor_key, monitor_name);
            config.mode = OutputMode::from_db_str(&mode_value).unwrap_or_default();
        }

        Ok(outputs)
    }

    /// Grava a configuração de uma saída, preservando a outra.
    pub fn save_output(&self, config: &OutputConfig, now: DateTime<Utc>) -> Result<(), DbError> {
        let monitor_name = match &config.monitor {
            MonitorSelection::Display { name, .. } => name.as_str(),
            MonitorSelection::Auto | MonitorSelection::Primary => "",
        };
        let enabled = i64::from(config.enabled);

        self.conn
            .execute(
                "INSERT INTO output_config (output, enabled, monitor_key, monitor_name, mode, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(output) DO UPDATE SET
                     enabled = excluded.enabled,
                     monitor_key = excluded.monitor_key,
                     monitor_name = excluded.monitor_name,
                     mode = excluded.mode,
                     updated_at = excluded.updated_at",
                rusqlite::params![
                    config.kind.as_str(),
                    enabled,
                    config.monitor.as_db_key(),
                    monitor_name,
                    config.mode.as_str(),
                    format_timestamp(now),
                ],
            )
            .map_err(DbError::Write)?;

        Ok(())
    }

    /// Salva uma música no banco, inserindo metadados, seções, linhas e atualizando o índice FTS5.
    pub fn save_song(&self, song: &Song, now: DateTime<Utc>) -> Result<(), DbError> {
        let tx = self.conn.unchecked_transaction().map_err(DbError::Write)?;

        let now_str = format_timestamp(now);

        tx.execute(
            "INSERT INTO songs (id, title, artist, album, composer, song_key, bpm, lyrics_raw, audio_url, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
             ON CONFLICT(id) DO UPDATE SET
                 title = excluded.title,
                 artist = excluded.artist,
                 album = excluded.album,
                 composer = excluded.composer,
                 song_key = excluded.song_key,
                 bpm = excluded.bpm,
                 lyrics_raw = excluded.lyrics_raw,
                 audio_url = excluded.audio_url,
                 updated_at = excluded.updated_at",
            rusqlite::params![
                song.id,
                song.title,
                song.artist,
                song.album.as_deref().unwrap_or(""),
                song.composer.as_deref().unwrap_or(""),
                song.song_key.as_deref().unwrap_or(""),
                song.bpm,
                song.lyrics_raw,
                song.audio_url.as_deref().unwrap_or(""),
                now_str,
            ],
        )
        .map_err(DbError::Write)?;

        // Remove seções e letras antigas
        tx.execute(
            "DELETE FROM song_sections WHERE song_id = ?1",
            rusqlite::params![song.id],
        )
        .map_err(DbError::Write)?;
        tx.execute(
            "DELETE FROM song_lyrics WHERE song_id = ?1",
            rusqlite::params![song.id],
        )
        .map_err(DbError::Write)?;
        tx.execute(
            "DELETE FROM song_tags WHERE song_id = ?1",
            rusqlite::params![song.id],
        )
        .map_err(DbError::Write)?;

        for tag in &song.tags {
            let clean_tag = tag.trim();
            if !clean_tag.is_empty() {
                tx.execute(
                    "INSERT OR IGNORE INTO song_tags (song_id, tag) VALUES (?1, ?2)",
                    rusqlite::params![song.id, clean_tag],
                )
                .map_err(DbError::Write)?;
            }
        }

        // Insere seções e linhas
        let mut full_lyrics = String::new();
        for (sec_pos, section) in song.sections.iter().enumerate() {
            let sec_type_str = section.section_type.map(|t| t.as_str());
            tx.execute(
                "INSERT INTO song_sections (song_id, position, section_type, label) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![song.id, sec_pos as i64, sec_type_str, section.label],
            )
            .map_err(DbError::Write)?;

            for (line_pos, line) in section.lines.iter().enumerate() {
                tx.execute(
                    "INSERT INTO song_lyrics (song_id, section_position, line_position, line) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![song.id, sec_pos as i64, line_pos as i64, line],
                )
                .map_err(DbError::Write)?;

                if !full_lyrics.is_empty() {
                    full_lyrics.push(' ');
                }
                full_lyrics.push_str(line);
            }
        }

        if full_lyrics.is_empty() && !song.lyrics_raw.is_empty() {
            full_lyrics = song.lyrics_raw.clone();
        }

        // Atualiza a tabela virtual FTS5
        tx.execute(
            "DELETE FROM songs_fts WHERE song_id = ?1",
            rusqlite::params![song.id],
        )
        .map_err(DbError::Write)?;
        tx.execute(
            "INSERT INTO songs_fts (song_id, title, artist, lyrics) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![song.id, song.title, song.artist, full_lyrics],
        )
        .map_err(DbError::Write)?;

        tx.commit().map_err(DbError::Write)?;
        Ok(())
    }

    /// Salva um lote de músicas em uma única transação atômica.
    pub fn save_songs_batch(&self, songs: &[Song], now: DateTime<Utc>) -> Result<(), DbError> {
        let tx = self.conn.unchecked_transaction().map_err(DbError::Write)?;
        let now_str = format_timestamp(now);

        for song in songs {
            tx.execute(
                "INSERT INTO songs (id, title, artist, album, composer, song_key, bpm, lyrics_raw, audio_url, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                     title = excluded.title,
                     artist = excluded.artist,
                     album = excluded.album,
                     composer = excluded.composer,
                     song_key = excluded.song_key,
                     bpm = excluded.bpm,
                     lyrics_raw = excluded.lyrics_raw,
                     audio_url = excluded.audio_url,
                     updated_at = excluded.updated_at",
                rusqlite::params![
                    song.id,
                    song.title,
                    song.artist,
                    song.album.as_deref().unwrap_or(""),
                    song.composer.as_deref().unwrap_or(""),
                    song.song_key.as_deref().unwrap_or(""),
                    song.bpm,
                    song.lyrics_raw,
                    song.audio_url.as_deref().unwrap_or(""),
                    now_str,
                ],
            )
            .map_err(DbError::Write)?;

            tx.execute(
                "DELETE FROM song_sections WHERE song_id = ?1",
                rusqlite::params![song.id],
            )
            .map_err(DbError::Write)?;
            tx.execute(
                "DELETE FROM song_lyrics WHERE song_id = ?1",
                rusqlite::params![song.id],
            )
            .map_err(DbError::Write)?;
            tx.execute(
                "DELETE FROM song_tags WHERE song_id = ?1",
                rusqlite::params![song.id],
            )
            .map_err(DbError::Write)?;

            for tag in &song.tags {
                let clean_tag = tag.trim();
                if !clean_tag.is_empty() {
                    tx.execute(
                        "INSERT OR IGNORE INTO song_tags (song_id, tag) VALUES (?1, ?2)",
                        rusqlite::params![song.id, clean_tag],
                    )
                    .map_err(DbError::Write)?;
                }
            }

            let mut full_lyrics = String::new();
            for (sec_pos, section) in song.sections.iter().enumerate() {
                let sec_type_str = section.section_type.map(|t| t.as_str());
                tx.execute(
                    "INSERT INTO song_sections (song_id, position, section_type, label) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![song.id, sec_pos as i64, sec_type_str, section.label],
                )
                .map_err(DbError::Write)?;

                for (line_pos, line) in section.lines.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO song_lyrics (song_id, section_position, line_position, line) VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![song.id, sec_pos as i64, line_pos as i64, line],
                    )
                    .map_err(DbError::Write)?;

                    if !full_lyrics.is_empty() {
                        full_lyrics.push(' ');
                    }
                    full_lyrics.push_str(line);
                }
            }

            if full_lyrics.is_empty() && !song.lyrics_raw.is_empty() {
                full_lyrics = song.lyrics_raw.clone();
            }

            tx.execute(
                "DELETE FROM songs_fts WHERE song_id = ?1",
                rusqlite::params![song.id],
            )
            .map_err(DbError::Write)?;
            tx.execute(
                "INSERT INTO songs_fts (song_id, title, artist, lyrics) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![song.id, song.title, song.artist, full_lyrics],
            )
            .map_err(DbError::Write)?;
        }

        tx.commit().map_err(DbError::Write)?;
        Ok(())
    }

    /// Busca uma música pelo ID, reconstruindo suas seções e linhas.
    pub fn get_song(&self, id: &str) -> Result<Option<Song>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT title, artist, album, composer, song_key, bpm, lyrics_raw, audio_url
                 FROM songs WHERE id = ?1",
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt.query(rusqlite::params![id]).map_err(DbError::Read)?;
        let Some(row) = rows.next().map_err(DbError::Read)? else {
            return Ok(None);
        };

        let title: String = row.get(0).map_err(DbError::Read)?;
        let artist: String = row.get(1).map_err(DbError::Read)?;
        let album: Option<String> = row.get(2).map_err(DbError::Read)?;
        let composer: Option<String> = row.get(3).map_err(DbError::Read)?;
        let song_key: Option<String> = row.get(4).map_err(DbError::Read)?;
        let bpm: Option<i32> = row.get(5).map_err(DbError::Read)?;
        let lyrics_raw: String = row.get(6).map_err(DbError::Read)?;
        let audio_url: Option<String> = row.get(7).map_err(DbError::Read)?;

        // Carrega seções
        let mut sec_stmt = self
            .conn
            .prepare(
                "SELECT position, section_type, label FROM song_sections
                 WHERE song_id = ?1 ORDER BY position",
            )
            .map_err(DbError::Read)?;
        let sec_rows = sec_stmt
            .query_map(rusqlite::params![id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(DbError::Read)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::Read)?;

        let mut sections = Vec::new();
        for (sec_pos, sec_type_opt, label) in sec_rows {
            let section_type = sec_type_opt.and_then(|st| SectionType::from_label(&st));
            let mut line_stmt = self
                .conn
                .prepare(
                    "SELECT line FROM song_lyrics
                     WHERE song_id = ?1 AND section_position = ?2
                     ORDER BY line_position",
                )
                .map_err(DbError::Read)?;
            let lines = line_stmt
                .query_map(rusqlite::params![id, sec_pos], |r| r.get::<_, String>(0))
                .map_err(DbError::Read)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(DbError::Read)?;

            sections.push(SongSection {
                section_type,
                label,
                lines,
            });
        }

        let mut tag_stmt = self
            .conn
            .prepare("SELECT tag FROM song_tags WHERE song_id = ?1 ORDER BY tag ASC")
            .map_err(DbError::Read)?;
        let tags = tag_stmt
            .query_map(rusqlite::params![id], |r| r.get::<_, String>(0))
            .map_err(DbError::Read)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::Read)?;

        Ok(Some(Song {
            id: id.to_string(),
            title,
            artist,
            album: album.filter(|s| !s.is_empty()),
            composer: composer.filter(|s| !s.is_empty()),
            song_key: song_key.filter(|s| !s.is_empty()),
            bpm,
            sections,
            lyrics_raw,
            tags,
            audio_url: audio_url.filter(|s| !s.is_empty()),
        }))
    }

    /// Retorna todas as tags distintas cadastradas no catálogo de músicas.
    pub fn list_all_song_tags(&self) -> Result<Vec<String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT tag FROM song_tags ORDER BY tag COLLATE NOCASE ASC")
            .map_err(DbError::Read)?;
        let tags = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(DbError::Read)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::Read)?;
        Ok(tags)
    }

    /// Pesquisa músicas usando SQLite FTS5 por título, artista e trechos de letra.
    pub fn search_songs(&self, query: &str) -> Result<Vec<SongSummary>, DbError> {
        let clean = query.trim();
        let parse_tags = |raw: Option<String>| -> Vec<String> {
            raw.map(|s| {
                s.split("|||")
                    .filter(|t| !t.is_empty())
                    .map(|t| t.to_string())
                    .collect()
            })
            .unwrap_or_default()
        };

        if clean.is_empty() {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT s.id, s.title, s.artist, s.song_key, s.bpm, s.composer, s.album,
                            (SELECT GROUP_CONCAT(tag, '|||') FROM song_tags WHERE song_id = s.id),
                            s.audio_url
                     FROM songs s ORDER BY s.title COLLATE NOCASE ASC",
                )
                .map_err(DbError::Read)?;
            let summaries = stmt
                .query_map([], |r| {
                    let tags_raw: Option<String> = r.get(7)?;
                    let audio_url: Option<String> = r.get(8)?;
                    Ok(SongSummary {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        song_key: r.get(3)?,
                        bpm: r.get(4)?,
                        composer: r.get(5)?,
                        album: r.get(6)?,
                        preview_snippet: None,
                        tags: parse_tags(tags_raw),
                        audio_url: audio_url.filter(|s| !s.is_empty()),
                    })
                })
                .map_err(DbError::Read)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(DbError::Read)?;
            return Ok(summaries);
        }

        // Tenta buscar via FTS5 MATCH
        let fts_query = format!("\"{}\"*", clean.replace('"', "\"\""));
        let fts_sql = "SELECT s.id, s.title, s.artist, s.song_key, s.bpm, s.composer, s.album,
                              snippet(songs_fts, 3, '<b>', '</b>', '...', 8),
                              (SELECT GROUP_CONCAT(tag, '|||') FROM song_tags WHERE song_id = s.id),
                              s.audio_url
                       FROM songs_fts f
                       JOIN songs s ON s.id = f.song_id
                       WHERE songs_fts MATCH ?1
                       ORDER BY rank
                       LIMIT 1000";

        if let Ok(mut stmt) = self.conn.prepare(fts_sql)
            && let Ok(summaries) = stmt.query_map(rusqlite::params![fts_query], |r| {
                let tags_raw: Option<String> = r.get(8)?;
                let audio_url: Option<String> = r.get(9)?;
                Ok(SongSummary {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    song_key: r.get(3)?,
                    bpm: r.get(4)?,
                    composer: r.get(5)?,
                    album: r.get(6)?,
                    preview_snippet: r.get(7)?,
                    tags: parse_tags(tags_raw),
                    audio_url: audio_url.filter(|s| !s.is_empty()),
                })
            })
        {
            let list = summaries.filter_map(Result::ok).collect::<Vec<_>>();
            if !list.is_empty() {
                return Ok(list);
            }
        }

        // Fallback para LIKE se FTS5 não trouxer resultados ou termo for parcial
        let pattern = format!(
            "%{}%",
            clean
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let mut fallback_stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.title, s.artist, s.song_key, s.bpm, s.composer, s.album,
                        (SELECT GROUP_CONCAT(tag, '|||') FROM song_tags WHERE song_id = s.id),
                        s.audio_url
                 FROM songs s
                 WHERE s.title LIKE ?1 ESCAPE '\\'
                    OR s.artist LIKE ?1 ESCAPE '\\'
                    OR s.lyrics_raw LIKE ?1 ESCAPE '\\'
                 ORDER BY s.title COLLATE NOCASE ASC LIMIT 1000",
            )
            .map_err(DbError::Read)?;

        let list = fallback_stmt
            .query_map(rusqlite::params![pattern], |r| {
                let tags_raw: Option<String> = r.get(7)?;
                let audio_url: Option<String> = r.get(8)?;
                Ok(SongSummary {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    song_key: r.get(3)?,
                    bpm: r.get(4)?,
                    composer: r.get(5)?,
                    album: r.get(6)?,
                    preview_snippet: None,
                    tags: parse_tags(tags_raw),
                    audio_url: audio_url.filter(|s| !s.is_empty()),
                })
            })
            .map_err(DbError::Read)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::Read)?;

        Ok(list)
    }

    /// Remove uma música do banco e do índice FTS5.
    pub fn delete_song(&self, id: &str) -> Result<bool, DbError> {
        let count = self
            .conn
            .execute("DELETE FROM songs WHERE id = ?1", rusqlite::params![id])
            .map_err(DbError::Write)?;
        let _ = self.conn.execute(
            "DELETE FROM songs_fts WHERE song_id = ?1",
            rusqlite::params![id],
        );
        Ok(count > 0)
    }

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

    /// Lista todas as pastas de mídias cadastradas.
    pub fn list_media_folders(&self) -> Result<Vec<MediaFolder>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                r#"
                SELECT id, name, path, kind, created_at
                FROM media_folders
                ORDER BY name ASC
                "#,
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map([], |row| {
                Ok(MediaFolder {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                    kind: row.get(3)?,
                    created_at: row.get(4)?,
                    subfolders: Vec::new(),
                })
            })
            .map_err(DbError::Read)?;

        let mut folders = Vec::new();
        for r in rows {
            folders.push(r.map_err(DbError::Read)?);
        }
        Ok(folders)
    }

    /// Salva ou atualiza uma pasta de mídias.
    pub fn save_media_folder(&self, folder: &MediaFolder) -> Result<(), DbError> {
        self.conn
            .execute(
                r#"
                INSERT INTO media_folders (id, name, path, kind, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    path = excluded.path,
                    kind = excluded.kind
                "#,
                rusqlite::params![
                    folder.id,
                    folder.name,
                    folder.path,
                    folder.kind,
                    folder.created_at,
                ],
            )
            .map_err(DbError::Write)?;
        Ok(())
    }

    /// Remove uma pasta de mídias pelo ID.
    pub fn delete_media_folder(&self, id: &str) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute(
                "DELETE FROM media_folders WHERE id = ?1",
                rusqlite::params![id],
            )
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }

    /// Obtém uma configuração persistida pela chave.
    pub fn get_setting(&self, key: &str) -> Result<Option<String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM app_settings WHERE key = ?1")
            .map_err(DbError::Read)?;
        let mut rows = stmt.query(rusqlite::params![key]).map_err(DbError::Read)?;
        if let Some(row) = rows.next().map_err(DbError::Read)? {
            let val: String = row.get(0).map_err(DbError::Read)?;
            Ok(Some(val))
        } else {
            Ok(None)
        }
    }

    /// Salva ou atualiza uma configuração pela chave.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), DbError> {
        let now = format_timestamp(Utc::now());
        self.conn
            .execute(
                r#"
                INSERT INTO app_settings (key, value, updated_at)
                VALUES (?1, ?2, ?3)
                ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    updated_at = excluded.updated_at
                "#,
                rusqlite::params![key, value, now],
            )
            .map_err(DbError::Write)?;
        Ok(())
    }

    /// Lista todas as configurações salvas.
    pub fn list_settings(&self) -> Result<Vec<(String, String)>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM app_settings ORDER BY key ASC")
            .map_err(DbError::Read)?;
        let rows = stmt
            .query_map([], |row| {
                let k: String = row.get(0)?;
                let v: String = row.get(1)?;
                Ok((k, v))
            })
            .map_err(DbError::Read)?;

        let mut res = Vec::new();
        for r in rows {
            res.push(r.map_err(DbError::Read)?);
        }
        Ok(res)
    }

    /// Lista todas as versões da Bíblia registradas.
    pub fn list_bibles(&self) -> Result<Vec<BibleVersionSummary>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, abbreviation, filename, is_default, created_at, updated_at
                 FROM bibles ORDER BY is_default DESC, name ASC",
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map([], |row| {
                let is_default_int: i32 = row.get(4)?;
                Ok(BibleVersionSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    abbreviation: row.get(2)?,
                    filename: row.get(3)?,
                    is_default: is_default_int == 1,
                    book_count: 0,
                    verse_count: 0,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })
            .map_err(DbError::Read)?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(DbError::Read)?);
        }
        Ok(list)
    }

    /// Obtém uma versão da Bíblia pelo ID.
    pub fn get_bible(&self, id: &str) -> Result<Option<BibleVersionSummary>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, abbreviation, filename, is_default, created_at, updated_at
                 FROM bibles WHERE id = ?1",
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt.query(rusqlite::params![id]).map_err(DbError::Read)?;
        if let Some(row) = rows.next().map_err(DbError::Read)? {
            let is_default_int: i32 = row.get(4).map_err(DbError::Read)?;
            Ok(Some(BibleVersionSummary {
                id: row.get(0).map_err(DbError::Read)?,
                name: row.get(1).map_err(DbError::Read)?,
                abbreviation: row.get(2).map_err(DbError::Read)?,
                filename: row.get(3).map_err(DbError::Read)?,
                is_default: is_default_int == 1,
                book_count: 0,
                verse_count: 0,
                created_at: row.get(5).map_err(DbError::Read)?,
                updated_at: row.get(6).map_err(DbError::Read)?,
            }))
        } else {
            Ok(None)
        }
    }

    /// Obtém a versão padrão da Bíblia (ou a primeira existente).
    pub fn get_default_bible(&self) -> Result<Option<BibleVersionSummary>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, abbreviation, filename, is_default, created_at, updated_at
                 FROM bibles ORDER BY is_default DESC, name ASC LIMIT 1",
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt.query([]).map_err(DbError::Read)?;
        if let Some(row) = rows.next().map_err(DbError::Read)? {
            let is_default_int: i32 = row.get(4).map_err(DbError::Read)?;
            Ok(Some(BibleVersionSummary {
                id: row.get(0).map_err(DbError::Read)?,
                name: row.get(1).map_err(DbError::Read)?,
                abbreviation: row.get(2).map_err(DbError::Read)?,
                filename: row.get(3).map_err(DbError::Read)?,
                is_default: is_default_int == 1,
                book_count: 0,
                verse_count: 0,
                created_at: row.get(5).map_err(DbError::Read)?,
                updated_at: row.get(6).map_err(DbError::Read)?,
            }))
        } else {
            Ok(None)
        }
    }

    /// Salva ou atualiza uma versão da Bíblia.
    pub fn save_bible(&mut self, bible: &BibleVersionSummary) -> Result<(), DbError> {
        let is_default_int = if bible.is_default { 1 } else { 0 };

        // Se esta versão for padrão, desmarca as outras
        if bible.is_default {
            self.conn
                .execute("UPDATE bibles SET is_default = 0", [])
                .map_err(DbError::Write)?;
        }

        self.conn
            .execute(
                r#"
                INSERT INTO bibles (id, name, abbreviation, filename, is_default, created_at, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    abbreviation = excluded.abbreviation,
                    filename = excluded.filename,
                    is_default = excluded.is_default,
                    updated_at = excluded.updated_at
                "#,
                rusqlite::params![
                    bible.id,
                    bible.name,
                    bible.abbreviation,
                    bible.filename,
                    is_default_int,
                    bible.created_at,
                    bible.updated_at,
                ],
            )
            .map_err(DbError::Write)?;
        Ok(())
    }

    /// Atualiza nome, abreviação e padrão de uma Bíblia.
    pub fn update_bible(
        &mut self,
        id: &str,
        name: &str,
        abbreviation: &str,
        is_default: bool,
    ) -> Result<bool, DbError> {
        let now = format_timestamp(Utc::now());
        if is_default {
            self.conn
                .execute("UPDATE bibles SET is_default = 0", [])
                .map_err(DbError::Write)?;
        }
        let is_default_int = if is_default { 1 } else { 0 };

        let affected = self
            .conn
            .execute(
                "UPDATE bibles SET name = ?1, abbreviation = ?2, is_default = ?3, updated_at = ?4 WHERE id = ?5",
                rusqlite::params![name, abbreviation, is_default_int, now, id],
            )
            .map_err(DbError::Write)?;

        Ok(affected > 0)
    }

    /// Define uma Bíblia como padrão.
    pub fn set_default_bible(&mut self, id: &str) -> Result<bool, DbError> {
        let now = format_timestamp(Utc::now());
        self.conn
            .execute("UPDATE bibles SET is_default = 0", [])
            .map_err(DbError::Write)?;

        let affected = self
            .conn
            .execute(
                "UPDATE bibles SET is_default = 1, updated_at = ?1 WHERE id = ?2",
                rusqlite::params![now, id],
            )
            .map_err(DbError::Write)?;

        Ok(affected > 0)
    }

    /// Remove uma versão da Bíblia do banco.
    pub fn delete_bible(&mut self, id: &str) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute("DELETE FROM bibles WHERE id = ?1", rusqlite::params![id])
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }

    /// Insere um novo registro de log de ação no histórico auditável.
    pub fn insert_action_log(&mut self, log: &CreateActionLog) -> Result<ActionLog, DbError> {
        self.insert_action_log_at(log, chrono::Local::now().to_rfc3339())
    }

    pub fn insert_action_log_at(
        &mut self,
        log: &CreateActionLog,
        timestamp: String,
    ) -> Result<ActionLog, DbError> {
        self.conn
            .execute(
                "INSERT INTO action_logs (timestamp, action, category, details, instance_id, client_type, device_info, ip_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    timestamp,
                    log.action,
                    log.category,
                    log.details,
                    log.instance_id,
                    log.client_type,
                    log.device_info,
                    log.ip_address,
                ],
            )
            .map_err(DbError::Write)?;

        let id = self.conn.last_insert_rowid();

        Ok(ActionLog {
            id,
            timestamp,
            action: log.action.clone(),
            category: log.category.clone(),
            details: log.details.clone(),
            instance_id: log.instance_id.clone(),
            client_type: log.client_type.clone(),
            device_info: log.device_info.clone(),
            ip_address: log.ip_address.clone(),
        })
    }

    /// Retorna os logs de ações mais recentes, com paginação e filtro opcional por categoria.
    pub fn list_action_logs(
        &self,
        limit: usize,
        offset: usize,
        category: Option<&str>,
    ) -> Result<Vec<ActionLog>, DbError> {
        let mut sql = String::from(
            "SELECT id, timestamp, action, category, details, instance_id, client_type, device_info, ip_address
             FROM action_logs",
        );
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(cat) = category
            && !cat.trim().is_empty()
            && cat != "all"
        {
            sql.push_str(" WHERE category = ?");
            params.push(Box::new(cat.to_string()));
        }

        sql.push_str(" ORDER BY id DESC LIMIT ? OFFSET ?");
        params.push(Box::new(limit as i64));
        params.push(Box::new(offset as i64));

        let params_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let mut stmt = self.conn.prepare(&sql).map_err(DbError::Read)?;

        let logs = stmt
            .query_map(params_refs.as_slice(), |row| {
                Ok(ActionLog {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    action: row.get(2)?,
                    category: row.get(3)?,
                    details: row.get(4)?,
                    instance_id: row.get(5)?,
                    client_type: row.get(6)?,
                    device_info: row.get(7)?,
                    ip_address: row.get(8)?,
                })
            })
            .map_err(DbError::Read)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::Read)?;

        Ok(logs)
    }

    /// Limpa todo o histórico de logs auditáveis.
    pub fn clear_action_logs(&mut self) -> Result<(), DbError> {
        self.conn
            .execute("DELETE FROM action_logs", [])
            .map_err(DbError::Write)?;
        Ok(())
    }

    // ==========================================
    // MÓDULO TEAMS (DEPARTAMENTOS, MEMBROS, ESCALAS)
    // ==========================================

    /// Retorna todos os departamentos cadastrados, ordenados por prioridade e nome.
    pub fn list_team_departments(&self) -> Result<Vec<TeamDepartment>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, color, icon, display_order, created_at, updated_at
                 FROM team_departments ORDER BY display_order ASC, name ASC",
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map([], |row| {
                Ok(TeamDepartment {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    color: row.get(3)?,
                    icon: row.get(4)?,
                    display_order: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(DbError::Read)?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(DbError::Read)?);
        }
        Ok(list)
    }

    /// Retorna um departamento específico pelo identificador.
    pub fn get_team_department(&self, id: &str) -> Result<Option<TeamDepartment>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, description, color, icon, display_order, created_at, updated_at
                 FROM team_departments WHERE id = ?1",
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt
            .query_map([id], |row| {
                Ok(TeamDepartment {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    color: row.get(3)?,
                    icon: row.get(4)?,
                    display_order: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                })
            })
            .map_err(DbError::Read)?;

        if let Some(r) = rows.next() {
            Ok(Some(r.map_err(DbError::Read)?))
        } else {
            Ok(None)
        }
    }

    /// Cria ou atualiza um departamento.
    pub fn save_team_department(
        &mut self,
        id: &str,
        data: &UpsertTeamDepartment,
    ) -> Result<TeamDepartment, DbError> {
        let now_str = format_timestamp(Utc::now());
        let color = data.color.clone().unwrap_or_else(|| "#3b82f6".into());
        let icon = data.icon.clone().unwrap_or_else(|| "Users".into());
        let display_order = data.display_order.unwrap_or(0);

        self.conn
            .execute(
                r#"
                INSERT INTO team_departments (id, name, description, color, icon, display_order, created_at, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    description = excluded.description,
                    color = excluded.color,
                    icon = excluded.icon,
                    display_order = excluded.display_order,
                    updated_at = excluded.updated_at
                "#,
                rusqlite::params![id, data.name, data.description, color, icon, display_order, now_str],
            )
            .map_err(DbError::Write)?;

        self.get_team_department(id)?
            .ok_or_else(|| DbError::Read(rusqlite::Error::QueryReturnedNoRows))
    }

    /// Exclui um departamento pelo identificador.
    pub fn delete_team_department(&mut self, id: &str) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute("DELETE FROM team_departments WHERE id = ?1", [id])
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }

    /// Lista os membros cadastrados na equipe de mídia.
    pub fn list_team_members(&self, include_inactive: bool) -> Result<Vec<TeamMember>, DbError> {
        let sql = if include_inactive {
            "SELECT id, name, phone, email, avatar_url, color, role, can_control_remote, pin, notes, is_active, created_at, updated_at
             FROM team_members ORDER BY name ASC"
        } else {
            "SELECT id, name, phone, email, avatar_url, color, role, can_control_remote, pin, notes, is_active, created_at, updated_at
             FROM team_members WHERE is_active = 1 ORDER BY name ASC"
        };

        let mut stmt = self.conn.prepare(sql).map_err(DbError::Read)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)? == 1,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, i64>(10)? == 1,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                ))
            })
            .map_err(DbError::Read)?;

        let mut members = Vec::new();
        for r in rows {
            let (
                id,
                name,
                phone,
                email,
                avatar_url,
                color,
                role,
                can_control_remote,
                pin,
                notes,
                is_active,
                created_at,
                updated_at,
            ) = r.map_err(DbError::Read)?;

            let mut dept_stmt = self
                .conn
                .prepare("SELECT department_id FROM team_member_departments WHERE member_id = ?1")
                .map_err(DbError::Read)?;
            let dept_rows = dept_stmt
                .query_map([&id], |row| row.get::<_, String>(0))
                .map_err(DbError::Read)?;

            let mut department_ids = Vec::new();
            for dr in dept_rows {
                department_ids.push(dr.map_err(DbError::Read)?);
            }

            members.push(TeamMember {
                id,
                name,
                phone,
                email,
                avatar_url,
                color,
                role,
                can_control_remote,
                pin,
                notes,
                is_active,
                department_ids,
                created_at,
                updated_at,
            });
        }

        Ok(members)
    }

    /// Retorna um membro específico pelo identificador.
    pub fn get_team_member(&self, id: &str) -> Result<Option<TeamMember>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, phone, email, avatar_url, color, role, can_control_remote, pin, notes, is_active, created_at, updated_at
                 FROM team_members WHERE id = ?1",
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt
            .query_map([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)? == 1,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                    row.get::<_, i64>(10)? == 1,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                ))
            })
            .map_err(DbError::Read)?;

        if let Some(r) = rows.next() {
            let (
                mid,
                name,
                phone,
                email,
                avatar_url,
                color,
                role,
                can_control_remote,
                pin,
                notes,
                is_active,
                created_at,
                updated_at,
            ) = r.map_err(DbError::Read)?;

            let mut dept_stmt = self
                .conn
                .prepare("SELECT department_id FROM team_member_departments WHERE member_id = ?1")
                .map_err(DbError::Read)?;
            let dept_rows = dept_stmt
                .query_map([&mid], |row| row.get::<_, String>(0))
                .map_err(DbError::Read)?;

            let mut department_ids = Vec::new();
            for dr in dept_rows {
                department_ids.push(dr.map_err(DbError::Read)?);
            }

            Ok(Some(TeamMember {
                id: mid,
                name,
                phone,
                email,
                avatar_url,
                color,
                role,
                can_control_remote,
                pin,
                notes,
                is_active,
                department_ids,
                created_at,
                updated_at,
            }))
        } else {
            Ok(None)
        }
    }

    /// Salva ou atualiza um membro da equipe e seus vínculos com departamentos.
    pub fn save_team_member(
        &mut self,
        id: Option<&str>,
        data: &UpsertTeamMember,
    ) -> Result<TeamMember, DbError> {
        let tx = self.conn.transaction().map_err(DbError::Write)?;
        let now_str = format_timestamp(Utc::now());
        let member_id = id
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("member-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)));
        let color = data.color.clone().unwrap_or_else(|| "#10b981".into());
        let role = data.role.clone().unwrap_or_else(|| "member".into());
        let can_control_remote = data.can_control_remote.unwrap_or(false) as i64;
        let is_active = data.is_active.unwrap_or(true) as i64;

        tx.execute(
            r#"
            INSERT INTO team_members (id, name, phone, email, avatar_url, color, role, can_control_remote, pin, notes, is_active, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                phone = excluded.phone,
                email = excluded.email,
                avatar_url = excluded.avatar_url,
                color = excluded.color,
                role = excluded.role,
                can_control_remote = excluded.can_control_remote,
                pin = excluded.pin,
                notes = excluded.notes,
                is_active = excluded.is_active,
                updated_at = excluded.updated_at
            "#,
            rusqlite::params![member_id, data.name, data.phone, data.email, data.avatar_url, color, role, can_control_remote, data.pin, data.notes, is_active, now_str],
        )
        .map_err(DbError::Write)?;

        tx.execute(
            "DELETE FROM team_member_departments WHERE member_id = ?1",
            [&member_id],
        )
        .map_err(DbError::Write)?;

        for dept_id in &data.department_ids {
            tx.execute(
                "INSERT OR IGNORE INTO team_member_departments (member_id, department_id, created_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![member_id, dept_id, now_str],
            )
            .map_err(DbError::Write)?;
        }

        tx.commit().map_err(DbError::Write)?;

        self.get_team_member(&member_id)?
            .ok_or_else(|| DbError::Read(rusqlite::Error::QueryReturnedNoRows))
    }

    /// Exclui um membro da equipe pelo identificador.
    pub fn delete_team_member(&mut self, id: &str) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute("DELETE FROM team_members WHERE id = ?1", [id])
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }

    /// Lista os resumos das escalas cadastradas ordenadas por data descrescente.
    pub fn list_service_rosters(&self) -> Result<Vec<ServiceRosterSummary>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT r.id, r.title, r.service_date, r.service_time, r.is_active, r.updated_at,
                        (SELECT COUNT(*) FROM service_roster_items i WHERE i.roster_id = r.id) AS item_count
                 FROM service_rosters r
                 ORDER BY r.service_date DESC, r.created_at DESC",
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map([], |row| {
                Ok(ServiceRosterSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    service_date: row.get(2)?,
                    service_time: row.get(3)?,
                    is_active: row.get::<_, i64>(4)? == 1,
                    updated_at: row.get(5)?,
                    item_count: row.get::<_, i64>(6)? as usize,
                })
            })
            .map_err(DbError::Read)?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(DbError::Read)?);
        }
        Ok(list)
    }

    /// Retorna a escala completa com seus itens de alocação.
    pub fn get_service_roster(&self, id: &str) -> Result<Option<ServiceRoster>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, service_date, service_time, notes, is_active, created_at, updated_at
                 FROM service_rosters WHERE id = ?1",
            )
            .map_err(DbError::Read)?;

        let mut rows = stmt
            .query_map([id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, i64>(5)? == 1,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .map_err(DbError::Read)?;

        if let Some(r) = rows.next() {
            let (rid, title, service_date, service_time, notes, is_active, created_at, updated_at) =
                r.map_err(DbError::Read)?;

            let mut item_stmt = self
                .conn
                .prepare(
                    "SELECT id, roster_id, department_id, member_id, role, status, role_notes, created_at
                     FROM service_roster_items WHERE roster_id = ?1 ORDER BY created_at ASC",
                )
                .map_err(DbError::Read)?;

            let item_rows = item_stmt
                .query_map([&rid], |row| {
                    Ok(ServiceRosterItem {
                        id: row.get(0)?,
                        roster_id: row.get(1)?,
                        department_id: row.get(2)?,
                        member_id: row.get(3)?,
                        role: row.get(4)?,
                        status: row.get(5)?,
                        role_notes: row.get(6)?,
                        created_at: row.get(7)?,
                    })
                })
                .map_err(DbError::Read)?;

            let mut items = Vec::new();
            for ir in item_rows {
                items.push(ir.map_err(DbError::Read)?);
            }

            Ok(Some(ServiceRoster {
                id: rid,
                title,
                service_date,
                service_time,
                notes,
                is_active,
                items,
                created_at,
                updated_at,
            }))
        } else {
            Ok(None)
        }
    }

    /// Retorna a escala que estiver atualmente marcada como ativa.
    pub fn get_active_service_roster(&self) -> Result<Option<ServiceRoster>, DbError> {
        let active_id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM service_rosters WHERE is_active = 1 LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(DbError::Read)?;

        if let Some(id) = active_id {
            self.get_service_roster(&id)
        } else {
            Ok(None)
        }
    }

    /// Salva ou atualiza uma escala de culto e opcionalmente substitui seus itens.
    pub fn save_service_roster(
        &mut self,
        id: Option<&str>,
        data: &UpsertServiceRoster,
    ) -> Result<ServiceRoster, DbError> {
        let tx = self.conn.transaction().map_err(DbError::Write)?;
        let now_str = format_timestamp(Utc::now());
        let roster_id = id
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("roster-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)));
        let is_active = data.is_active.unwrap_or(false);

        if is_active {
            tx.execute("UPDATE service_rosters SET is_active = 0", [])
                .map_err(DbError::Write)?;
        }

        tx.execute(
            r#"
            INSERT INTO service_rosters (id, title, service_date, service_time, notes, is_active, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                service_date = excluded.service_date,
                service_time = excluded.service_time,
                notes = excluded.notes,
                is_active = excluded.is_active,
                updated_at = excluded.updated_at
            "#,
            rusqlite::params![roster_id, data.title, data.service_date, data.service_time, data.notes, is_active as i64, now_str],
        )
        .map_err(DbError::Write)?;

        if !data.items.is_empty() {
            tx.execute(
                "DELETE FROM service_roster_items WHERE roster_id = ?1",
                [&roster_id],
            )
            .map_err(DbError::Write)?;

            let mut counter: i64 = 0;
            for item in &data.items {
                counter += 1;
                let item_id = format!(
                    "item-{}-{}",
                    Utc::now().timestamp_nanos_opt().unwrap_or(0),
                    counter
                );
                let role = item.role.clone().unwrap_or_else(|| "lead".into());
                let status = item.status.clone().unwrap_or_else(|| "pending".into());

                tx.execute(
                    r#"
                    INSERT INTO service_roster_items (id, roster_id, department_id, member_id, role, status, role_notes, created_at)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                    "#,
                    rusqlite::params![item_id, roster_id, item.department_id, item.member_id, role, status, item.role_notes, now_str],
                )
                .map_err(DbError::Write)?;
            }
        }

        tx.commit().map_err(DbError::Write)?;

        self.get_service_roster(&roster_id)?
            .ok_or_else(|| DbError::Read(rusqlite::Error::QueryReturnedNoRows))
    }

    /// Define uma escala específica como ativa e desativa as demais.
    pub fn set_active_service_roster(&mut self, id: &str) -> Result<(), DbError> {
        let tx = self.conn.transaction().map_err(DbError::Write)?;
        tx.execute("UPDATE service_rosters SET is_active = 0", [])
            .map_err(DbError::Write)?;
        tx.execute(
            "UPDATE service_rosters SET is_active = 1, updated_at = ?2 WHERE id = ?1",
            rusqlite::params![id, format_timestamp(Utc::now())],
        )
        .map_err(DbError::Write)?;
        tx.commit().map_err(DbError::Write)?;
        Ok(())
    }

    /// Exclui uma escala de culto pelo identificador.
    pub fn delete_service_roster(&mut self, id: &str) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute("DELETE FROM service_rosters WHERE id = ?1", [id])
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }

    /// Adiciona um membro a um departamento na escala.
    pub fn assign_service_roster_item(
        &mut self,
        roster_id: &str,
        item: &UpsertServiceRosterItem,
    ) -> Result<ServiceRosterItem, DbError> {
        let now_str = format_timestamp(Utc::now());
        let item_id = format!("item-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0));
        let role = item.role.clone().unwrap_or_else(|| "lead".into());
        let status = item.status.clone().unwrap_or_else(|| "pending".into());

        self.conn
            .execute(
                r#"
                INSERT INTO service_roster_items (id, roster_id, department_id, member_id, role, status, role_notes, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                rusqlite::params![item_id, roster_id, item.department_id, item.member_id, role, status, item.role_notes, now_str],
            )
            .map_err(DbError::Write)?;

        Ok(ServiceRosterItem {
            id: item_id,
            roster_id: roster_id.to_string(),
            department_id: item.department_id.clone(),
            member_id: item.member_id.clone(),
            role,
            status,
            role_notes: item.role_notes.clone(),
            created_at: now_str,
        })
    }

    /// Remove um item alocado da escala.
    pub fn remove_service_roster_item(
        &mut self,
        roster_id: &str,
        item_id: &str,
    ) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute(
                "DELETE FROM service_roster_items WHERE roster_id = ?1 AND id = ?2",
                rusqlite::params![roster_id, item_id],
            )
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }

    pub fn update_service_roster_item_status(
        &mut self,
        roster_id: &str,
        item_id: &str,
        status: &str,
    ) -> Result<bool, DbError> {
        let affected = self
            .conn
            .execute(
                "UPDATE service_roster_items SET status = ?1 WHERE roster_id = ?2 AND id = ?3",
                rusqlite::params![status, roster_id, item_id],
            )
            .map_err(DbError::Write)?;
        Ok(affected > 0)
    }
}

/// Leitor otimizado de um arquivo SQLite individual de Bíblia.
pub struct BibleReader {
    conn: Connection,
    path: PathBuf,
}

impl BibleReader {
    /// Abre uma conexão de leitura ao arquivo SQLite de Bíblia.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        let conn = Connection::open(path).map_err(DbError::Open)?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(DbError::Open)?;
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Caminho do arquivo.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Valida se o arquivo SQLite contém as tabelas essenciais (book e verse).
    pub fn validate_schema(&self) -> Result<(), DbError> {
        let has_book: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'book'",
                [],
                |row| row.get(0),
            )
            .map_err(DbError::Read)?;
        let has_verse: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'verse'",
                [],
                |row| row.get(0),
            )
            .map_err(DbError::Read)?;

        if has_book == 0 || has_verse == 0 {
            return Err(DbError::Read(rusqlite::Error::QueryReturnedNoRows));
        }
        Ok(())
    }

    /// Assegura que o índice em (book_id, chapter) exista para buscas ultrarrápidas.
    pub fn ensure_indexes(&self) -> Result<(), DbError> {
        let _ = self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_verse_book_chapter ON verse (book_id, chapter)",
            [],
        );
        Ok(())
    }

    /// Lê o valor de uma chave na tabela metadata, se existir.
    pub fn get_metadata(&self, key: &str) -> Result<Option<String>, DbError> {
        let has_meta: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'metadata'",
                [],
                |row| row.get(0),
            )
            .map_err(DbError::Read)?;
        if has_meta == 0 {
            return Ok(None);
        }

        let mut stmt = self
            .conn
            .prepare("SELECT value FROM metadata WHERE key = ?1")
            .map_err(DbError::Read)?;
        let mut rows = stmt.query(rusqlite::params![key]).map_err(DbError::Read)?;
        if let Some(row) = rows.next().map_err(DbError::Read)? {
            let val: String = row.get(0).map_err(DbError::Read)?;
            Ok(Some(val.trim_matches('\'').trim_matches('"').to_string()))
        } else {
            Ok(None)
        }
    }

    /// Retorna contagem de (livros, versículos).
    pub fn get_stats(&self) -> Result<(usize, usize), DbError> {
        let book_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM book", [], |row| row.get(0))
            .map_err(DbError::Read)?;
        let verse_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM verse", [], |row| row.get(0))
            .map_err(DbError::Read)?;
        Ok((book_count as usize, verse_count as usize))
    }

    /// Lista os livros da Bíblia com metadados canônicos e quantidade de capítulos.
    pub fn get_books(&self) -> Result<Vec<BibleBook>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                r#"
                SELECT b.id, b.book_reference_id, b.testament_reference_id, b.name,
                       COALESCE(MAX(v.chapter), 1) as chapter_count
                FROM book b
                LEFT JOIN verse v ON v.book_id = b.id
                GROUP BY b.id
                ORDER BY b.id ASC
                "#,
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map([], |row| {
                let id: i64 = row.get(0)?;
                let book_ref: i64 = row.get(1).unwrap_or(id);
                let testament_ref: i64 = row.get(2).unwrap_or(1);
                let name: String = row.get(3)?;
                let chapter_count: i64 = row.get(4)?;
                let abbreviation = op_core::get_book_abbreviation(id).to_string();

                Ok(BibleBook {
                    id,
                    book_reference_id: book_ref,
                    testament_reference_id: testament_ref,
                    name,
                    abbreviation,
                    chapter_count,
                })
            })
            .map_err(DbError::Read)?;

        let mut books = Vec::new();
        for r in rows {
            books.push(r.map_err(DbError::Read)?);
        }
        Ok(books)
    }

    /// Lista os números de capítulos de um determinado livro.
    pub fn get_chapters(&self, book_id: i64) -> Result<Vec<i64>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT chapter FROM verse WHERE book_id = ?1 ORDER BY chapter ASC")
            .map_err(DbError::Read)?;
        let rows = stmt
            .query_map(rusqlite::params![book_id], |row| row.get(0))
            .map_err(DbError::Read)?;

        let mut chapters = Vec::new();
        for r in rows {
            chapters.push(r.map_err(DbError::Read)?);
        }
        Ok(chapters)
    }

    /// Retorna todos os versículos de um capítulo.
    pub fn get_verses(&self, book_id: i64, chapter: i64) -> Result<Vec<BibleVerse>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, book_id, chapter, verse, text FROM verse WHERE book_id = ?1 AND chapter = ?2 ORDER BY verse ASC"
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map(rusqlite::params![book_id, chapter], |row| {
                Ok(BibleVerse {
                    id: row.get(0)?,
                    book_id: row.get(1)?,
                    chapter: row.get(2)?,
                    verse: row.get(3)?,
                    text: row.get(4)?,
                })
            })
            .map_err(DbError::Read)?;

        let mut verses = Vec::new();
        for r in rows {
            verses.push(r.map_err(DbError::Read)?);
        }
        Ok(verses)
    }

    /// Retorna um intervalo de versículos de um capítulo.
    pub fn get_verse_range(
        &self,
        book_id: i64,
        chapter: i64,
        verse_start: i64,
        verse_end: i64,
    ) -> Result<Vec<BibleVerse>, DbError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, book_id, chapter, verse, text FROM verse WHERE book_id = ?1 AND chapter = ?2 AND verse >= ?3 AND verse <= ?4 ORDER BY verse ASC"
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map(
                rusqlite::params![book_id, chapter, verse_start, verse_end],
                |row| {
                    Ok(BibleVerse {
                        id: row.get(0)?,
                        book_id: row.get(1)?,
                        chapter: row.get(2)?,
                        verse: row.get(3)?,
                        text: row.get(4)?,
                    })
                },
            )
            .map_err(DbError::Read)?;

        let mut verses = Vec::new();
        for r in rows {
            verses.push(r.map_err(DbError::Read)?);
        }
        Ok(verses)
    }

    /// Busca textual livre em versículos (LIKE com suporte a palavra exata).
    ///
    /// Se `exact` for `true`, ou se `query` estiver entre aspas (ex: `"amor"`),
    /// a busca realiza o casamento estrito por palavra inteira isolada por pontuações ou espaços,
    /// impedindo que "amor" corresponda a "amorreus" ou "desamor".
    pub fn search_verses(
        &self,
        query: &str,
        limit: usize,
        exact: bool,
    ) -> Result<Vec<BibleSearchResult>, DbError> {
        let trimmed = query.trim();
        let has_quotes = (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
            || (trimmed.starts_with('“') && trimmed.ends_with('”') && trimmed.len() >= 2);

        let clean_term = if has_quotes {
            trimmed
                .trim_matches('"')
                .trim_matches('“')
                .trim_matches('”')
                .trim()
        } else {
            trimmed
        };

        let is_exact = exact || has_quotes;
        let like_param = format!("%{}%", clean_term);

        // Se a busca for exata, buscamos uma janela maior no banco para permitir o filtro por palavra inteira
        let sql_limit = if is_exact {
            (limit * 5).max(150) as i64
        } else {
            limit as i64
        };

        let mut stmt = self
            .conn
            .prepare(
                r#"
                SELECT b.id, b.name, v.chapter, v.verse, v.text
                FROM verse v
                JOIN book b ON b.id = v.book_id
                WHERE v.text LIKE ?1
                ORDER BY v.id ASC
                LIMIT ?2
                "#,
            )
            .map_err(DbError::Read)?;

        let rows = stmt
            .query_map(rusqlite::params![like_param, sql_limit], |row| {
                let book_id: i64 = row.get(0)?;
                let book_name: String = row.get(1)?;
                let chapter: i64 = row.get(2)?;
                let verse: i64 = row.get(3)?;
                let text: String = row.get(4)?;
                let book_abbreviation = op_core::get_book_abbreviation(book_id).to_string();

                Ok(BibleSearchResult {
                    book_id,
                    book_name,
                    book_abbreviation,
                    chapter,
                    verse,
                    text,
                })
            })
            .map_err(DbError::Read)?;

        let mut results = Vec::new();
        for r in rows {
            let res = r.map_err(DbError::Read)?;
            if is_exact {
                if matches_whole_word(&res.text, clean_term) {
                    results.push(res);
                    if results.len() >= limit {
                        break;
                    }
                }
            } else {
                results.push(res);
            }
        }

        Ok(results)
    }
}

/// Remove um eventual BOM UTF-8 no início dos bytes.
fn strip_utf8_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

/// Heurística rápida para detectar se o conteúdo parece um JSON de Bíblia.
///
/// Ignora BOM UTF-8 e espaços em branco iniciais e verifica se o primeiro byte
/// é `[` ou `{`. Arquivos SQLite começam com `SQLite format 3\0` e, portanto,
/// não são classificados como JSON.
pub fn looks_like_bible_json(bytes: &[u8]) -> bool {
    let without_bom = strip_utf8_bom(bytes);
    let trimmed = without_bom
        .iter()
        .skip_while(|byte| byte.is_ascii_whitespace());
    matches!(trimmed.into_iter().next(), Some(b'[') | Some(b'{'))
}

/// Estrutura intermediária de um livro extraído do JSON.
struct JsonBibleBook {
    book_id: i64,
    testament_reference_id: i64,
    name: String,
    chapters: Vec<Vec<String>>,
}

/// Extrai o texto de um versículo em JSON, aceitando as formas:
/// string simples, array de partes (unidas por espaço) ou objeto com as chaves
/// `text`, `verse` ou `content`.
fn extract_json_verse_text(verse_value: &serde_json::Value) -> Option<String> {
    match verse_value {
        serde_json::Value::String(text) => Some(text.trim().to_string()),
        serde_json::Value::Array(parts) => Some(
            parts
                .iter()
                .filter_map(|part| part.as_str())
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        ),
        serde_json::Value::Object(map) => ["text", "verse", "content"]
            .iter()
            .find_map(|key| map.get(*key).and_then(|value| value.as_str()))
            .map(|text| text.trim().to_string()),
        _ => None,
    }
}

/// Converte um JSON de Bíblia em um arquivo SQLite compatível com [`BibleReader`].
///
/// O JSON pode ser uma lista de livros ou um objeto com a chave `books`.
/// Cada livro deve conter `name`, opcionalmente `abbrev` e `chapters`, sendo
/// `chapters` uma lista de capítulos e cada capítulo uma lista de versículos.
pub fn convert_bible_json_to_sqlite(
    bytes: &[u8],
    target_path: &Path,
    name_hint: Option<&str>,
    abbr_hint: Option<&str>,
) -> Result<(), String> {
    let cleaned = strip_utf8_bom(bytes);
    let root: serde_json::Value = serde_json::from_slice(cleaned)
        .map_err(|e| format!("JSON inválido: não foi possível interpretar o arquivo ({e})"))?;

    let books_value =
        match &root {
            serde_json::Value::Array(books) => books,
            serde_json::Value::Object(map) => match map.get("books") {
                Some(serde_json::Value::Array(books)) => books,
                _ => return Err(
                    "JSON inválido: esperado um array de livros ou um objeto com a chave 'books'"
                        .into(),
                ),
            },
            _ => {
                return Err(
                    "JSON inválido: esperado um array de livros ou um objeto com a chave 'books'"
                        .into(),
                );
            }
        };

    if books_value.is_empty() {
        return Err("O arquivo JSON não contém nenhum livro".into());
    }

    let mut used_ids = std::collections::HashSet::new();
    let mut books = Vec::with_capacity(books_value.len());

    for (idx, book_value) in books_value.iter().enumerate() {
        let book_obj = book_value
            .as_object()
            .ok_or_else(|| format!("Livro na posição {} inválido: esperado um objeto", idx + 1))?;

        let raw_name = book_obj
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        let raw_abbrev = book_obj
            .get("abbrev")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();

        let canonical = if !raw_name.is_empty() {
            op_core::find_canonical_book(raw_name)
        } else {
            None
        }
        .or_else(|| {
            if !raw_abbrev.is_empty() {
                op_core::find_canonical_book(raw_abbrev)
            } else {
                None
            }
        });

        let book_id = if let Some(canonical_book) = canonical {
            canonical_book.id
        } else if idx < 66 && !used_ids.contains(&((idx + 1) as i64)) {
            (idx + 1) as i64
        } else {
            return Err(format!(
                "Livro na posição {} inválido: não foi possível identificar o livro canônico",
                idx + 1
            ));
        };

        if !used_ids.insert(book_id) {
            return Err(format!(
                "Livro duplicado no JSON: '{}' mapeia para o id {book_id}",
                if raw_name.is_empty() {
                    raw_abbrev
                } else {
                    raw_name
                }
            ));
        }

        let chapters_value = book_obj
            .get("chapters")
            .and_then(|value| value.as_array())
            .ok_or_else(|| {
                format!(
                    "Livro '{}' inválido: campo 'chapters' ausente ou não é um array",
                    if raw_name.is_empty() {
                        raw_abbrev
                    } else {
                        raw_name
                    }
                )
            })?;

        let mut chapters = Vec::with_capacity(chapters_value.len());
        for (chapter_idx, chapter_value) in chapters_value.iter().enumerate() {
            let verses_value = chapter_value.as_array().ok_or_else(|| {
                format!(
                    "Livro '{}', capítulo {} inválido: esperado um array de versículos",
                    if raw_name.is_empty() {
                        raw_abbrev
                    } else {
                        raw_name
                    },
                    chapter_idx + 1
                )
            })?;

            let mut verses = Vec::with_capacity(verses_value.len());
            for (verse_idx, verse_value) in verses_value.iter().enumerate() {
                let text = extract_json_verse_text(verse_value).ok_or_else(|| {
                    format!(
                        "Livro '{}', capítulo {}, versículo {} inválido: esperado texto",
                        if raw_name.is_empty() {
                            raw_abbrev
                        } else {
                            raw_name
                        },
                        chapter_idx + 1,
                        verse_idx + 1
                    )
                })?;
                verses.push(text);
            }
            chapters.push(verses);
        }

        let name = canonical.map(|b| b.name.to_string()).unwrap_or_else(|| {
            if raw_name.is_empty() {
                raw_abbrev.to_string()
            } else {
                raw_name.to_string()
            }
        });

        books.push(JsonBibleBook {
            book_id,
            testament_reference_id: if (1..=39).contains(&book_id) { 1 } else { 2 },
            name,
            chapters,
        });
    }

    // Garante que um arquivo antigo não interfira na nova importação.
    let _ = std::fs::remove_file(target_path);

    let write_result = write_json_bible_sqlite(target_path, &books, name_hint, abbr_hint);
    match write_result {
        Ok(0) => {
            let _ = std::fs::remove_file(target_path);
            Err("O arquivo JSON não contém nenhum versículo válido".into())
        }
        Ok(_) => Ok(()),
        Err(err) => {
            let _ = std::fs::remove_file(target_path);
            Err(err)
        }
    }
}

fn write_json_bible_sqlite(
    target_path: &Path,
    books: &[JsonBibleBook],
    name_hint: Option<&str>,
    abbr_hint: Option<&str>,
) -> Result<usize, String> {
    let conn = Connection::open(target_path)
        .map_err(|e| format!("Não foi possível criar o arquivo SQLite: {e}"))?;

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("Não foi possível iniciar a transação SQLite: {e}"))?;

    tx.execute_batch(
        r#"
        CREATE TABLE book (id INTEGER PRIMARY KEY, book_reference_id INTEGER, testament_reference_id INTEGER, name VARCHAR(50));
        CREATE TABLE verse (id INTEGER PRIMARY KEY AUTOINCREMENT, book_id INTEGER, chapter INTEGER, verse INTEGER, text TEXT);
        CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT);
        CREATE INDEX IF NOT EXISTS idx_verse_book_chapter ON verse (book_id, chapter);
        "#,
    )
    .map_err(|e| format!("Falha ao criar o schema da Bíblia: {e}"))?;

    let mut total_verses = 0usize;
    {
        let mut insert_book = tx
            .prepare(
                "INSERT INTO book (id, book_reference_id, testament_reference_id, name) VALUES (?1, ?2, ?3, ?4)",
            )
            .map_err(|e| format!("Falha ao preparar a inserção de livros: {e}"))?;
        let mut insert_verse = tx
            .prepare("INSERT INTO verse (book_id, chapter, verse, text) VALUES (?1, ?2, ?3, ?4)")
            .map_err(|e| format!("Falha ao preparar a inserção de versículos: {e}"))?;

        for book in books {
            insert_book
                .execute(rusqlite::params![
                    book.book_id,
                    book.book_id,
                    book.testament_reference_id,
                    book.name
                ])
                .map_err(|e| format!("Falha ao inserir o livro '{}': {e}", book.name))?;

            for (chapter_idx, verses) in book.chapters.iter().enumerate() {
                let chapter = (chapter_idx + 1) as i64;
                for (verse_idx, text) in verses.iter().enumerate() {
                    if text.is_empty() {
                        continue;
                    }
                    let verse = (verse_idx + 1) as i64;
                    insert_verse
                        .execute(rusqlite::params![book.book_id, chapter, verse, text])
                        .map_err(|e| {
                            format!(
                                "Falha ao inserir o versículo {}:{} de '{}': {e}",
                                chapter, verse, book.name
                            )
                        })?;
                    total_verses += 1;
                }
            }
        }
    }

    {
        let mut insert_meta = tx
            .prepare("INSERT INTO metadata (key, value) VALUES (?1, ?2)")
            .map_err(|e| format!("Falha ao preparar a inserção de metadados: {e}"))?;

        if let Some(name) = name_hint.map(str::trim).filter(|value| !value.is_empty()) {
            insert_meta
                .execute(rusqlite::params!["name", name])
                .map_err(|e| format!("Falha ao gravar o metadado 'name': {e}"))?;
        }
        if let Some(abbr) = abbr_hint.map(str::trim).filter(|value| !value.is_empty()) {
            insert_meta
                .execute(rusqlite::params!["abbreviation", abbr])
                .map_err(|e| format!("Falha ao gravar o metadado 'abbreviation': {e}"))?;
        }
    }

    tx.commit()
        .map_err(|e| format!("Falha ao confirmar a transação SQLite: {e}"))?;

    Ok(total_verses)
}

/// Verifica se `query` ocorre como uma palavra inteira (isolada por caracteres não-alfanuméricos)
/// dentro de `text`. A comparação é case-insensitive e respeita caracteres acentuados Unicode.
pub fn matches_whole_word(text: &str, query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }

    let text_lower: Vec<char> = text.to_lowercase().chars().collect();
    let query_lower: Vec<char> = q.to_lowercase().chars().collect();
    let q_len = query_lower.len();

    if q_len == 0 || text_lower.len() < q_len {
        return false;
    }

    for (i, window) in text_lower.windows(q_len).enumerate() {
        if window == query_lower.as_slice() {
            // Verifica o caractere anterior
            let is_boundary_start = if i == 0 {
                true
            } else {
                !text_lower[i - 1].is_alphanumeric()
            };

            // Verifica o caractere posterior
            let end_idx = i + q_len;
            let is_boundary_end = if end_idx >= text_lower.len() {
                true
            } else {
                !text_lower[end_idx].is_alphanumeric()
            };

            if is_boundary_start && is_boundary_end {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use op_core::{MonitorSelection, OutputConfig, OutputKind, OutputMode, OutputsConfig, Theme};

    fn ts(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
    ) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn open_creates_schema_and_applies_pragmas() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("open-presenter.db");
        let db = Database::open(&path).unwrap();

        assert_eq!(db.schema_version().unwrap(), Database::MIGRATIONS_COUNT);
        let table_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'app_meta'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 1);
        let journal_mode: String = db
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(journal_mode.to_lowercase(), "wal");
        let foreign_keys: i64 = db
            .conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);
        let busy_timeout: i64 = db
            .conn
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .unwrap();
        assert_eq!(busy_timeout, 5000);
        let synchronous: i64 = db
            .conn
            .query_row("PRAGMA synchronous", [], |row| row.get(0))
            .unwrap();
        assert_eq!(synchronous, 1);
    }

    #[test]
    fn open_creates_schema_with_song_audio() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        assert_eq!(db.schema_version().unwrap(), Database::MIGRATIONS_COUNT);
        let table_count: i64 = db
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('output_config', 'songs', 'songs_fts', 'setlists', 'media_folders', 'app_settings', 'bibles', 'action_logs', 'song_tags', 'team_departments', 'team_members', 'team_member_departments', 'service_rosters', 'service_roster_items')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 14);

        // Verifica os 5 departamentos padrão iniciais (sem iluminação)
        let depts = db.list_team_departments().unwrap();
        assert_eq!(depts.len(), 5);
        let dept_ids: Vec<String> = depts.iter().map(|d| d.id.clone()).collect();
        assert!(dept_ids.contains(&"projecao".to_string()));
        assert!(dept_ids.contains(&"fotografia".to_string()));
        assert!(dept_ids.contains(&"stories".to_string()));
        assert!(dept_ids.contains(&"transmissao".to_string()));
        assert!(dept_ids.contains(&"som".to_string()));
        assert!(!dept_ids.contains(&"iluminacao".to_string()));
    }

    #[test]
    fn save_and_manage_bibles_works() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        assert!(db.list_bibles().unwrap().is_empty());

        let bible1 = BibleVersionSummary {
            id: "bible-ara".into(),
            name: "Almeida Revista e Atualizada".into(),
            abbreviation: "ARA".into(),
            filename: "ARA.sqlite".into(),
            is_default: true,
            book_count: 66,
            verse_count: 31104,
            created_at: "2026-10-29T10:00:00.000Z".into(),
            updated_at: "2026-10-29T10:00:00.000Z".into(),
        };

        db.save_bible(&bible1).unwrap();

        let list = db.list_bibles().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].abbreviation, "ARA");
        assert!(list[0].is_default);

        // Adiciona segunda bíblia
        let bible2 = BibleVersionSummary {
            id: "bible-nvi".into(),
            name: "Nova Versao Internacional".into(),
            abbreviation: "NVI".into(),
            filename: "NVI.sqlite".into(),
            is_default: false,
            book_count: 66,
            verse_count: 31104,
            created_at: "2026-10-29T11:00:00.000Z".into(),
            updated_at: "2026-10-29T11:00:00.000Z".into(),
        };
        db.save_bible(&bible2).unwrap();
        assert_eq!(db.list_bibles().unwrap().len(), 2);

        // Atualiza bible1 (renomear)
        db.update_bible(
            "bible-ara",
            "Almeida Revista Atualizada (Oficial)",
            "ARA-BR",
            false,
        )
        .unwrap();
        let updated = db.get_bible("bible-ara").unwrap().unwrap();
        assert_eq!(updated.name, "Almeida Revista Atualizada (Oficial)");
        assert_eq!(updated.abbreviation, "ARA-BR");

        // Define bible2 como default
        db.set_default_bible("bible-nvi").unwrap();
        let def = db.get_default_bible().unwrap().unwrap();
        assert_eq!(def.id, "bible-nvi");

        // Deleta bible1
        assert!(db.delete_bible("bible-ara").unwrap());
        assert_eq!(db.list_bibles().unwrap().len(), 1);
    }

    #[test]
    fn bible_reader_and_queries_work() {
        let dir = tempfile::tempdir().unwrap();
        let bible_path = dir.path().join("test_bible.sqlite");

        // Cria banco de teste no formato das bíblias
        {
            let conn = rusqlite::Connection::open(&bible_path).unwrap();
            conn.execute_batch(
                r#"
                CREATE TABLE metadata (key VARCHAR(255) PRIMARY KEY, value VARCHAR(255));
                INSERT INTO metadata VALUES ('name', 'Almeida Revista e Atualizada');
                CREATE TABLE book (id INTEGER PRIMARY KEY, book_reference_id INTEGER, testament_reference_id INTEGER, name VARCHAR(50));
                INSERT INTO book VALUES (43, 43, 2, 'João');
                CREATE TABLE verse (id INTEGER PRIMARY KEY, book_id INTEGER, chapter INTEGER, verse INTEGER, text TEXT);
                INSERT INTO verse VALUES (1, 43, 3, 16, 'Porque Deus amou o mundo...');
                INSERT INTO verse VALUES (2, 43, 3, 17, 'Porquanto Deus enviou seu Filho...');
                "#,
            )
            .unwrap();
        }

        let reader = BibleReader::open(&bible_path).unwrap();
        reader.validate_schema().unwrap();
        reader.ensure_indexes().unwrap();

        assert_eq!(
            reader.get_metadata("name").unwrap(),
            Some("Almeida Revista e Atualizada".to_string())
        );

        let (books_count, verses_count) = reader.get_stats().unwrap();
        assert_eq!(books_count, 1);
        assert_eq!(verses_count, 2);

        let books = reader.get_books().unwrap();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].name, "João");
        assert_eq!(books[0].abbreviation, "Jo");

        let chapters = reader.get_chapters(43).unwrap();
        assert_eq!(chapters, vec![3]);

        let verses = reader.get_verses(43, 3).unwrap();
        assert_eq!(verses.len(), 2);
        assert_eq!(verses[0].verse, 16);

        let search = reader.search_verses("amou o mundo", 10, false).unwrap();
        assert_eq!(search.len(), 1);
        assert_eq!(search[0].chapter, 3);
        assert_eq!(search[0].verse, 16);

        // Teste de busca exata e sintaxe com aspas
        let exact_search = reader.search_verses("\"amou\"", 10, false).unwrap();
        assert_eq!(exact_search.len(), 1);
        assert_eq!(exact_search[0].verse, 16);
    }

    #[test]
    fn test_matches_whole_word_rules() {
        assert!(matches_whole_word("O amor jamais acaba", "amor"));
        assert!(matches_whole_word("amor,", "amor"));
        assert!(matches_whole_word("O amor de Deus", "amor"));
        assert!(matches_whole_word("Amor!", "amor"));
        assert!(matches_whole_word("Deus é amor.", "amor"));

        // Casos que não devem casar
        assert!(!matches_whole_word(
            "E habitou na terra dos amorreus",
            "amor"
        ));
        assert!(!matches_whole_word("Ele é um namorado fiel", "amor"));
        assert!(!matches_whole_word("O desamor corrompeu tudo", "amor"));
        assert!(!matches_whole_word("Sentiu grandes amores", "amor"));
    }

    #[test]
    fn real_sample_bible_sqlite_can_be_read_if_present() {
        let sample_path = std::path::Path::new("/Users/claudio/Downloads/bibles_ARA.sqlite");
        if !sample_path.exists() {
            return;
        }

        let reader = BibleReader::open(sample_path).unwrap();
        reader.validate_schema().unwrap();
        let (books_count, verses_count) = reader.get_stats().unwrap();
        assert_eq!(books_count, 66);
        assert_eq!(verses_count, 31104);

        let books = reader.get_books().unwrap();
        assert_eq!(books.len(), 66);
        assert_eq!(books[0].name, "Gênesis");
        assert_eq!(books[42].name, "João");

        let verses = reader.get_verses(43, 3).unwrap();
        assert_eq!(verses.len(), 36);
        let v16 = verses.iter().find(|v| v.verse == 16).unwrap();
        assert!(v16.text.contains("amou ao mundo"));

        let search = reader.search_verses("amou ao mundo", 5, false).unwrap();
        assert!(!search.is_empty());

        // Busca exata por amorreus não deve vir em busca exata por "amor"
        let amor_exact = reader.search_verses("\"amor\"", 20, true).unwrap();
        for r in &amor_exact {
            assert!(matches_whole_word(&r.text, "amor"));
        }
    }

    #[test]
    fn save_and_manage_app_settings_works() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        // Inicialmente vazio
        assert_eq!(db.get_setting("public_margins").unwrap(), None);

        // Salva configuração
        db.set_setting(
            "public_margins",
            r#"{"top": 40, "bottom": 40, "horizontal": 60}"#,
        )
        .unwrap();

        let val = db.get_setting("public_margins").unwrap();
        assert!(val.is_some());
        assert!(val.unwrap().contains("top"));

        // Atualiza configuração
        db.set_setting(
            "public_margins",
            r#"{"top": 80, "bottom": 80, "horizontal": 100}"#,
        )
        .unwrap();
        let updated = db.get_setting("public_margins").unwrap().unwrap();
        assert!(updated.contains("80"));

        // Lista configurações
        db.set_setting("church_brand", r#"{"name": "Igreja Central"}"#)
            .unwrap();
        let all = db.list_settings().unwrap();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn migrates_v1_database_to_v12_preserving_app_meta() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("open-presenter.db");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(include_str!("../migrations/0001_initial.sql"))
                .unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            conn.execute(
                "INSERT INTO app_meta (id, app_version, first_run_at, last_run_at, theme, locale, updated_at)
                 VALUES (1, '0.1.0', '2026-10-28T10:00:00.000Z', '2026-10-28T10:00:00.000Z', 'system', 'pt-BR', '2026-10-28T10:00:00.000Z')",
                [],
            )
            .unwrap();
        }

        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::MIGRATIONS_COUNT);
        let meta = db.load_meta().unwrap().unwrap();
        assert_eq!(meta.first_run_at, ts(2026, 10, 28, 10, 0));
        let count: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM output_config", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_action_logs_crud_and_filtering() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        let log1 = db
            .insert_action_log(&CreateActionLog {
                action: "presentation_start".to_string(),
                category: "presentation".to_string(),
                details: "Iniciou apresentação de 'Porque Ele Vive'".to_string(),
                instance_id: Some("inst-admin-1".to_string()),
                client_type: Some("admin".to_string()),
                device_info: Some("Chrome / macOS".to_string()),
                ip_address: Some("127.0.0.1".to_string()),
            })
            .unwrap();
        assert_eq!(log1.action, "presentation_start");
        assert_eq!(log1.category, "presentation");

        let log2 = db
            .insert_action_log(&CreateActionLog {
                action: "client_connected".to_string(),
                category: "connections".to_string(),
                details: "Controle Remoto conectado".to_string(),
                instance_id: Some("inst-remote-iphone".to_string()),
                client_type: Some("remote".to_string()),
                device_info: Some("Safari / iOS".to_string()),
                ip_address: Some("192.168.1.55".to_string()),
            })
            .unwrap();
        assert_eq!(log2.category, "connections");

        let all_logs = db.list_action_logs(10, 0, None).unwrap();
        assert_eq!(all_logs.len(), 2);
        assert_eq!(all_logs[0].id, log2.id); // Ordem decrescente
        assert_eq!(all_logs[1].id, log1.id);

        let filtered_presentation = db.list_action_logs(10, 0, Some("presentation")).unwrap();
        assert_eq!(filtered_presentation.len(), 1);
        assert_eq!(filtered_presentation[0].action, "presentation_start");

        let filtered_connections = db.list_action_logs(10, 0, Some("connections")).unwrap();
        assert_eq!(filtered_connections.len(), 1);
        assert_eq!(filtered_connections[0].action, "client_connected");

        db.clear_action_logs().unwrap();
        let remaining = db.list_action_logs(10, 0, None).unwrap();
        assert_eq!(remaining.len(), 0);
    }

    #[test]
    fn load_outputs_without_rows_returns_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        assert_eq!(db.load_outputs().unwrap(), OutputsConfig::default());
    }

    #[test]
    fn saves_and_loads_public_and_stage_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        let public = OutputConfig {
            kind: OutputKind::Public,
            enabled: false,
            monitor: MonitorSelection::Display {
                id: "7".into(),
                name: "DELL".into(),
            },
            mode: OutputMode::Fullscreen,
        };
        let stage = OutputConfig {
            kind: OutputKind::Stage,
            enabled: true,
            monitor: MonitorSelection::Primary,
            mode: OutputMode::Windowed,
        };

        db.save_output(&public, ts(2026, 10, 28, 11, 0)).unwrap();
        db.save_output(&stage, ts(2026, 10, 28, 11, 1)).unwrap();

        let loaded = db.load_outputs().unwrap();
        assert_eq!(loaded.public, public);
        assert_eq!(loaded.stage, stage);
    }

    #[test]
    fn updating_one_output_preserves_the_other() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        let mut public = OutputConfig::default_for(OutputKind::Public);
        let stage = OutputConfig::default_for(OutputKind::Stage);
        db.save_output(&public, ts(2026, 10, 28, 11, 0)).unwrap();
        db.save_output(&stage, ts(2026, 10, 28, 11, 0)).unwrap();

        public.mode = OutputMode::Maximized;
        db.save_output(&public, ts(2026, 10, 28, 11, 5)).unwrap();

        let loaded = db.load_outputs().unwrap();
        assert_eq!(loaded.public.mode, OutputMode::Maximized);
        assert_eq!(loaded.stage, stage);
    }

    #[test]
    fn invalid_stored_mode_and_monitor_fall_back_to_auto() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        db.conn
            .pragma_update(None, "ignore_check_constraints", true)
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO output_config (output, enabled, monitor_key, monitor_name, mode, updated_at)
                 VALUES ('public', 1, 'bogus', '', 'invalid', '2026-10-28T11:00:00.000Z')",
                [],
            )
            .unwrap();

        let loaded = db.load_outputs().unwrap();
        assert_eq!(loaded.public.monitor, MonitorSelection::Auto);
        assert_eq!(loaded.public.mode, OutputMode::Auto);
    }

    #[test]
    fn open_fails_when_parent_directory_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join("db.sqlite");
        assert!(matches!(Database::open(&path), Err(DbError::Open(_))));
    }

    #[test]
    fn first_session_creates_meta() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        let now = ts(2026, 10, 28, 10, 0);
        let info = db.begin_session("0.1.0", now).unwrap();

        assert_eq!(info.previous_last_run_at, None);
        assert_eq!(info.current.app_version, "0.1.0");
        assert_eq!(info.current.first_run_at, now);
        assert_eq!(info.current.last_run_at, now);
        assert_eq!(info.current.theme, Theme::System);
        assert_eq!(info.current.locale, "pt-BR");
        assert!(db.load_meta().unwrap().is_some());
    }

    #[test]
    fn second_session_preserves_first_run_and_reports_previous() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("open-presenter.db");
        let first = ts(2026, 10, 28, 10, 0);
        {
            let db = Database::open(&path).unwrap();
            db.begin_session("0.1.0", first).unwrap();
            db.conn
                .execute(
                    "UPDATE app_meta SET theme = 'dark', locale = 'en-US' WHERE id = 1",
                    [],
                )
                .unwrap();
        }
        let second = ts(2026, 10, 29, 18, 30);
        let db = Database::open(&path).unwrap();
        let info = db.begin_session("0.2.0", second).unwrap();

        assert_eq!(info.previous_last_run_at, Some(first));
        assert_eq!(info.current.first_run_at, first);
        assert_eq!(info.current.last_run_at, second);
        assert_eq!(info.current.app_version, "0.2.0");
        assert_eq!(info.current.theme, Theme::Dark);
        assert_eq!(info.current.locale, "en-US");
        let count: i64 = db
            .conn
            .query_row("SELECT COUNT(*) FROM app_meta", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn invalid_timestamp_is_reported_without_panicking() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        db.conn
            .execute(
                "INSERT INTO app_meta (id, app_version, first_run_at, last_run_at, theme, locale, updated_at)
                 VALUES (1, '0.1.0', 'not-a-date', 'not-a-date', 'system', 'pt-BR', 'not-a-date')",
                [],
            )
            .unwrap();
        assert!(matches!(
            db.begin_session("0.1.0", ts(2026, 10, 28, 10, 0)),
            Err(DbError::InvalidTimestamp(_))
        ));
    }

    #[test]
    fn newer_schema_is_reported_as_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("open-presenter.db");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }
        assert!(matches!(Database::open(&path), Err(DbError::Migration(_))));
    }

    #[test]
    fn save_song_and_fts_search_works() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        let song = Song {
            id: "song-123".into(),
            title: "Porque Ele Vive".into(),
            artist: "Harpa Cristã".into(),
            album: None,
            composer: Some("Bill Gaither".into()),
            song_key: Some("G".into()),
            bpm: Some(72),
            sections: vec![
                SongSection {
                    section_type: Some(SectionType::Verse),
                    label: "Verso 1".into(),
                    lines: vec![
                        "Deus enviou Seu Filho amado".into(),
                        "Para morrer em meu lugar".into(),
                    ],
                },
                SongSection {
                    section_type: Some(SectionType::Chorus),
                    label: "Refrão".into(),
                    lines: vec![
                        "Porque Ele vive, posso crer no amanhã".into(),
                        "Porque Ele vive, temor não há".into(),
                    ],
                },
            ],
            lyrics_raw: "## Verso 1\nDeus enviou Seu Filho amado\nPara morrer em meu lugar\n\n## Refrão\nPorque Ele vive, posso crer no amanhã\nPorque Ele vive, temor não há".into(),
            tags: vec!["Harpa Cristã".into(), "Louvor".into()],
            audio_url: Some("/api/media/files/audios/porque_ele_vive.mp3".into()),
        };

        db.save_song(&song, ts(2026, 10, 28, 20, 0)).unwrap();

        // 1. Busca por ID e verificação de tags e audio_url
        let loaded = db.get_song("song-123").unwrap().expect("encontra música");
        assert_eq!(loaded.title, "Porque Ele Vive");
        assert_eq!(loaded.sections.len(), 2);
        assert_eq!(loaded.sections[0].lines.len(), 2);
        assert_eq!(loaded.tags, vec!["Harpa Cristã", "Louvor"]);
        assert_eq!(
            loaded.audio_url,
            Some("/api/media/files/audios/porque_ele_vive.mp3".into())
        );

        // 2. Busca por termo no título
        let by_title = db.search_songs("porque").unwrap();
        assert_eq!(by_title.len(), 1);
        assert_eq!(by_title[0].id, "song-123");
        assert_eq!(by_title[0].tags, vec!["Harpa Cristã", "Louvor"]);
        assert_eq!(
            by_title[0].audio_url,
            Some("/api/media/files/audios/porque_ele_vive.mp3".into())
        );

        // 2.1 Lista todas as tags
        let all_tags = db.list_all_song_tags().unwrap();
        assert_eq!(all_tags, vec!["Harpa Cristã", "Louvor"]);

        // 2.2 Teste de salvamento em lote (batch)
        let song2 = Song {
            id: "song-456".into(),
            title: "Grandioso És Tu".into(),
            artist: "Harpa Cristã".into(),
            album: None,
            composer: None,
            song_key: Some("A".into()),
            bpm: None,
            sections: vec![],
            lyrics_raw: "Senhor meu Deus".into(),
            tags: vec!["Harpa Cristã".into(), "Adoração".into()],
            audio_url: None,
        };
        db.save_songs_batch(&[song2], ts(2026, 10, 28, 21, 0))
            .unwrap();
        let loaded_batch = db
            .get_song("song-456")
            .unwrap()
            .expect("encontra música em lote");
        assert_eq!(loaded_batch.title, "Grandioso És Tu");
        assert_eq!(loaded_batch.tags, vec!["Adoração", "Harpa Cristã"]);

        // 3. Busca FTS5 por termo que só existe no meio da letra ("sepulcro" não existe aqui, mas "morrer" existe)
        let by_lyrics = db.search_songs("morrer").unwrap();
        assert_eq!(by_lyrics.len(), 1);
        assert_eq!(by_lyrics[0].title, "Porque Ele Vive");

        // 4. Busca por artista
        let by_artist = db.search_songs("Harpa").unwrap();
        assert_eq!(by_artist.len(), 2);

        // 5. Exclusão
        assert!(db.delete_song("song-123").unwrap());
        assert!(db.get_song("song-123").unwrap().is_none());
        assert!(db.search_songs("porque").unwrap().is_empty());
    }

    #[test]
    fn upgrades_and_restores_legacy_setlist_selection() {
        let dir = tempfile::tempdir().unwrap();
        for active in [0, 1] {
            let path = dir.path().join(format!("old-{active}.db"));
            let old = Database::open(&path).unwrap();
            old.conn
                .execute_batch("DROP INDEX idx_single_active_setlist; PRAGMA user_version=13;")
                .unwrap();
            for id in ["b", "a", "c"] {
                old.conn.execute("INSERT INTO setlists(id,title,is_active,created_at,updated_at) VALUES (?1,?1,?2,'',?3)",rusqlite::params![id,active,if id=="c"{"1"}else{"2"}]).unwrap();
            }
            drop(old);
            let mut restored = Database::open(&dir.path().join("restore.db")).unwrap();
            restored.restore_from_file(&path).unwrap();
            assert_eq!(restored.count_setlists().unwrap(), 3);
            assert_eq!(restored.get_active_setlist().unwrap().unwrap().id, "a");
            assert!(
                restored
                    .conn
                    .execute("UPDATE setlists SET is_active=1 WHERE id='b'", [])
                    .is_err()
            );
        }
    }

    #[test]
    fn invalid_setlist_items_are_not_an_empty_program() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("db")).unwrap();
        db.conn.execute("INSERT INTO setlists(id,title,items_json,is_active,created_at,updated_at) VALUES ('a','A','[',1,'','')", []).unwrap();
        assert!(db.get_setlist("a").is_err());
        assert!(db.list_setlists().is_err());
        assert!(db.get_active_setlist().is_err());
        let raw: String = db
            .conn
            .query_row("SELECT items_json FROM setlists", [], |r| r.get(0))
            .unwrap();
        assert_eq!(raw, "[");
    }

    #[test]
    fn save_and_manage_multiple_setlists_works() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        let s1 = Setlist {
            id: "set-1".into(),
            title: "Culto de Domingo - Manhã".into(),
            description: Some("Culto com louvores de celebração".into()),
            wallpaper_path: Some("/media/wallpapers/worship.jpg".into()),
            wallpaper_mode: Some("cover".into()),
            items: vec![MediaItem {
                id: "song-1".into(),
                title: "Porque Ele Vive".into(),
                artist_or_ref: None,
                kind: op_core::MediaKind::Song,
                slides: vec![],
                align_h: None,
                align_v: None,
                lower_image_url: None,
                audio_url: None,
            }],
            is_active: true,
            created_at: "".into(),
            updated_at: "".into(),
        };

        let s2 = Setlist {
            id: "set-2".into(),
            title: "Culto de Domingo - Noite".into(),
            description: Some("Culto evangelístico".into()),
            wallpaper_path: None,
            wallpaper_mode: Some("contain".into()),
            items: vec![],
            is_active: false,
            created_at: "".into(),
            updated_at: "".into(),
        };

        db.save_setlist(&s1).unwrap();
        db.save_setlist(&s2).unwrap();

        let active = db.get_active_setlist().unwrap().unwrap();
        assert_eq!(active.id, "set-1");
        assert_eq!(active.title, "Culto de Domingo - Manhã");
        assert_eq!(active.items.len(), 1);

        let list = db.list_setlists().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "set-1"); // active first

        assert!(db.set_active_setlist("missing").is_err());
        drop(db);
        let mut db = Database::open(&dir.path().join("open-presenter.db")).unwrap();
        assert_eq!(db.get_active_setlist().unwrap().unwrap().id, "set-1");
        db.set_active_setlist("set-2").unwrap();
        assert_eq!(
            db.list_setlists()
                .unwrap()
                .iter()
                .filter(|s| s.is_active)
                .count(),
            1
        );
        db.set_active_setlist("set-2").unwrap();
        let active2 = db.get_active_setlist().unwrap().unwrap();
        assert_eq!(active2.id, "set-2");

        // Deleta
        assert!(db.delete_setlist("set-1").unwrap().is_none());
        assert!(matches!(
            db.delete_setlist("set-2"),
            Err(DbError::LastSetlist)
        ));
        db.save_setlist(&s1).unwrap();
        db.conn
            .execute("UPDATE setlists SET items_json='[' WHERE id='set-2'", [])
            .unwrap();
        assert!(db.delete_setlist("set-1").is_err());
        assert!(db.set_active_setlist("set-2").is_err());
        assert_eq!(db.get_active_setlist().unwrap().unwrap().id, "set-1");
        db.save_setlist(&s2).unwrap();
        assert_eq!(db.delete_setlist("set-1").unwrap().unwrap().id, "set-2");
        assert_eq!(db.list_setlists().unwrap().len(), 1);
    }

    #[test]
    fn save_and_manage_media_folders_works() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        let f1 = MediaFolder {
            id: "folder-1".into(),
            name: "Imagens do Culto".into(),
            path: "/dummy/path/culto".into(),
            kind: "images".into(),
            created_at: "2026-10-29T10:00:00.000Z".into(),
            subfolders: Vec::new(),
        };

        db.save_media_folder(&f1).unwrap();
        let list = db.list_media_folders().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "folder-1");
        assert_eq!(list[0].name, "Imagens do Culto");

        assert!(db.delete_media_folder("folder-1").unwrap());
        assert_eq!(db.list_media_folders().unwrap().len(), 0);
    }

    #[test]
    fn test_teams_crud_and_roster_management_works() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Database::open(&dir.path().join("open-presenter.db")).unwrap();

        // 1. Testa Departamentos
        let depts = db.list_team_departments().unwrap();
        assert_eq!(depts.len(), 5);

        // Cria novo departamento
        let new_dept = UpsertTeamDepartment {
            name: "Recepção / Apoio".into(),
            description: Some("Recepção de novos membros".into()),
            color: Some("#ec4899".into()),
            icon: Some("HeartHandshake".into()),
            display_order: Some(6),
        };
        let created_dept = db.save_team_department("recepcao", &new_dept).unwrap();
        assert_eq!(created_dept.name, "Recepção / Apoio");
        assert_eq!(db.list_team_departments().unwrap().len(), 6);

        // 2. Testa Membros
        let member_data = UpsertTeamMember {
            name: "Claudio Silva".into(),
            phone: Some("11988887777".into()),
            email: Some("claudio@example.com".into()),
            avatar_url: None,
            color: Some("#3b82f6".into()),
            role: Some("leader".into()),
            can_control_remote: Some(true),
            pin: Some("1234".into()),
            notes: Some("Disponível aos domingos".into()),
            is_active: Some(true),
            department_ids: vec!["projecao".into(), "stories".into()],
        };
        let member = db.save_team_member(None, &member_data).unwrap();
        assert_eq!(member.name, "Claudio Silva");
        assert_eq!(member.role, "leader");
        assert!(member.can_control_remote);
        assert_eq!(member.pin, Some("1234".into()));
        assert_eq!(member.department_ids.len(), 2);

        let members = db.list_team_members(false).unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].role, "leader");

        // 3. Testa Escala de Culto (Service Roster)
        let roster_data = UpsertServiceRoster {
            title: "Culto de Celebração - Domingo".into(),
            service_date: "2026-11-08".into(),
            service_time: Some("19:00".into()),
            notes: Some("Culto especial de ceia".into()),
            is_active: Some(true),
            items: vec![UpsertServiceRosterItem {
                department_id: "projecao".into(),
                member_id: member.id.clone(),
                role: Some("lead".into()),
                status: Some("confirmed".into()),
                role_notes: Some("Operador principal".into()),
            }],
        };

        let roster = db.save_service_roster(None, &roster_data).unwrap();
        assert_eq!(roster.title, "Culto de Celebração - Domingo");
        assert!(roster.is_active);
        assert_eq!(roster.items.len(), 1);
        assert_eq!(roster.items[0].status, "confirmed");

        // Escala ativa
        let active = db.get_active_service_roster().unwrap().unwrap();
        assert_eq!(active.id, roster.id);

        // Adiciona segundo voluntário como auxiliar
        let item2 = UpsertServiceRosterItem {
            department_id: "projecao".into(),
            member_id: member.id.clone(),
            role: Some("assistant".into()),
            status: Some("pending".into()),
            role_notes: Some("Apoio na mesa".into()),
        };
        let added_item = db.assign_service_roster_item(&roster.id, &item2).unwrap();
        assert_eq!(added_item.role, "assistant");

        let updated_roster = db.get_service_roster(&roster.id).unwrap().unwrap();
        assert_eq!(updated_roster.items.len(), 2);

        // Remove item
        assert!(
            db.remove_service_roster_item(&roster.id, &added_item.id)
                .unwrap()
        );
        let updated_roster2 = db.get_service_roster(&roster.id).unwrap().unwrap();
        assert_eq!(updated_roster2.items.len(), 1);
    }

    #[test]
    fn test_backup_and_restore_database() {
        let temp_dir = tempfile::tempdir().unwrap();
        let db_a_path = temp_dir.path().join("db_a.sqlite");
        let db_b_path = temp_dir.path().join("db_b.sqlite");
        let backup_path = temp_dir.path().join("backup.sqlite");

        // 1. Cria DB A e insere dados
        let db_a = Database::open(&db_a_path).unwrap();
        let song = Song {
            id: "song-backup-1".into(),
            title: "Graça Maravilhosa".into(),
            artist: "John Newton".into(),
            album: None,
            composer: Some("John Newton".into()),
            song_key: Some("G".into()),
            bpm: Some(72),
            lyrics_raw: "Graça maravilhosa, quão doce o som".into(),
            sections: vec![SongSection {
                section_type: Some(SectionType::Verse),
                label: "Verso 1".into(),
                lines: vec!["Graça maravilhosa, quão doce o som".into()],
            }],
            tags: vec!["Tradicional".into()],
            audio_url: Some("/api/media/files/audios/graca.mp3".into()),
        };
        db_a.save_song(&song, Utc::now()).unwrap();
        db_a.set_setting("theme", "dracula").unwrap();

        assert_eq!(db_a.count_songs().unwrap(), 1);

        // 2. Faz backup para o arquivo backup_path
        db_a.backup_to_file(&backup_path).unwrap();
        assert!(backup_path.exists());

        // 3. Abre DB B (vazio) e restaura a partir do backup
        let mut db_b = Database::open(&db_b_path).unwrap();
        assert_eq!(db_b.count_songs().unwrap(), 0);

        db_b.restore_from_file(&backup_path).unwrap();

        // 4. Verifica se os dados foram restaurados fielmente
        assert_eq!(db_b.count_songs().unwrap(), 1);
        let restored_song = db_b.get_song("song-backup-1").unwrap().unwrap();
        assert_eq!(restored_song.title, "Graça Maravilhosa");
        assert_eq!(
            restored_song.audio_url.as_deref(),
            Some("/api/media/files/audios/graca.mp3")
        );
        let restored_setting = db_b.get_setting("theme").unwrap().unwrap();
        assert_eq!(restored_setting, "dracula");
    }

    #[test]
    fn test_restore_rejects_newer_schema() {
        let temp_dir = tempfile::tempdir().unwrap();
        let backup_path = temp_dir.path().join("future_backup.sqlite");
        let target_path = temp_dir.path().join("target.sqlite");

        // Cria um banco com user_version no futuro
        {
            let conn = Connection::open(&backup_path).unwrap();
            conn.pragma_update(None, "user_version", 999).unwrap();
        }

        let mut target_db = Database::open(&target_path).unwrap();
        let err = target_db.restore_from_file(&backup_path).unwrap_err();
        match err {
            DbError::SchemaTooNew(v, max) => {
                assert_eq!(v, 999);
                assert_eq!(max, Database::MIGRATIONS_COUNT);
            }
            other => panic!("Esperado SchemaTooNew, obteve: {:?}", other),
        }
    }

    #[test]
    fn test_restore_rejects_corrupted_file() {
        let temp_dir = tempfile::tempdir().unwrap();
        let corrupt_path = temp_dir.path().join("corrupt.sqlite");
        let target_path = temp_dir.path().join("target.sqlite");

        // Escreve bytes aleatórios
        std::fs::write(&corrupt_path, b"nao_sou_um_banco_sqlite_valido_12345").unwrap();

        let mut target_db = Database::open(&target_path).unwrap();
        let err = target_db.restore_from_file(&corrupt_path).unwrap_err();
        assert!(matches!(err, DbError::Open(_) | DbError::Read(_)));
    }

    #[test]
    fn test_looks_like_bible_json_detects_json_and_sqlite() {
        assert!(looks_like_bible_json(b"[]"));
        assert!(looks_like_bible_json(b"{\"books\": []}"));
        assert!(looks_like_bible_json(b" \n\t{\"books\": []}"));
        let mut with_bom = vec![0xEF, 0xBB, 0xBF];
        with_bom.extend_from_slice("[{\"name\": \"Gênesis\"}]".as_bytes());
        assert!(looks_like_bible_json(&with_bom));
        assert!(!looks_like_bible_json(b"SQLite format 3\0"));
        assert!(!looks_like_bible_json(b"\0\0\0\0"));
    }

    #[test]
    fn test_convert_bible_json_with_bom_and_abbrev_typo() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");

        let json = serde_json::json!([
            {
                "name": "1 Timóteo",
                "abbrev": "1Tn",
                "chapters": [
                    ["Paulo, apóstolo de Cristo Jesus", "a Timóteo, meu verdadeiro filho na fé"],
                    ["Esta é uma palavra fiel"]
                ]
            },
            {
                "name": "João",
                "abbrev": "Jo",
                "chapters": [
                    ["No princípio era o Verbo", "e o Verbo estava com Deus"],
                    ["Porque Deus amou o mundo"]
                ]
            }
        ]);
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(json.to_string().as_bytes());

        assert!(looks_like_bible_json(&bytes));
        convert_bible_json_to_sqlite(
            &bytes,
            &target_path,
            Some("Nova Versão Transformadora"),
            Some("NVT"),
        )
        .unwrap();

        assert!(target_path.exists());

        let reader = BibleReader::open(&target_path).unwrap();
        reader.validate_schema().unwrap();
        assert_eq!(reader.get_stats().unwrap(), (2, 6));
        assert_eq!(
            reader.get_metadata("name").unwrap().as_deref(),
            Some("Nova Versão Transformadora")
        );
        assert_eq!(
            reader.get_metadata("abbreviation").unwrap().as_deref(),
            Some("NVT")
        );

        let books = reader.get_books().unwrap();
        assert_eq!(books.len(), 2);

        let timoteo = books.iter().find(|b| b.id == 54).unwrap();
        assert_eq!(timoteo.name, "1 Timóteo");
        assert_eq!(timoteo.testament_reference_id, 2);
        assert_eq!(timoteo.chapter_count, 2);

        let joao = books.iter().find(|b| b.id == 43).unwrap();
        assert_eq!(joao.name, "João");
        assert_eq!(joao.chapter_count, 2);

        assert_eq!(reader.get_chapters(54).unwrap(), vec![1, 2]);
        let verses = reader.get_verses(43, 1).unwrap();
        assert_eq!(verses.len(), 2);
        assert_eq!(verses[0].verse, 1);
        assert_eq!(verses[0].text, "No princípio era o Verbo");

        let search = reader.search_verses("Verbo", 10, false).unwrap();
        assert_eq!(search.len(), 2);
        assert_eq!(search[0].book_name, "João");
        assert_eq!(search[0].chapter, 1);
        assert_eq!(search[0].verse, 1);
    }

    #[test]
    fn test_convert_bible_json_accepts_books_object() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes = r#"{"books":[{"name":"Gênesis","chapters":[["No princípio"]]}]}"#.as_bytes();

        convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap();

        let reader = BibleReader::open(&target_path).unwrap();
        assert_eq!(reader.get_stats().unwrap(), (1, 1));
        assert!(reader.get_metadata("name").unwrap().is_none());
        assert_eq!(reader.get_verses(1, 1).unwrap()[0].text, "No princípio");
    }

    #[test]
    fn test_convert_bible_json_preserves_verse_numbers_with_empty_verse() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes = r#"[{"name":"Gênesis","chapters":[["v1", "", "v3"]]}]"#.as_bytes();

        convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap();

        let reader = BibleReader::open(&target_path).unwrap();
        let verses = reader.get_verses(1, 1).unwrap();
        assert_eq!(verses.len(), 2);
        assert_eq!(verses[0].verse, 1);
        assert_eq!(verses[0].text, "v1");
        assert_eq!(verses[1].verse, 3);
        assert_eq!(verses[1].text, "v3");
    }

    #[test]
    fn test_convert_bible_json_accepts_verse_as_string_array() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes =
            r#"[{"name":"Gênesis","chapters":[[["parte 1","parte 2"],["","parte 3"," "],[]]]}]"#
                .as_bytes();

        convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap();

        let reader = BibleReader::open(&target_path).unwrap();
        let verses = reader.get_verses(1, 1).unwrap();
        assert_eq!(verses.len(), 2);
        assert_eq!(verses[0].verse, 1);
        assert_eq!(verses[0].text, "parte 1 parte 2");
        assert_eq!(verses[1].verse, 2);
        assert_eq!(verses[1].text, "parte 3");
    }

    #[test]
    fn test_convert_bible_json_accepts_verse_as_object() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes = r#"[{"name":"Gênesis","chapters":[[{"text":"  No princípio  "},{"verse":"e a terra era sem forma"},{"content":"Haja luz"}]]}]"#.as_bytes();

        convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap();

        let reader = BibleReader::open(&target_path).unwrap();
        let verses = reader.get_verses(1, 1).unwrap();
        assert_eq!(verses.len(), 3);
        assert_eq!(verses[0].text, "No princípio");
        assert_eq!(verses[1].text, "e a terra era sem forma");
        assert_eq!(verses[2].text, "Haja luz");
    }

    #[test]
    fn test_convert_bible_json_rejects_verse_object_without_text() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes = r#"[{"name":"Gênesis","chapters":[[{"number":1}]]}]"#.as_bytes();

        let err = convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap_err();
        assert!(err.contains("inválido"), "erro inesperado: {err}");
        assert!(!target_path.exists());
    }

    #[test]
    fn test_convert_bible_json_rejects_invalid_json() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");

        let err = convert_bible_json_to_sqlite(b"{ isso nao e json", &target_path, None, None)
            .unwrap_err();
        assert!(err.contains("JSON inválido"), "erro inesperado: {err}");
        assert!(!target_path.exists());
    }

    #[test]
    fn test_convert_bible_json_rejects_without_verses() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes = r#"[{"name":"Gênesis","chapters":[[], ["   "]]}]"#.as_bytes();

        let err = convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap_err();
        assert!(
            err.contains("nenhum versículo válido"),
            "erro inesperado: {err}"
        );
        assert!(!target_path.exists());
    }

    #[test]
    fn test_convert_bible_json_rejects_empty_books() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");

        let err = convert_bible_json_to_sqlite(b"[]", &target_path, None, None).unwrap_err();
        assert!(err.contains("nenhum livro"), "erro inesperado: {err}");
        assert!(!target_path.exists());
    }

    #[test]
    fn test_convert_bible_json_rejects_invalid_chapter() {
        let temp_dir = tempfile::tempdir().unwrap();
        let target_path = temp_dir.path().join("biblia.sqlite");
        let bytes = r#"[{"name":"Gênesis","chapters":[["ok", 42]]}]"#.as_bytes();

        let err = convert_bible_json_to_sqlite(bytes, &target_path, None, None).unwrap_err();
        assert!(err.contains("inválido"), "erro inesperado: {err}");
        assert!(!target_path.exists());
    }
}
