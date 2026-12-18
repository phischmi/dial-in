//! Key/value settings. Internal values (such as the password hash) live
//! under `meta:<key>`, settings chosen in the UI under `ui:<key>`.

use anyhow::Result;

use super::Db;

pub async fn get_meta(db: &Db, key: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
            .bind(format!("meta:{key}"))
            .fetch_optional(db)
            .await?,
    )
}

pub async fn set_meta(db: &Db, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(format!("meta:{key}"))
    .bind(value)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_meta(db: &Db, key: &str) -> Result<()> {
    sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(format!("meta:{key}"))
        .execute(db)
        .await?;
    Ok(())
}

/// A setting chosen on the settings page.
pub async fn get(db: &Db, key: &str) -> Result<Option<String>> {
    get_raw(db, &format!("ui:{key}")).await
}

pub async fn set(db: &Db, key: &str, value: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(format!("ui:{key}"))
    .bind(value)
    .execute(db)
    .await?;
    Ok(())
}

async fn get_raw(db: &Db, full_key: &str) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
            .bind(full_key)
            .fetch_optional(db)
            .await?,
    )
}
