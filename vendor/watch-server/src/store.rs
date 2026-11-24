use crate::media::UserData;
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    pub id: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Entry {
    pub id: String,
    pub item: String,
}

pub struct Playlist {
    pub id: String,
    pub name: String,
    pub items: Vec<Entry>,
}

#[derive(Clone, Copy)]
pub enum Shelf {
    Resume,
    Played,
    Favorite,
    Recent,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).context("could not open watch database")?;
        conn.busy_timeout(Duration::from_secs(4))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, val TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS auth_sessions (
                token TEXT PRIMARY KEY, user_id TEXT NOT NULL, revision TEXT NOT NULL, expires INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS auth_sessions_by_user ON auth_sessions(user_id, expires);
            CREATE TABLE IF NOT EXISTS user_items (
                user_id TEXT NOT NULL, item TEXT NOT NULL, data TEXT NOT NULL,
                position INTEGER NOT NULL, played INTEGER NOT NULL, favorite INTEGER NOT NULL, touched INTEGER NOT NULL,
                PRIMARY KEY (user_id,item)
            );
            CREATE INDEX IF NOT EXISTS user_items_recent ON user_items(user_id,touched DESC);
            CREATE TABLE IF NOT EXISTS preferences (user_id TEXT PRIMARY KEY, data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS playlists (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, name TEXT NOT NULL, data TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS playlists_by_user ON playlists(user_id);")?;
        conn.execute(
            "INSERT OR IGNORE INTO settings(key,val) VALUES ('id',?1)",
            [Uuid::new_v4().simple().to_string()],
        )?;
        let id = conn.query_row("SELECT val FROM settings WHERE key='id'", [], |row| {
            row.get(0)
        })?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            id,
        })
    }

    async fn run<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let mut conn = conn
                .lock()
                .map_err(|_| anyhow::anyhow!("watch database is unavailable"))?;
            f(&mut conn)
        })
        .await?
    }

    pub async fn add_session(&self, token: String, user: String, revision: String) -> Result<()> {
        self.run(move |db| {
            let tx = db.transaction()?;
            let now = OffsetDateTime::now_utc().unix_timestamp();
            tx.execute("DELETE FROM auth_sessions WHERE expires<=?1 OR (user_id=?2 AND revision!=?3)", params![now, user, revision])?;
            tx.execute("DELETE FROM auth_sessions WHERE token IN (SELECT token FROM auth_sessions WHERE user_id=?1 ORDER BY expires DESC LIMIT -1 OFFSET 31)", [&user])?;
            tx.execute("INSERT INTO auth_sessions (token,user_id,revision,expires) VALUES (?1,?2,?3,?4)", params![token, user, revision, now + 30 * 86400])?;
            tx.commit()?;
            Ok(())
        }).await
    }

    pub async fn session(&self, token: String) -> Result<Option<(String, String)>> {
        self.run(move |db| {
            Ok(db
                .query_row(
                    "SELECT user_id,revision FROM auth_sessions WHERE token=?1 AND expires>?2",
                    params![token, OffsetDateTime::now_utc().unix_timestamp()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?)
        })
        .await
    }

    pub async fn logout(&self, token: String) -> Result<()> {
        self.run(move |db| {
            db.execute("DELETE FROM auth_sessions WHERE token=?1", [token])?;
            Ok(())
        })
        .await
    }

    pub async fn user_data(
        &self,
        user: String,
        ids: Vec<String>,
    ) -> Result<HashMap<String, UserData>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        self.run(move |db| {
            let mut stmt =
                db.prepare_cached("SELECT data FROM user_items WHERE user_id=?1 AND item=?2")?;
            let mut out = HashMap::new();
            for id in ids {
                let data: Option<String> = stmt
                    .query_row(params![user, id], |row| row.get(0))
                    .optional()?;
                if let Some(data) = data {
                    out.insert(id, serde_json::from_str(&data)?);
                }
            }
            Ok(out)
        })
        .await
    }

    pub async fn shelf(
        &self,
        user: String,
        kind: Shelf,
        start: usize,
        limit: usize,
    ) -> Result<(Vec<(String, UserData)>, usize)> {
        self.run(move |db| {
            let condition = match kind { Shelf::Resume => "played=0 AND position>0", Shelf::Played => "played=1", Shelf::Favorite => "favorite=1", Shelf::Recent => "touched>0 AND (played=1 OR position>0)" };
            let total: i64 = db.query_row(&format!("SELECT count(*) FROM user_items WHERE user_id=?1 AND ({condition})"), [&user], |row| row.get(0))?;
            let sql = format!("SELECT item,data FROM user_items WHERE user_id=?1 AND ({condition}) ORDER BY touched DESC,item LIMIT ?2 OFFSET ?3");
            let mut stmt = db.prepare_cached(&sql)?;
            let rows = stmt.query_map(params![user, limit as i64, start as i64], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
            let mut items = Vec::new();
            for row in rows { let (id, data) = row?; items.push((id, serde_json::from_str(&data)?)); }
            Ok((items, usize::try_from(total)?))
        }).await
    }

    pub async fn update_item(
        &self,
        user: String,
        item: String,
        touched: bool,
        patch: impl FnOnce(&mut UserData) + Send + 'static,
    ) -> Result<UserData> {
        self.run(move |db| {
            let tx = db.transaction()?;
            let old: Option<(String, i64)> = tx.query_row("SELECT data,touched FROM user_items WHERE user_id=?1 AND item=?2", params![user,item],
                |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
            let mut data = match &old { Some((json, _)) => serde_json::from_str(json)?, None => UserData::default() };
            patch(&mut data);
            let stamp = if touched { OffsetDateTime::now_utc().unix_timestamp() } else { old.as_ref().map_or(0, |(_, touched)| *touched) };
            tx.execute("INSERT INTO user_items (user_id,item,data,position,played,favorite,touched) VALUES (?1,?2,?3,?4,?5,?6,?7)
                ON CONFLICT(user_id,item) DO UPDATE SET data=excluded.data, position=excluded.position, played=excluded.played, favorite=excluded.favorite, touched=excluded.touched",
                params![user,item,serde_json::to_string(&data)?,i64::try_from(data.playback_position_ticks)?,data.played,data.is_favorite,stamp])?;
            tx.commit()?;
            Ok(data)
        }).await
    }

    pub async fn preferences(&self, user: String) -> Result<Value> {
        self.run(move |db| {
            let data: Option<String> = db
                .query_row(
                    "SELECT data FROM preferences WHERE user_id=?1",
                    [user],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(data
                .map(|data| serde_json::from_str(&data))
                .transpose()?
                .unwrap_or_else(
                    || json!({"EnableNextEpisodeAutoPlay": true, "SubtitleMode": "Default"}),
                ))
        })
        .await
    }

    pub async fn save_preferences(&self, user: String, body: Value) -> Result<()> {
        self.run(move |db| {
            db.execute("INSERT INTO preferences(user_id,data) VALUES (?1,?2) ON CONFLICT(user_id) DO UPDATE SET data=excluded.data", params![user, serde_json::to_string(&body)?])?;
            Ok(())
        }).await
    }

    pub async fn playlists(&self, user: String, id: Option<String>) -> Result<Vec<Playlist>> {
        self.run(move |db| {
            let mut stmt = db.prepare_cached("SELECT id,name,data FROM playlists WHERE user_id=?1 AND (?2 IS NULL OR id=?2) ORDER BY name COLLATE NOCASE,id")?;
            let rows = stmt.query_map(params![user,id], |row| Ok((row.get::<_,String>(0)?, row.get::<_,String>(1)?, row.get::<_,String>(2)?)))?;
            let mut out = Vec::new();
            for row in rows { let (id,name,data) = row?; out.push(Playlist {id,name,items:serde_json::from_str(&data)?}); }
            Ok(out)
        }).await
    }

    pub async fn create_playlist(
        &self,
        user: String,
        name: String,
        items: Vec<Entry>,
    ) -> Result<Option<String>> {
        self.run(move |db| {
            let n: i64 = db.query_row(
                "SELECT count(*) FROM playlists WHERE user_id=?1",
                [&user],
                |r| r.get(0),
            )?;
            if n >= 100 {
                return Ok(None);
            }
            let id = format!("p-{}", Uuid::new_v4().simple());
            db.execute(
                "INSERT INTO playlists(id,user_id,name,data) VALUES (?1,?2,?3,?4)",
                params![id, user, name, serde_json::to_string(&items)?],
            )?;
            Ok(Some(id))
        })
        .await
    }

    pub async fn edit_playlist(
        &self,
        user: String,
        id: String,
        f: impl FnOnce(&mut String, &mut Vec<Entry>) -> bool + Send + 'static,
    ) -> Result<bool> {
        self.run(move |db| {
            let tx = db.transaction()?;
            let current: Option<(String, String)> = tx
                .query_row(
                    "SELECT name,data FROM playlists WHERE user_id=?1 AND id=?2",
                    params![user, id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((mut name, data)) = current else {
                return Ok(false);
            };
            let mut items = serde_json::from_str(&data)?;
            if !f(&mut name, &mut items) {
                return Ok(false);
            }
            tx.execute(
                "UPDATE playlists SET name=?3,data=?4 WHERE user_id=?1 AND id=?2",
                params![user, id, name, serde_json::to_string(&items)?],
            )?;
            tx.commit()?;
            Ok(true)
        })
        .await
    }

    pub async fn delete_playlist(&self, user: String, id: String) -> Result<bool> {
        self.run(move |db| {
            Ok(db.execute(
                "DELETE FROM playlists WHERE user_id=?1 AND id=?2",
                params![user, id],
            )? == 1)
        })
        .await
    }
}
