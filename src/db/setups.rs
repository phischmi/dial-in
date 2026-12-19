//! Setups: a grinder with its burrs. Grind settings are only comparable
//! within one setup.

use anyhow::Result;
use serde::Deserialize;

use super::{Db, now};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Setup {
    pub id: i64,
    pub name: String,
    pub grinder: String,
    pub burrs: String,
    pub scale_min: f64,
    pub scale_max: f64,
    pub scale_step: f64,
    pub notes: String,
    pub archived: bool,
    pub created_at: i64,
}

impl Setup {
    /// "Niche Zero · Mazzer Kony" – grinder and burrs, or the name alone.
    pub fn detail(&self) -> String {
        [self.grinder.as_str(), self.burrs.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Round a grind value to the dial's step, inside its range.
    pub fn snap(&self, v: f64) -> f64 {
        let step = if self.scale_step > 0.0 {
            self.scale_step
        } else {
            0.01
        };
        let snapped = self.scale_min + ((v - self.scale_min) / step).round() * step;
        // Avoid 2.4000000000000004 from the float steps.
        (snapped.clamp(self.scale_min, self.scale_max) * 1000.0).round() / 1000.0
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SetupInput {
    pub name: String,
    #[serde(default)]
    pub grinder: String,
    #[serde(default)]
    pub burrs: String,
    #[serde(deserialize_with = "crate::util::de_f64")]
    pub scale_min: f64,
    #[serde(deserialize_with = "crate::util::de_f64")]
    pub scale_max: f64,
    #[serde(deserialize_with = "crate::util::de_f64")]
    pub scale_step: f64,
    #[serde(default)]
    pub notes: String,
}

impl SetupInput {
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.scale_min.is_finite()
            && self.scale_max.is_finite()
            && self.scale_step.is_finite()
            && self.scale_max > self.scale_min
            && self.scale_step > 0.0
    }
}

const COLS: &str = "id, name, grinder, burrs, scale_min, scale_max, scale_step, notes, \
                    archived, created_at";

pub async fn list(db: &Db, include_archived: bool) -> Result<Vec<Setup>> {
    let sql = format!(
        "SELECT {COLS} FROM setups {} ORDER BY archived, name COLLATE NOCASE",
        if include_archived {
            ""
        } else {
            "WHERE archived = 0"
        }
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .fetch_all(db)
        .await?)
}

pub async fn get(db: &Db, id: i64) -> Result<Option<Setup>> {
    Ok(
        sqlx::query_as(sql!("SELECT {COLS} FROM setups WHERE id = ?"))
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}

pub async fn create(db: &Db, s: &SetupInput) -> Result<i64> {
    let r = sqlx::query(
        "INSERT INTO setups (name, grinder, burrs, scale_min, scale_max, scale_step, notes, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(s.name.trim())
    .bind(s.grinder.trim())
    .bind(s.burrs.trim())
    .bind(s.scale_min)
    .bind(s.scale_max)
    .bind(s.scale_step)
    .bind(s.notes.trim())
    .bind(now())
    .execute(db)
    .await?;
    Ok(r.last_insert_rowid())
}

pub async fn update(db: &Db, id: i64, s: &SetupInput) -> Result<bool> {
    let r = sqlx::query(
        "UPDATE setups SET name = ?, grinder = ?, burrs = ?, scale_min = ?, scale_max = ?, \
         scale_step = ?, notes = ? WHERE id = ?",
    )
    .bind(s.name.trim())
    .bind(s.grinder.trim())
    .bind(s.burrs.trim())
    .bind(s.scale_min)
    .bind(s.scale_max)
    .bind(s.scale_step)
    .bind(s.notes.trim())
    .bind(id)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn set_archived(db: &Db, id: i64, archived: bool) -> Result<()> {
    sqlx::query("UPDATE setups SET archived = ? WHERE id = ?")
        .bind(archived)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Delete a setup without grind settings. Returns false if some still use it
/// (archive it instead).
pub async fn delete(db: &Db, id: i64) -> Result<bool> {
    let used: i64 = sqlx::query_scalar("SELECT count(*) FROM grinds WHERE setup_id = ?")
        .bind(id)
        .fetch_one(db)
        .await?;
    if used > 0 {
        return Ok(false);
    }
    sqlx::query("DELETE FROM setups WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(min: f64, max: f64, step: f64) -> Setup {
        Setup {
            id: 1,
            name: "x".into(),
            grinder: String::new(),
            burrs: String::new(),
            scale_min: min,
            scale_max: max,
            scale_step: step,
            notes: String::new(),
            archived: false,
            created_at: 0,
        }
    }

    #[test]
    fn snap_to_dial() {
        let s = setup(0.0, 50.0, 0.5);
        assert_eq!(s.snap(12.3), 12.5);
        assert_eq!(s.snap(12.2), 12.0);
        assert_eq!(s.snap(-3.0), 0.0);
        assert_eq!(s.snap(80.0), 50.0);
        let fine = setup(1.0, 9.0, 0.1);
        assert_eq!(fine.snap(2.44), 2.4);
    }
}
