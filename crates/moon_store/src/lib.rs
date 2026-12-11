//! A typed key-value store in one SQLite file.
//!
//! Made for application state that people never edit by hand (settings, lists, records):
//! one file instead of many small ones, atomic updates of single values, and no full rewrite
//! when one value changes.
//!
//! * **Layout**: one table, keys grouped by namespace (`ns`), so a store needs no schema
//!   migrations when an application adds a kind of value.
//! * **Values**: serde values as MessagePack *with field names*. That is a little larger than a
//!   positional format (bincode, bitcode, postcard), but it is self-describing: a struct that
//!   gains a field with `#[serde(default)]` still reads the values written before, so an
//!   update never throws away the user's state.
//! * **Durability**: WAL with `synchronous = NORMAL`: a write is a single append, a crashed
//!   program never leaves a torn value, and readers do not block the writer.
//! * **Sharing**: [`Store`] is a cheap handle (`Arc`); clones use one connection behind a mutex.
//!   Each call is one short statement, so contention is not a concern for a desktop app.

mod json;
mod tree;

use std::{path::Path, sync::Arc};

use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Serialize, de::DeserializeOwned};

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("cannot encode {ns}/{key}: {source}")]
    Encode { ns: String, key: String, source: rmp_serde::encode::Error },

    #[error("cannot decode {ns}/{key}: {source}")]
    Decode { ns: String, key: String, source: rmp_serde::decode::Error },

    #[error("{0}")]
    Io(#[from] std::io::Error),
}

const SCHEMA: &str = "
    PRAGMA journal_mode = WAL;
    PRAGMA synchronous = NORMAL;
    PRAGMA busy_timeout = 5000;
    CREATE TABLE IF NOT EXISTS kv (
        ns    TEXT NOT NULL,
        key   TEXT NOT NULL,
        value BLOB NOT NULL,
        PRIMARY KEY (ns, key)
    ) WITHOUT ROWID;
";

/// Handle to a store; clone it freely.
#[derive(Debug, Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
}

impl Store {
    /// Open (or create) the store at `path`, creating its directory.
    ///
    /// # Errors
    /// Fails when the directory or the database cannot be created.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    /// A store that lives in memory only (tests, dry runs).
    ///
    /// # Errors
    /// Fails only when SQLite cannot allocate.
    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Arc::new(Mutex::new(conn)) })
    }

    /// # Errors
    /// Fails on a database error or when the stored value does not decode as `T`.
    pub fn get<T: DeserializeOwned>(&self, ns: &str, key: &str) -> Result<Option<T>> {
        get(&self.conn.lock(), ns, key)
    }

    /// Insert or replace a value.
    ///
    /// # Errors
    /// Fails on a database or encoding error.
    pub fn put<T: Serialize + ?Sized>(&self, ns: &str, key: &str, value: &T) -> Result<()> {
        put(&self.conn.lock(), ns, key, value)
    }

    /// Remove a value; returns whether there was one.
    ///
    /// # Errors
    /// Fails on a database error.
    pub fn remove(&self, ns: &str, key: &str) -> Result<bool> {
        remove(&self.conn.lock(), ns, key)
    }

    /// Whether a value exists, without decoding it.
    ///
    /// # Errors
    /// Fails on a database error.
    pub fn contains(&self, ns: &str, key: &str) -> Result<bool> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare_cached("SELECT 1 FROM kv WHERE ns = ?1 AND key = ?2")?;
        Ok(stmt.exists(params![ns, key])?)
    }

    /// The keys of a namespace, in byte order.
    ///
    /// # Errors
    /// Fails on a database error.
    pub fn keys(&self, ns: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare_cached("SELECT key FROM kv WHERE ns = ?1 ORDER BY key")?;
        let keys = stmt.query_map([ns], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(keys)
    }

    /// Run several writes as one transaction: all of them happen, or none.
    ///
    /// # Errors
    /// Returns the closure's error (after rolling back) or a database error.
    pub fn batch<R>(&self, f: impl FnOnce(&Batch<'_>) -> Result<R>) -> Result<R> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let result = f(&Batch { conn: &tx })?;
        tx.commit()?;
        Ok(result)
    }
}

/// Writes inside [`Store::batch`].
#[derive(Debug)]
pub struct Batch<'a> {
    conn: &'a Connection,
}

