//! SQLite connection, configuration and versioned migrations.
//!
//! The database is the only place knowledge lives: nothing in Rust or in the
//! webview keeps a copy between requests. Every read runs a query; every
//! write runs in one immediate transaction through [`Db::write`].

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, Params, Row, Transaction, TransactionBehavior};

use crate::error::{AppError, AppResult};
use crate::util::now_utc;

/// Ordered migrations. Never edit one that has shipped; add a new one.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_contract_v2.sql")),
    (3, include_str!("../migrations/0003_run_usage.sql")),
    (4, include_str!("../migrations/0004_run_steps.sql")),
];

/// SQLite page cache ceiling, in KiB (negative value in the pragma). Small on
/// purpose: queries are indexed and the OS file cache does the rest.
const PAGE_CACHE_KIB: i64 = 2048;

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Opens (or creates) the database file and applies pending migrations.
    pub fn open(path: &Path) -> AppResult<Db> {
        let conn = Connection::open(path)?;
        Self::init(conn, true)
    }

    /// Private in-memory database, for tests.
    pub fn in_memory() -> AppResult<Db> {
        Self::init(Connection::open_in_memory()?, false)
    }

    fn init(mut conn: Connection, on_disk: bool) -> AppResult<Db> {
        configure(&conn, on_disk)?;
        migrate(&mut conn)?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    fn lock(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| AppError::Internal("Database lock poisoned".into()))
    }

    /// Runs read-only work on the connection.
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.lock()?;
        f(&conn)
    }

    /// Runs `f` in one immediate transaction: committed when `f` succeeds,
    /// rolled back (nothing written) when it fails.
    pub fn write<T>(&self, f: impl FnOnce(&Transaction<'_>) -> AppResult<T>) -> AppResult<T> {
        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = f(&tx)?;
        tx.commit()?;
        Ok(value)
    }

    /// Runs `f` in a transaction that is always rolled back: to see what a
    /// write would do (and read the state it would leave) without making it.
    pub fn rehearse<T>(&self, f: impl FnOnce(&Transaction<'_>) -> AppResult<T>) -> AppResult<T> {
        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = f(&tx);
        tx.rollback()?;
        value
    }
}

/// Runs `f` inside a savepoint of the open transaction. When `f` fails, what
/// it wrote is rolled back and the transaction goes on; its error is
/// returned in the inner result.
pub fn attempt<T>(conn: &Connection, f: impl FnOnce() -> AppResult<T>) -> AppResult<AppResult<T>> {
    conn.execute_batch("SAVEPOINT attempt")?;
    let value = f();
    if value.is_err() {
        conn.execute_batch("ROLLBACK TO attempt")?;
    }
    conn.execute_batch("RELEASE attempt")?;
    Ok(value)
}

/// Runs a query and maps every row. Statements are cached by SQL text, so
/// repeated screen reads do not re-parse their SQL.
pub fn all<T>(
    conn: &Connection,
    sql: &str,
    params: impl Params,
    map: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> AppResult<Vec<T>> {
    let mut statement = conn.prepare_cached(sql)?;
    let rows = statement.query_map(params, map)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn configure(conn: &Connection, on_disk: bool) -> AppResult<()> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "cache_size", -PAGE_CACHE_KIB)?;
    if on_disk {
        // WAL keeps readers and the writer apart and makes commits cheap.
        // synchronous=FULL: a reported commit survives a power loss.
        let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(AppError::Internal(format!("Could not enable WAL journal mode (got '{mode}')")));
        }
        conn.pragma_update(None, "synchronous", "FULL")?;
    }
    let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
    if fk != 1 {
        return Err(AppError::Internal("Foreign keys could not be enabled".into()));
    }
    Ok(())
}

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0)
}

fn migrate(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;
    let current: i64 =
        conn.query_row("SELECT COALESCE(MAX(version), 0) FROM schema_migrations", [], |row| row.get(0))?;
    if current > latest_version() {
        return Err(AppError::Internal(format!(
            "This database was created by a newer version of Vestige (schema {current}, this build knows {}). \
             Refusing to open it to avoid data loss.",
            latest_version()
        )));
    }
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute("INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)", params![version, now_utc()])?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_once() {
        let db = Db::in_memory().unwrap();
        let count: i64 =
            db.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))?)).unwrap();
        assert_eq!(count, MIGRATIONS.len() as i64);
    }

    #[test]
    fn failed_write_rolls_back() {
        let db = Db::in_memory().unwrap();
        let result: AppResult<()> = db.write(|tx| {
            tx.execute("INSERT INTO app_state (key, value) VALUES ('k', 'v')", [])?;
            Err(AppError::Validation("stop".into()))
        });
        assert!(result.is_err());
        let count: i64 = db.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM app_state", [], |r| r.get(0))?)).unwrap();
        assert_eq!(count, 0);
    }

    fn app_state_rows(db: &Db) -> i64 {
        db.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM app_state", [], |r| r.get(0))?)).unwrap()
    }

    #[test]
    fn a_rehearsal_writes_nothing() {
        let db = Db::in_memory().unwrap();
        let seen = db
            .rehearse(|tx| {
                tx.execute("INSERT INTO app_state (key, value) VALUES ('k', 'v')", [])?;
                Ok(tx.query_row("SELECT COUNT(*) FROM app_state", [], |r| r.get::<_, i64>(0))?)
            })
            .unwrap();
        assert_eq!(seen, 1, "the rehearsal sees its own writes");
        assert_eq!(app_state_rows(&db), 0);
    }

    #[test]
    fn a_failed_attempt_keeps_the_rest_of_the_transaction() {
        let db = Db::in_memory().unwrap();
        db.write(|tx| {
            tx.execute("INSERT INTO app_state (key, value) VALUES ('kept', 'v')", [])?;
            let failed: AppResult<()> = attempt(tx, || {
                tx.execute("INSERT INTO app_state (key, value) VALUES ('dropped', 'v')", [])?;
                Err(AppError::Validation("stop".into()))
            })?;
            assert!(failed.is_err());
            attempt(tx, || Ok(tx.execute("INSERT INTO app_state (key, value) VALUES ('also', 'v')", [])?))??;
            Ok(())
        })
        .unwrap();
        assert_eq!(app_state_rows(&db), 2);
    }

    #[test]
    fn on_disk_database_uses_wal_and_foreign_keys() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("vestige.db")).unwrap();
        let (mode, fk): (String, i64) = db
            .read(|c| {
                let mode = c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
                let fk = c.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
                Ok((mode, fk))
            })
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        assert_eq!(fk, 1);
    }
}
