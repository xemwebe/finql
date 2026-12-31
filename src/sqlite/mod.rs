//! Implementation of SQLite data handler
use sqlx::sqlite::{Sqlite, SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use std::str::FromStr;
use time::macros::format_description;
use time::{Date, OffsetDateTime, PrimitiveDateTime};

pub mod asset_handler;
pub mod object_handler;
pub mod quote_handler;
pub mod transaction_handler;

/// Struct to handle connections to sqlite databases
#[derive(Clone)]
pub struct SqliteDB {
    /// pool is made public to allow extending this struct outside of the library
    pub pool: sqlx::Pool<Sqlite>,
}

impl SqliteDB {
    pub async fn new(connection_string: &str) -> Result<Self, sqlx::Error> {
        let is_memory = connection_string.contains(":memory:");
        let mut options =
            if connection_string.starts_with("sqlite:") || connection_string.starts_with("file:") {
                SqliteConnectOptions::from_str(connection_string)?
            } else {
                // plain file path
                SqliteConnectOptions::new().filename(connection_string)
            }
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(std::time::Duration::from_secs(5));
        if !is_memory {
            options = options.journal_mode(SqliteJournalMode::Wal);
        }
        // An in-memory database exists only per connection, hence a single
        // connection must be used, otherwise each pooled connection gets its
        // own empty database.
        let pool = if is_memory {
            SqlitePoolOptions::new()
                .max_connections(1)
                .connect_with(options)
                .await?
        } else {
            SqlitePoolOptions::new()
                .max_connections(5)
                .connect_with(options)
                .await?
        };
        Ok(Self { pool })
    }

    /// Clean database by dropping all tables and than run init
    pub async fn clean(&self) -> Result<(), sqlx::Error> {
        sqlx::query("DROP TABLE IF EXISTS objects")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS quotes")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS ticker")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS transactions")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS currencies")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS stocks")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS assets")
            .execute(&self.pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS asset_classes")
            .execute(&self.pool)
            .await?;
        self.init().await
    }

    /// Initialize new database by creating table
    pub async fn init(&self) -> Result<(), sqlx::Error> {
        // Every asset class has exactly one table holding its class specific data.
        // The composite foreign keys (id, asset_class) of these tables, together with
        // the constant asset_class column, guarantee that a subtype row belongs to an
        // asset of exactly that class and that an asset has at most one subtype row.
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS asset_classes (
                asset_class TEXT PRIMARY KEY
            )",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "INSERT INTO asset_classes (asset_class)
                VALUES ('currency'), ('stock')
                ON CONFLICT DO NOTHING",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS assets (
                id INTEGER PRIMARY KEY,
                asset_class TEXT NOT NULL REFERENCES asset_classes(asset_class),
                UNIQUE (id, asset_class)
            )",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS currencies (
                    id INTEGER PRIMARY KEY,
                    asset_class TEXT NOT NULL DEFAULT 'currency' CHECK (asset_class = 'currency'),
                    iso_code TEXT NOT NULL UNIQUE,
                    rounding_digits INTEGER NOT NULL,
                    CONSTRAINT currencies_asset_fkey FOREIGN KEY(id, asset_class)
                        REFERENCES assets(id, asset_class)
                )",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS stocks (
                  id INTEGER PRIMARY KEY,
                  asset_class TEXT NOT NULL DEFAULT 'stock' CHECK (asset_class = 'stock'),
                  name TEXT NOT NULL UNIQUE,
                  wkn TEXT UNIQUE,
                  isin TEXT UNIQUE,
                  note TEXT,
                  CONSTRAINT stocks_asset_fkey FOREIGN KEY(id, asset_class)
                      REFERENCES assets(id, asset_class)
                )",
        )
        .execute(&self.pool)
        .await?;
        // Triggers maintaining the referential integrity between assets and
        // their asset class specific data
        sqlx::raw_sql(include_str!("../../database/asset_integrity_sqlite.sql"))
            .execute(&self.pool)
            .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS transactions (
                id INTEGER PRIMARY KEY,
                trans_type TEXT NOT NULL,
                asset_id INTEGER,
                cash_amount REAL NOT NULL,
                cash_currency_id INTEGER NOT NULL,
                cash_date TEXT NOT NULL,
                related_trans INTEGER,
                position REAL,
                note TEXT,
                FOREIGN KEY(asset_id) REFERENCES assets(id),
                FOREIGN KEY(cash_currency_id) REFERENCES currencies(id),
                FOREIGN KEY(related_trans) REFERENCES transactions(id)
            )",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS ticker (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                asset_id INTEGER NOT NULL,
                source TEXT NOT NULL,
                priority INTEGER NOT NULL,
                currency_id INTEGER NOT NULL,
                factor REAL NOT NULL DEFAULT 1.0,
                tz TEXT,
                cal TEXT,
                FOREIGN KEY(asset_id) REFERENCES assets(id),
                FOREIGN KEY(currency_id) REFERENCES currencies(id)
            )",
        )
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS quotes (
                id INTEGER PRIMARY KEY,
                ticker_id INTEGER NOT NULL,
                price REAL NOT NULL,
                time TEXT NOT NULL,
                volume REAL,
                FOREIGN KEY(ticker_id) REFERENCES ticker(id)
            )",
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS objects (
            id TEXT PRIMARY KEY,
            object TEXT NOT NULL)",
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

/// Fixed-width ISO format for dates, e.g. `2026-03-01`. Fixed-width text keeps
/// lexicographic ordering (as used in SQL comparisons and `ORDER BY`) correct.
const DATE_FORMAT: &[time::format_description::FormatItem<'static>] =
    format_description!("[year]-[month]-[day]");

/// Fixed-width UTC format for date-times, e.g. `2026-03-01 12:00:00.000000000`.
/// The sub-second part is always printed with 9 digits, such that text
/// comparison in SQL yields chronological ordering.
const DATETIME_FORMAT: &[time::format_description::FormatItem<'static>] =
    format_description!("[year]-[month]-[day] [hour]:[minute]:[second].[subsecond digits:9]");

/// Encode a date for storage in a SQLite text column
pub fn date_to_sql(date: Date) -> String {
    date.format(&DATE_FORMAT)
        .expect("date formatting must not fail")
}

/// Decode a date stored in a SQLite text column
pub fn date_from_sql(s: &str) -> Result<Date, sqlx::Error> {
    Date::parse(s, &DATE_FORMAT).map_err(|e| sqlx::Error::ColumnDecode {
        index: String::new(),
        source: Box::new(e),
    })
}

/// Encode a date-time for storage in a SQLite text column.
/// The value is normalized to UTC.
pub fn datetime_to_sql(datetime: OffsetDateTime) -> String {
    datetime
        .to_utc()
        .format(&DATETIME_FORMAT)
        .expect("date-time formatting must not fail")
}

/// Decode a date-time stored in a SQLite text column (UTC).
pub fn datetime_from_sql(s: &str) -> Result<OffsetDateTime, sqlx::Error> {
    PrimitiveDateTime::parse(s, &DATETIME_FORMAT)
        .map(|dt| dt.assume_utc())
        .map_err(|e| sqlx::Error::ColumnDecode {
            index: String::new(),
            source: Box::new(e),
        })
}