impl Batch<'_> {
    /// Store an encoded value as it is (an import).
    pub(crate) fn put_raw(&self, ns: &str, key: &str, blob: &[u8]) -> Result<()> {
        let mut stmt = self.conn.prepare_cached("INSERT OR REPLACE INTO kv (ns, key, value) VALUES (?1, ?2, ?3)")?;
        stmt.execute(params![ns, key, blob])?;
        Ok(())
    }

    /// # Errors
    /// See [`Store::get`].
    pub fn get<T: DeserializeOwned>(&self, ns: &str, key: &str) -> Result<Option<T>> {
        get(self.conn, ns, key)
    }

    /// # Errors
    /// See [`Store::put`].
    pub fn put<T: Serialize + ?Sized>(&self, ns: &str, key: &str, value: &T) -> Result<()> {
        put(self.conn, ns, key, value)
    }

    /// # Errors
    /// See [`Store::remove`].
    pub fn remove(&self, ns: &str, key: &str) -> Result<bool> {
        remove(self.conn, ns, key)
    }

    /// Remove a whole namespace.
    ///
    /// # Errors
    /// Fails on a database error.
    pub fn clear(&self, ns: &str) -> Result<usize> {
        Ok(self.conn.prepare_cached("DELETE FROM kv WHERE ns = ?1")?.execute([ns])?)
    }
}

fn get<T: DeserializeOwned>(conn: &Connection, ns: &str, key: &str) -> Result<Option<T>> {
    let mut stmt = conn.prepare_cached("SELECT value FROM kv WHERE ns = ?1 AND key = ?2")?;
    // Decode straight from SQLite's buffer: no copy of the blob.
    let decoded = stmt
        .query_row(params![ns, key], |row| Ok(rmp_serde::from_slice::<T>(row.get_ref(0)?.as_blob()?)))
        .optional()?;
    decoded.transpose().map_err(|source| Error::Decode { ns: ns.to_owned(), key: key.to_owned(), source })
}

fn put<T: Serialize + ?Sized>(conn: &Connection, ns: &str, key: &str, value: &T) -> Result<()> {
    let blob = rmp_serde::to_vec_named(value).map_err(|source| Error::Encode {
        ns: ns.to_owned(),
        key: key.to_owned(),
        source,
    })?;
    let mut stmt = conn.prepare_cached("INSERT OR REPLACE INTO kv (ns, key, value) VALUES (?1, ?2, ?3)")?;
    stmt.execute(params![ns, key, blob])?;
    Ok(())
}

fn remove(conn: &Connection, ns: &str, key: &str) -> Result<bool> {
    Ok(conn.prepare_cached("DELETE FROM kv WHERE ns = ?1 AND key = ?2")?.execute(params![ns, key])? > 0)
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct V1 {
        a: u32,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct V2 {
        a: u32,
        #[serde(default)]
        b: String,
    }

    #[test]
    fn round_trip_keys_and_remove() {
        let store = Store::memory().unwrap();
        store.put("n", "y", &V1 { a: 2 }).unwrap();
        store.put("n", "x", &V1 { a: 1 }).unwrap();
        store.put("other", "z", &V1 { a: 3 }).unwrap();
        assert_eq!(store.get::<V1>("n", "x").unwrap(), Some(V1 { a: 1 }));
        assert_eq!(store.keys("n").unwrap(), ["x", "y"]);
        assert!(store.remove("n", "x").unwrap());
        assert_eq!(store.get::<V1>("n", "x").unwrap(), None);
    }

    #[test]
    fn values_survive_an_added_field() {
        let store = Store::memory().unwrap();
        store.put("n", "k", &V1 { a: 7 }).unwrap();
        assert_eq!(store.get::<V2>("n", "k").unwrap(), Some(V2 { a: 7, b: String::new() }));
    }

    #[test]
    fn failed_batch_rolls_back_and_file_persists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/state.db");
        let store = Store::open(&path).unwrap();
        let failed: Result<()> = store.batch(|b| {
            b.put("n", "k", &V1 { a: 1 })?;
            Err(Error::Io(std::io::Error::other("stop")))
        });
        assert!(failed.is_err());
        assert!(!store.contains("n", "k").unwrap());

        store.put("n", "k", &V1 { a: 9 }).unwrap();
        drop(store);
        assert_eq!(Store::open(&path).unwrap().get::<V1>("n", "k").unwrap(), Some(V1 { a: 9 }));
    }
}
