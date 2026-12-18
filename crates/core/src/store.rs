use std::path::Path;

use chrono::{Local, NaiveDate};
use rusqlite::Connection;

use crate::{migrations, seed};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    /// The request breaks a domain rule. The message is shown to the user as is.
    #[error("{0}")]
    Invalid(String),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Excel error: {0}")]
    Excel(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}

/// The single entry point to a ProjectDesk database file.
pub struct Store {
    pub(crate) conn: Connection,
    today: Option<NaiveDate>,
}

impl Store {
    /// Opens (creating if needed) the database at `path` and brings its schema up to date.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        migrations::run(&mut conn)?;
        Ok(Self { conn, today: None })
    }

    /// Fixes "today" for Health, actual dates and snapshots. Without it the machine's local date is used.
    pub fn set_today(&mut self, today: &str) -> Result<()> {
        self.today = Some(parse_date(today)?);
        Ok(())
    }

    pub fn today(&self) -> NaiveDate {
        self.today.unwrap_or_else(|| Local::now().date_naive())
    }

    /// Today as `yyyy-mm-dd`, as the store sees it.
    pub fn today_string(&self) -> Result<String> {
        Ok(self.today_iso())
    }

    pub(crate) fn today_iso(&self) -> String {
        self.today().format("%Y-%m-%d").to_string()
    }

    /// Adds the sample project when the store has no projects yet. Returns whether it seeded.
    pub fn seed_sample_if_empty(&mut self) -> Result<bool> {
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(false);
        }
        let tx = self.conn.transaction()?;
        seed::insert_sample(&tx)?;
        tx.commit()?;
        Ok(true)
    }

    /// Copies the database to `dir/projectdesk-<today>.db` once a day, keeping the newest `keep` copies.
    /// Returns whether a backup was written today.
    pub fn backup_daily(&self, dir: impl AsRef<Path>, keep: usize) -> Result<bool> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir)?;
        let target = dir.join(format!("projectdesk-{}.db", self.today_iso()));
        if target.exists() {
            return Ok(false);
        }
        self.conn.execute("VACUUM INTO ?1", [target.to_string_lossy()])?;
        let mut backups: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("projectdesk-") && n.ends_with(".db"))
            })
            .collect();
        backups.sort();
        while backups.len() > keep {
            std::fs::remove_file(backups.remove(0))?;
        }
        Ok(true)
    }
}

pub(crate) fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

pub(crate) fn now() -> String {
    Local::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, false)
}

pub(crate) fn parse_date(text: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").or_else(|_| invalid(format!("\"{text}\" is not a date (yyyy-mm-dd)")))
}

/// Checks an optional ISO date and returns it trimmed, with "" meaning none.
pub(crate) fn clean_date(value: Option<String>) -> Result<Option<String>> {
    match value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
        Some(v) => parse_date(&v).map(|_| Some(v)),
        None => Ok(None),
    }
}

/// Trims optional text, with "" meaning none.
pub(crate) fn clean_text(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub(crate) fn days_between(from: &str, to: &str) -> Result<i64> {
    Ok((parse_date(to)? - parse_date(from)?).num_days())
}

pub(crate) fn add_days(date: &str, days: i64) -> Result<String> {
    Ok((parse_date(date)? + chrono::Duration::days(days)).format("%Y-%m-%d").to_string())
}

/// A text column held an unexpected value.
pub(crate) fn bad_column(column: &str, value: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        format!("unexpected {column} {value:?}").into(),
    )
}

/// Reads a text column into one of the `str_enum!` types.
macro_rules! enum_column {
    ($row:expr, $index:expr, $ty:ty, $name:literal) => {{
        let text: String = $row.get($index)?;
        <$ty>::parse(&text).ok_or_else(|| crate::store::bad_column($name, &text))?
    }};
}
pub(crate) use enum_column;
