//! Coffees as the roaster sells them: origin, variety, process and the recipe
//! from the card. Each purchase of a coffee is a bag (see [`super::bags`]).

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::{Db, now};

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Coffee {
    pub id: i64,
    pub roaster: String,
    pub name: String,
    pub country: String,
    pub region: String,
    pub producer: String,
    pub variety: String,
    pub process: String,
    pub altitude_m: Option<i64>,
    pub roast_level: Option<i64>,
    pub tasting_notes: String,
    pub recipe_dose_g: Option<f64>,
    pub recipe_yield_g: Option<f64>,
    pub recipe_time_s: Option<f64>,
    pub recipe_temp_c: Option<f64>,
    pub card_text: String,
    pub notes: String,
    /// Cover photo (file name in `<data>/photos`).
    pub photo: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Coffee {
    /// "Kenya · Nyeri" – country and region.
    pub fn origin(&self) -> String {
        [self.country.as_str(), self.region.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Whether the card printed any part of a recipe.
    pub fn has_recipe(&self) -> bool {
        self.recipe_dose_g.is_some()
            || self.recipe_yield_g.is_some()
            || self.recipe_time_s.is_some()
            || self.recipe_temp_c.is_some()
    }
}

/// The editable fields of a coffee: the form, and what OCR fills in.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CoffeeInput {
    pub roaster: String,
    pub name: String,
    pub country: String,
    pub region: String,
    pub producer: String,
    pub variety: String,
    pub process: String,
    #[serde(deserialize_with = "crate::util::de_opt_i64")]
    pub altitude_m: Option<i64>,
    #[serde(deserialize_with = "crate::util::de_opt_i64")]
    pub roast_level: Option<i64>,
    pub tasting_notes: String,
    #[serde(deserialize_with = "crate::util::de_opt_f64")]
    pub recipe_dose_g: Option<f64>,
    #[serde(deserialize_with = "crate::util::de_opt_f64")]
    pub recipe_yield_g: Option<f64>,
    #[serde(deserialize_with = "crate::util::de_opt_f64")]
    pub recipe_time_s: Option<f64>,
    #[serde(deserialize_with = "crate::util::de_opt_f64")]
    pub recipe_temp_c: Option<f64>,
    pub card_text: String,
    pub notes: String,
}

impl CoffeeInput {
    pub fn from_coffee(c: &Coffee) -> Self {
        Self {
            roaster: c.roaster.clone(),
            name: c.name.clone(),
            country: c.country.clone(),
            region: c.region.clone(),
            producer: c.producer.clone(),
            variety: c.variety.clone(),
            process: c.process.clone(),
            altitude_m: c.altitude_m,
            roast_level: c.roast_level,
            tasting_notes: c.tasting_notes.clone(),
            recipe_dose_g: c.recipe_dose_g,
            recipe_yield_g: c.recipe_yield_g,
            recipe_time_s: c.recipe_time_s,
            recipe_temp_c: c.recipe_temp_c,
            card_text: c.card_text.clone(),
            notes: c.notes.clone(),
        }
    }

    /// Trim texts and drop values outside sensible ranges.
    pub fn normalized(mut self) -> Self {
        for s in [
            &mut self.roaster,
            &mut self.name,
            &mut self.country,
            &mut self.region,
            &mut self.producer,
            &mut self.variety,
            &mut self.process,
            &mut self.tasting_notes,
            &mut self.card_text,
            &mut self.notes,
        ] {
            *s = s.trim().to_string();
        }
        self.altitude_m = self.altitude_m.filter(|a| (0..=6000).contains(a));
        self.roast_level = self.roast_level.filter(|r| (1..=5).contains(r));
        let in_range = |v: Option<f64>, lo: f64, hi: f64| v.filter(|x| *x >= lo && *x <= hi);
        self.recipe_dose_g = in_range(self.recipe_dose_g, 1.0, 40.0);
        self.recipe_yield_g = in_range(self.recipe_yield_g, 1.0, 150.0);
        self.recipe_time_s = in_range(self.recipe_time_s, 1.0, 180.0);
        self.recipe_temp_c = in_range(self.recipe_temp_c, 70.0, 100.0);
        self
    }
}

const COLS: &str = "id, roaster, name, country, region, producer, variety, process, altitude_m, \
                    roast_level, tasting_notes, recipe_dose_g, recipe_yield_g, recipe_time_s, \
                    recipe_temp_c, card_text, notes, photo, created_at, updated_at";

/// A coffee in the list, with its bag count and last activity.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CoffeeRow {
    #[sqlx(flatten)]
    pub coffee: Coffee,
    pub bags: i64,
    pub shots: i64,
    pub avg_rating: Option<f64>,
}

pub async fn list(db: &Db, q: &str) -> Result<Vec<CoffeeRow>> {
    let like = format!("%{}%", q.trim());
    Ok(sqlx::query_as(sql!(
        "SELECT {cols}, \
           (SELECT count(*) FROM bags b WHERE b.coffee_id = c.id) AS bags, \
           (SELECT count(*) FROM shots s JOIN bags b ON b.id = s.bag_id WHERE b.coffee_id = c.id) AS shots, \
           (SELECT avg(s.rating) FROM shots s JOIN bags b ON b.id = s.bag_id WHERE b.coffee_id = c.id) AS avg_rating \
         FROM coffees c \
         WHERE ?1 = '%%' OR c.name LIKE ?1 OR c.roaster LIKE ?1 OR c.country LIKE ?1 \
            OR c.region LIKE ?1 OR c.variety LIKE ?1 OR c.process LIKE ?1 OR c.producer LIKE ?1 \
         ORDER BY c.updated_at DESC",
        cols = COLS
            .split(", ")
            .map(|c| format!("c.{c}"))
            .collect::<Vec<_>>()
            .join(", ")
    ))
    .bind(like)
    .fetch_all(db)
    .await?)
}

pub async fn get(db: &Db, id: i64) -> Result<Option<Coffee>> {
    Ok(
        sqlx::query_as(sql!("SELECT {COLS} FROM coffees WHERE id = ?"))
            .bind(id)
            .fetch_optional(db)
            .await?,
    )
}

/// The coffee with the same roaster and name, if it was bought before.
pub async fn find_same(db: &Db, roaster: &str, name: &str) -> Result<Option<Coffee>> {
    Ok(sqlx::query_as(sql!(
        "SELECT {COLS} FROM coffees \
         WHERE lower(trim(roaster)) = lower(trim(?)) AND lower(trim(name)) = lower(trim(?)) \
         ORDER BY id DESC LIMIT 1"
    ))
    .bind(roaster)
    .bind(name)
    .fetch_optional(db)
    .await?)
}

pub async fn create(db: &Db, c: &CoffeeInput, photo: Option<&str>) -> Result<i64> {
    let t = now();
    let r = sqlx::query(
        "INSERT INTO coffees (roaster, name, country, region, producer, variety, process, \
         altitude_m, roast_level, tasting_notes, recipe_dose_g, recipe_yield_g, recipe_time_s, \
         recipe_temp_c, card_text, notes, photo, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&c.roaster)
    .bind(&c.name)
    .bind(&c.country)
    .bind(&c.region)
    .bind(&c.producer)
    .bind(&c.variety)
    .bind(&c.process)
    .bind(c.altitude_m)
    .bind(c.roast_level)
    .bind(&c.tasting_notes)
    .bind(c.recipe_dose_g)
    .bind(c.recipe_yield_g)
    .bind(c.recipe_time_s)
    .bind(c.recipe_temp_c)
    .bind(&c.card_text)
    .bind(&c.notes)
    .bind(photo)
    .bind(t)
    .bind(t)
    .execute(db)
    .await?;
    Ok(r.last_insert_rowid())
}

pub async fn update(db: &Db, id: i64, c: &CoffeeInput) -> Result<bool> {
    let r = sqlx::query(
        "UPDATE coffees SET roaster = ?, name = ?, country = ?, region = ?, producer = ?, \
         variety = ?, process = ?, altitude_m = ?, roast_level = ?, tasting_notes = ?, \
         recipe_dose_g = ?, recipe_yield_g = ?, recipe_time_s = ?, recipe_temp_c = ?, \
         card_text = ?, notes = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&c.roaster)
    .bind(&c.name)
    .bind(&c.country)
    .bind(&c.region)
    .bind(&c.producer)
    .bind(&c.variety)
    .bind(&c.process)
    .bind(c.altitude_m)
    .bind(c.roast_level)
    .bind(&c.tasting_notes)
    .bind(c.recipe_dose_g)
    .bind(c.recipe_yield_g)
    .bind(c.recipe_time_s)
    .bind(c.recipe_temp_c)
    .bind(&c.card_text)
    .bind(&c.notes)
    .bind(now())
    .bind(id)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

/// Mark a coffee as recently used, so it moves to the top of the list.
pub async fn touch(db: &Db, id: i64) -> Result<()> {
    sqlx::query("UPDATE coffees SET updated_at = ? WHERE id = ?")
        .bind(now())
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Set or clear the cover photo. Returns the previous file name, for the
/// caller to remove.
pub async fn set_photo(db: &Db, id: i64, file: Option<&str>) -> Result<Option<String>> {
    let old: Option<String> = sqlx::query_scalar("SELECT photo FROM coffees WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?
        .flatten();
    sqlx::query("UPDATE coffees SET photo = ?, updated_at = ? WHERE id = ?")
        .bind(file)
        .bind(now())
        .bind(id)
        .execute(db)
        .await?;
    Ok(old.filter(|o| Some(o.as_str()) != file))
}

/// Delete a coffee with its bags and shots. Returns the photo files that
/// belonged to it, for the caller to remove.
pub async fn delete(db: &Db, id: i64) -> Result<Vec<String>> {
    let mut photos: Vec<Option<String>> =
        sqlx::query_scalar("SELECT photo FROM coffees WHERE id = ?")
            .bind(id)
            .fetch_all(db)
            .await?;
    let bags: Vec<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT card_photo, bean_photo FROM bags WHERE coffee_id = ?")
            .bind(id)
            .fetch_all(db)
            .await?;
    photos.extend(bags.into_iter().flat_map(|(a, b)| [a, b]));
    sqlx::query("DELETE FROM coffees WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(photos.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_drops_nonsense() {
        let c = CoffeeInput {
            name: "  Gesha  ".into(),
            altitude_m: Some(19_000),
            roast_level: Some(7),
            recipe_dose_g: Some(18.0),
            recipe_temp_c: Some(20.0),
            ..Default::default()
        }
        .normalized();
        assert_eq!(c.name, "Gesha");
        assert_eq!(c.altitude_m, None);
        assert_eq!(c.roast_level, None);
        assert_eq!(c.recipe_dose_g, Some(18.0));
        assert_eq!(c.recipe_temp_c, None);
    }
}
