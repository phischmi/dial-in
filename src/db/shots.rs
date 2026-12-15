//! Shots: one extraction from a bag on a setup, with grind and rating.

use anyhow::Result;
use serde::Deserialize;

use super::{Db, now};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Shot {
    pub id: i64,
    pub bag_id: i64,
    pub setup_id: i64,
    pub grind: f64,
    pub dose_g: Option<f64>,
    pub yield_g: Option<f64>,
    pub time_s: Option<f64>,
    pub rating: Option<i64>,
    pub notes: String,
    pub created_at: i64,
}

impl Shot {
    /// Brew ratio yield/dose, e.g. 2.0 for 18 g → 36 g.
    pub fn ratio(&self) -> Option<f64> {
        match (self.dose_g, self.yield_g) {
            (Some(d), Some(y)) if d > 0.0 => Some(y / d),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ShotInput {
    #[serde(deserialize_with = "crate::util::de_i64")]
    pub setup_id: i64,
    #[serde(deserialize_with = "crate::util::de_f64")]
    pub grind: f64,
    #[serde(default, deserialize_with = "crate::util::de_opt_f64")]
    pub dose_g: Option<f64>,
    #[serde(default, deserialize_with = "crate::util::de_opt_f64")]
    pub yield_g: Option<f64>,
    #[serde(default, deserialize_with = "crate::util::de_opt_f64")]
    pub time_s: Option<f64>,
    #[serde(default, deserialize_with = "crate::util::de_opt_i64")]
    pub rating: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

impl ShotInput {
    pub fn normalized(mut self) -> Self {
        let pos = |v: Option<f64>, hi: f64| v.filter(|x| x.is_finite() && *x > 0.0 && *x <= hi);
        self.dose_g = pos(self.dose_g, 40.0);
        self.yield_g = pos(self.yield_g, 200.0);
        self.time_s = pos(self.time_s, 300.0);
        self.rating = self.rating.filter(|r| (1..=5).contains(r));
        self.notes = self.notes.trim().to_string();
        self
    }
}

const COLS: &str =
    "id, bag_id, setup_id, grind, dose_g, yield_g, time_s, rating, notes, created_at";

pub async fn create(db: &Db, bag_id: i64, s: &ShotInput) -> Result<i64> {
    let r = sqlx::query(
        "INSERT INTO shots (bag_id, setup_id, grind, dose_g, yield_g, time_s, rating, notes, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(bag_id)
    .bind(s.setup_id)
    .bind(s.grind)
    .bind(s.dose_g)
    .bind(s.yield_g)
    .bind(s.time_s)
    .bind(s.rating)
    .bind(&s.notes)
    .bind(now())
    .execute(db)
    .await?;
    Ok(r.last_insert_rowid())
}

pub async fn get(db: &Db, id: i64) -> Result<Option<Shot>> {
    Ok(
        sqlx::query_as(sql!("SELECT {COLS} FROM shots WHERE id = ?"))
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}

/// Shots of a bag, newest first.
pub async fn for_bag(db: &Db, bag_id: i64) -> Result<Vec<Shot>> {
    Ok(sqlx::query_as(sql!(
        "SELECT {COLS} FROM shots WHERE bag_id = ? ORDER BY created_at DESC, id DESC"
    ))
    .bind(bag_id)
    .fetch_all(db)
    .await?)
}

/// All shots on a setup, oldest first (input for the recommendation).
pub async fn for_setup(db: &Db, setup_id: i64) -> Result<Vec<Shot>> {
    Ok(sqlx::query_as(sql!(
        "SELECT {COLS} FROM shots WHERE setup_id = ? ORDER BY created_at, id"
    ))
    .bind(setup_id)
    .fetch_all(db)
    .await?)
}

/// The setup of the newest shot overall: the one the user most likely has
/// on the counter.
pub async fn last_setup(db: &Db) -> Result<Option<i64>> {
    Ok(sqlx::query_scalar(
        "SELECT s.setup_id FROM shots s JOIN setups u ON u.id = s.setup_id \
         WHERE u.archived = 0 ORDER BY s.created_at DESC, s.id DESC LIMIT 1",
    )
    .fetch_optional(db)
    .await?)
}

pub async fn delete(db: &Db, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM shots WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
