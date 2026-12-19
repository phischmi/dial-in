//! SQLite access layer. Plain SQL with runtime-checked queries.

#[macro_use]
mod macros {
    /// SQL composed with `format!` from constants (column lists, fixed
    /// clauses) – never from user input, which always goes through `bind`.
    macro_rules! sql {
        ($($arg:tt)*) => {
            sqlx::AssertSqlSafe(format!($($arg)*))
        };
    }
}

pub mod bags;
pub mod coffees;
pub mod grinds;
pub mod settings;
pub mod setups;
pub mod ui_sessions;

use std::{str::FromStr, time::Duration};

use anyhow::{Context, Result};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub type Db = SqlitePool;

/// Current time as unix seconds.
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Every photo file the database refers to.
pub async fn photo_names(db: &Db) -> Result<std::collections::HashSet<String>> {
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT photo FROM coffees WHERE photo IS NOT NULL \
         UNION SELECT card_photo FROM bags WHERE card_photo IS NOT NULL \
         UNION SELECT bean_photo FROM bags WHERE bean_photo IS NOT NULL",
    )
    .fetch_all(db)
    .await?;
    Ok(names.into_iter().collect())
}

/// Open (and create) the database and run migrations.
pub async fn connect(database_url: &str) -> Result<Db> {
    let opts = SqliteConnectOptions::from_str(database_url)
        .with_context(|| format!("invalid database url {database_url}"))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(10))
        // Temp tables/sorts in memory: the DB is small and the runtime image
        // has no general-purpose temp directory.
        .pragma("temp_store", "memory");
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .context("opening SQLite database")?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("running migrations")?;
    Ok(pool)
}
