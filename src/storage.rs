use rusqlite::{params, Connection, Result};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub folder_name: String,
    pub is_default: bool,
    pub color: String,
}

#[derive(Debug, Clone)]
pub struct Bookmark {
    pub id: i64,
    pub profile_id: i64,
    pub title: String,
    pub url: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub id: i64,
    pub profile_id: i64,
    pub title: String,
    pub url: String,
    pub visited_at: i64,
}

#[derive(Debug, Clone)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub is_active: bool,
    pub position: i64,
    pub is_pinned: bool,
    pub group_name: Option<String>,
    pub group_color: Option<String>,
}

pub struct Storage {
    conn: Connection,
    pub base_dir: PathBuf,
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Storage {
    pub fn open() -> Result<Self> {
        Self::open_at(default_data_dir())
    }

    pub fn open_at(base_dir: PathBuf) -> Result<Self> {
        let _ = std::fs::create_dir_all(&base_dir);
        let db_path = base_dir.join("rustyx.db");
        let conn = Connection::open(db_path)?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;

             CREATE TABLE IF NOT EXISTS profiles (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 folder_name TEXT NOT NULL UNIQUE,
                 is_default INTEGER NOT NULL DEFAULT 0,
                 color TEXT NOT NULL DEFAULT '#c8a26d'
             );

             CREATE TABLE IF NOT EXISTS bookmarks (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 profile_id INTEGER NOT NULL,
                 title TEXT NOT NULL,
                 url TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 UNIQUE(profile_id, url)
             );

             CREATE TABLE IF NOT EXISTS history (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 profile_id INTEGER NOT NULL,
                 title TEXT NOT NULL,
                 url TEXT NOT NULL,
                 visited_at INTEGER NOT NULL
             );

             CREATE INDEX IF NOT EXISTS idx_history_profile_time
                 ON history(profile_id, visited_at DESC);

             CREATE TABLE IF NOT EXISTS session_tabs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 profile_id INTEGER NOT NULL,
                 url TEXT NOT NULL,
                 title TEXT NOT NULL,
                 is_active INTEGER NOT NULL DEFAULT 0,
                 position INTEGER NOT NULL DEFAULT 0,
                 is_pinned INTEGER NOT NULL DEFAULT 0,
                 group_name TEXT,
                 group_color TEXT
             );

             CREATE TABLE IF NOT EXISTS adblock_whitelist (
                 domain TEXT PRIMARY KEY
             );

             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS notification_permissions (
                 domain TEXT PRIMARY KEY,
                 allowed INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS dark_exceptions (
                 domain TEXT PRIMARY KEY
             );",
        )?;

        // Safe migration for existing databases lacking profiles.color or session_tabs group/pin columns
        let _ = conn.execute(
            "ALTER TABLE profiles ADD COLUMN color TEXT NOT NULL DEFAULT '#c8a26d'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE session_tabs ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute("ALTER TABLE session_tabs ADD COLUMN group_name TEXT", []);
        let _ = conn.execute("ALTER TABLE session_tabs ADD COLUMN group_color TEXT", []);

        let storage = Self { conn, base_dir };
        storage.ensure_default_profile()?;
        Ok(storage)
    }

    pub fn profile_data_dir(&self, folder_name: &str) -> PathBuf {
        let dir = self.base_dir.join("profiles").join(folder_name);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub fn filters_dir(&self) -> PathBuf {
        let dir = self.base_dir.join("filters");
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn ensure_default_profile(&self) -> Result<()> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM profiles", [], |r| r.get(0))?;
        if count == 0 {
            self.conn.execute(
                "INSERT INTO profiles (name, folder_name, is_default, color) VALUES (?1, ?2, 1, ?3)",
                params!["Personal", "default", "#c8a26d"],
            )?;
        }
        Ok(())
    }

    pub fn list_profiles(&self) -> Result<Vec<Profile>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, folder_name, is_default, color FROM profiles ORDER BY is_default DESC, id ASC")?;
        let rows = stmt.query_map([], |r| {
            Ok(Profile {
                id: r.get(0)?,
                name: r.get(1)?,
                folder_name: r.get(2)?,
                is_default: r.get::<_, i64>(3)? != 0,
                color: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn create_profile(&self, name: &str, color: &str) -> Result<Profile> {
        let clean_name = name.trim();
        let display = if clean_name.is_empty() {
            "Space"
        } else {
            clean_name
        };
        let clean_color = if color.trim().is_empty() {
            "#8ab4c9"
        } else {
            color.trim()
        };
        let folder_name = format!("space_{}", now_unix());
        self.conn.execute(
            "INSERT INTO profiles (name, folder_name, is_default, color) VALUES (?1, ?2, 0, ?3)",
            params![display, folder_name, clean_color],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(Profile {
            id,
            name: display.to_string(),
            folder_name,
            is_default: false,
            color: clean_color.to_string(),
        })
    }

    pub fn rename_profile(&self, id: i64, new_name: &str) -> Result<()> {
        let clean = new_name.trim();
        if !clean.is_empty() {
            self.conn.execute(
                "UPDATE profiles SET name = ?1 WHERE id = ?2",
                params![clean, id],
            )?;
        }
        Ok(())
    }

    pub fn update_profile_color(&self, id: i64, color: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE profiles SET color = ?1 WHERE id = ?2",
            params![color.trim(), id],
        )?;
        Ok(())
    }

    pub fn delete_profile(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM bookmarks WHERE profile_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM history WHERE profile_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM session_tabs WHERE profile_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM profiles WHERE id = ?1 AND is_default = 0", params![id])?;
        Ok(())
    }

    pub fn add_bookmark(&self, profile_id: i64, title: &str, url: &str) -> Result<()> {
        let clean_title = if title.trim().is_empty() { url } else { title.trim() };
        self.conn.execute(
            "INSERT INTO bookmarks (profile_id, title, url, created_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(profile_id, url) DO UPDATE SET title = excluded.title",
            params![profile_id, clean_title, url, now_unix()],
        )?;
        Ok(())
    }

    pub fn remove_bookmark(&self, profile_id: i64, url: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM bookmarks WHERE profile_id = ?1 AND url = ?2",
            params![profile_id, url],
        )?;
        Ok(())
    }

    pub fn is_bookmarked(&self, profile_id: i64, url: &str) -> bool {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM bookmarks WHERE profile_id = ?1 AND url = ?2",
                params![profile_id, url],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)
            .unwrap_or(false)
    }

    pub fn list_bookmarks(&self, profile_id: i64) -> Result<Vec<Bookmark>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, profile_id, title, url, created_at
             FROM bookmarks
             WHERE profile_id = ?1
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            Ok(Bookmark {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                title: r.get(2)?,
                url: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn record_history(&self, profile_id: i64, title: &str, url: &str) -> Result<()> {
        if url.is_empty() || url.starts_with("about:") || url.starts_with("data:") {
            return Ok(());
        }
        let clean_title = if title.trim().is_empty() { url } else { title.trim() };
        self.conn.execute(
            "INSERT INTO history (profile_id, title, url, visited_at) VALUES (?1, ?2, ?3, ?4)",
            params![profile_id, clean_title, url, now_unix()],
        )?;
        // Keep history lean (last 5000 entries per profile)
        let _ = self.conn.execute(
            "DELETE FROM history
             WHERE profile_id = ?1 AND id NOT IN (
                 SELECT id FROM history WHERE profile_id = ?1 ORDER BY visited_at DESC LIMIT 5000
             )",
            params![profile_id],
        );
        Ok(())
    }

    pub fn list_history(&self, profile_id: i64, limit: i64) -> Result<Vec<HistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, profile_id, title, url, visited_at
             FROM history
             WHERE profile_id = ?1
             ORDER BY visited_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![profile_id, limit], |r| {
            Ok(HistoryEntry {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                title: r.get(2)?,
                url: r.get(3)?,
                visited_at: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn clear_history(&self, profile_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM history WHERE profile_id = ?1",
            params![profile_id],
        )?;
        Ok(())
    }

    pub fn save_session(&self, profile_id: i64, tabs: &[SavedTab]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM session_tabs WHERE profile_id = ?1",
            params![profile_id],
        )?;
        for tab in tabs {
            if tab.url.is_empty() {
                continue;
            }
            tx.execute(
                "INSERT INTO session_tabs (profile_id, url, title, is_active, position, is_pinned, group_name, group_color)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    profile_id,
                    tab.url,
                    tab.title,
                    if tab.is_active { 1 } else { 0 },
                    tab.position,
                    if tab.is_pinned { 1 } else { 0 },
                    tab.group_name,
                    tab.group_color
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_session(&self, profile_id: i64) -> Result<Vec<SavedTab>> {
        let mut stmt = self.conn.prepare(
            "SELECT url, title, is_active, position, is_pinned, group_name, group_color
             FROM session_tabs
             WHERE profile_id = ?1
             ORDER BY position ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| {
            Ok(SavedTab {
                url: r.get(0)?,
                title: r.get(1)?,
                is_active: r.get::<_, i64>(2)? != 0,
                position: r.get(3)?,
                is_pinned: r.get::<_, i64>(4).unwrap_or(0) != 0,
                group_name: r.get(5).unwrap_or(None),
                group_color: r.get(6).unwrap_or(None),
            })
        })?;
        rows.collect()
    }

    pub fn list_whitelisted_domains(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT domain FROM adblock_whitelist")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect()
    }

    pub fn set_domain_whitelisted(&self, domain: &str, whitelisted: bool) -> Result<()> {
        let d = domain.trim().to_ascii_lowercase();
        if d.is_empty() {
            return Ok(());
        }
        if whitelisted {
            self.conn.execute(
                "INSERT OR IGNORE INTO adblock_whitelist (domain) VALUES (?1)",
                params![d],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM adblock_whitelist WHERE domain = ?1",
                params![d],
            )?;
        }
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn export_db_path(&self) -> PathBuf {
        Path::new(&self.base_dir).join("rustyx.db")
    }

    pub fn list_notification_permissions(&self) -> Result<Vec<(String, bool)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT domain, allowed FROM notification_permissions ORDER BY domain ASC")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)))?;
        rows.collect()
    }

    pub fn set_notification_permission(&self, domain: &str, allowed: bool) -> Result<()> {
        let d = domain.trim().to_ascii_lowercase();
        if d.is_empty() {
            return Ok(());
        }
        self.conn.execute(
            "INSERT INTO notification_permissions (domain, allowed) VALUES (?1, ?2)
             ON CONFLICT(domain) DO UPDATE SET allowed = excluded.allowed",
            params![d, if allowed { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn remove_notification_permission(&self, domain: &str) -> Result<()> {
        let d = domain.trim().to_ascii_lowercase();
        self.conn.execute(
            "DELETE FROM notification_permissions WHERE domain = ?1",
            params![d],
        )?;
        Ok(())
    }

    pub fn list_dark_exceptions(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT domain FROM dark_exceptions ORDER BY domain ASC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect()
    }

    pub fn set_dark_exception(&self, domain: &str, excluded: bool) -> Result<()> {
        let d = domain.trim().to_ascii_lowercase();
        if d.is_empty() {
            return Ok(());
        }
        if excluded {
            self.conn.execute(
                "INSERT OR IGNORE INTO dark_exceptions (domain) VALUES (?1)",
                params![d],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM dark_exceptions WHERE domain = ?1",
                params![d],
            )?;
        }
        Ok(())
    }
}

fn default_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("Rustyx");
    }
    PathBuf::from(".").join("rustyx_data")
}
