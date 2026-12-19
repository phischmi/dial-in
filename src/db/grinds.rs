//! Grind settings of a roast (bag) on a setup, with the day they were set.
//! The newest one per bag and setup is the current one.

use anyhow::Result;
use chrono::NaiveDate;
use serde::Deserialize;

use super::{Db, now};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Grind {
    pub id: i64,
    pub bag_id: i64,
    pub setup_id: i64,
    pub grind: f64,
    /// YYYY-MM-DD
    pub day: String,
    pub notes: String,
    pub created_at: i64,
}

impl Grind {
    pub fn date(&self) -> Option<NaiveDate> {
        super::bags::parse_date(Some(&self.day))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GrindInput {
    #[serde(deserialize_with = "crate::util::de_i64")]
    pub setup_id: i64,
    #[serde(deserialize_with = "crate::util::de_f64")]
    pub grind: f64,
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub notes: String,
}

const COLS: &str = "id, bag_id, setup_id, grind, day, notes, created_at";

/// Newest first: by day, then by when it was entered.
const ORDER: &str = "day DESC, created_at DESC, id DESC";

pub async fn create(db: &Db, bag_id: i64, g: &GrindInput, day: NaiveDate) -> Result<i64> {
    let r = sqlx::query(
        "INSERT INTO grinds (bag_id, setup_id, grind, day, notes, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(bag_id)
    .bind(g.setup_id)
    .bind(g.grind)
    .bind(day.format("%Y-%m-%d").to_string())
    .bind(g.notes.trim())
    .bind(now())
    .execute(db)
    .await?;
    Ok(r.last_insert_rowid())
}

pub async fn get(db: &Db, id: i64) -> Result<Option<Grind>> {
    Ok(
        sqlx::query_as(sql!("SELECT {COLS} FROM grinds WHERE id = ?"))
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}

/// Grind settings of a bag, newest first.
pub async fn for_bag(db: &Db, bag_id: i64) -> Result<Vec<Grind>> {
    Ok(sqlx::query_as(sql!(
        "SELECT {COLS} FROM grinds WHERE bag_id = ? ORDER BY {ORDER}"
    ))
    .bind(bag_id)
    .fetch_all(db)
    .await?)
}

/// The current grind of every bag on a setup (input for the recommendation).
pub async fn current_on_setup(db: &Db, setup_id: i64) -> Result<Vec<Grind>> {
    Ok(sqlx::query_as(sql!(
        "SELECT {COLS} FROM (\
           SELECT *, row_number() OVER (PARTITION BY bag_id ORDER BY {ORDER}) AS rn \
           FROM grinds WHERE setup_id = ?) \
         WHERE rn = 1 ORDER BY bag_id"
    ))
    .bind(setup_id)
    .fetch_all(db)
    .await?)
}

/// The setup of the newest grind overall: the one most likely on the counter.
pub async fn last_setup(db: &Db) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT g.setup_id FROM grinds g JOIN setups u ON u.id = g.setup_id \
         WHERE u.archived = 0 ORDER BY g.created_at DESC, g.id DESC LIMIT 1",
    )
    .fetch_optional(db)
    .await?)
}

pub async fn delete(db: &Db, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM grinds WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use sqlx::sqlite::SqlitePoolOptions;

    type Recipe = (Option<i64>, Option<f64>, Option<f64>, Option<f64>);

    /// Shots logged before 0.3.0 become one grind per roast and setup, and the
    /// best shot gives the roast its rating and recipe.
    #[tokio::test]
    async fn migration_keeps_the_best_shot() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        for step in [
            include_str!("../../migrations/0001_init.sql"),
            include_str!("../../migrations/0002_coffee_photo.sql"),
            "INSERT INTO setups (id, name, created_at) VALUES (1, 'Niche', 0), (2, 'EK', 0);
             INSERT INTO coffees (id, name, recipe_dose_g, recipe_yield_g, created_at, updated_at)
             VALUES (1, 'Kiamabara', 18, 36, 0, 0);
             INSERT INTO bags (id, coffee_id, created_at) VALUES (1, 1, 0), (2, 1, 0);
             INSERT INTO shots (bag_id, setup_id, grind, dose_g, yield_g, time_s, rating, created_at)
             VALUES (1, 1, 10, 18, 36, 22, 3, 86400),
                    (1, 1, 11, 18, 40, 28, 5, 172800),
                    (1, 1, 12, 18, 40, 33, 5, 100000),
                    (1, 2, 7, 18, 40, 30, NULL, 200000),
                    (2, 1, 9, NULL, NULL, NULL, NULL, 300000);",
            include_str!("../../migrations/0003_roast_grinds.sql"),
        ] {
            sqlx::raw_sql(step).execute(&db).await.unwrap();
        }

        let grinds: Vec<(i64, i64, f64, String)> = sqlx::query_as(
            "SELECT bag_id, setup_id, grind, day FROM grinds ORDER BY bag_id, setup_id",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            grinds,
            [
                (1, 1, 11.0, "1970-01-03".to_string()),
                (1, 2, 7.0, "1970-01-03".to_string()),
                (2, 1, 9.0, "1970-01-04".to_string()),
            ]
        );
        let bags: Vec<Recipe> =
            sqlx::query_as("SELECT rating, dose_g, yield_g, time_s FROM bags ORDER BY id")
                .fetch_all(&db)
                .await
                .unwrap();
        assert_eq!(
            bags,
            [
                (Some(5), Some(18.0), Some(40.0), Some(28.0)),
                (None, Some(18.0), Some(36.0), None)
            ]
        );
        let shots: i64 =
            sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name = 'shots'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(shots, 0);
    }
}
