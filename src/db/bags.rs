//! Roasts (bags): one purchase, one roast batch of a coffee, with its
//! rating, recipe and photos. Its grind settings live in [`super::grinds`].
//! The UI calls them roasts; the code keeps the name bag.

use anyhow::Result;
use chrono::NaiveDate;
use serde::Deserialize;

use super::{Db, coffees::Coffee, grinds::Grind, now};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Bag {
    pub id: i64,
    pub coffee_id: i64,
    pub roast_date: Option<String>,
    pub opened_date: Option<String>,
    pub finished: bool,
    pub card_photo: Option<String>,
    pub bean_photo: Option<String>,
    pub notes: String,
    pub created_at: i64,
    /// 1 … 5 stars for the whole roast.
    pub rating: Option<i64>,
    /// The recipe used with this roast.
    pub dose_g: Option<f64>,
    pub yield_g: Option<f64>,
    pub time_s: Option<f64>,
}

impl Bag {
    pub fn roast_day(&self) -> Option<NaiveDate> {
        parse_date(self.roast_date.as_deref())
    }

    /// Days since roasting on `day`, if the roast date is known.
    pub fn age_on(&self, day: NaiveDate) -> Option<i64> {
        self.roast_day().map(|r| (day - r).num_days())
    }
}

pub fn parse_date(s: Option<&str>) -> Option<NaiveDate> {
    s.and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
}

/// A bag together with its coffee and its newest grind, for lists.
#[derive(Debug, Clone)]
pub struct BagWithCoffee {
    pub bag: Bag,
    pub coffee: Coffee,
    pub grind: Option<Grind>,
}

impl BagWithCoffee {
    /// Picture for the bag card: the coffee's cover, else one of the bag's own.
    pub fn thumb(&self) -> Option<&str> {
        self.coffee
            .photo
            .as_deref()
            .or(self.bag.card_photo.as_deref())
            .or(self.bag.bean_photo.as_deref())
    }
}

#[derive(Debug, Clone, Default)]
pub struct NewBag {
    pub coffee_id: i64,
    pub roast_date: Option<NaiveDate>,
    pub opened_date: Option<NaiveDate>,
    pub card_photo: Option<String>,
    pub bean_photo: Option<String>,
    pub notes: String,
    pub dose_g: Option<f64>,
    pub yield_g: Option<f64>,
    pub time_s: Option<f64>,
}

impl NewBag {
    /// A new roast of `c`, its recipe taken from the card.
    pub fn with_recipe_of(c: &Coffee) -> Self {
        Self {
            coffee_id: c.id,
            dose_g: c.recipe_dose_g,
            yield_g: c.recipe_yield_g,
            time_s: c.recipe_time_s,
            ..Default::default()
        }
    }
}

const COLS: &str = "id, coffee_id, roast_date, opened_date, finished, card_photo, bean_photo, \
                    notes, created_at, rating, dose_g, yield_g, time_s";

/// The editable fields of a roast.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BagInput {
    #[serde(default)]
    pub roast_date: String,
    #[serde(default)]
    pub opened_date: String,
    #[serde(default, deserialize_with = "crate::util::de_opt_i64")]
    pub rating: Option<i64>,
    #[serde(default, deserialize_with = "crate::util::de_opt_f64")]
    pub dose_g: Option<f64>,
    #[serde(default, deserialize_with = "crate::util::de_opt_f64")]
    pub yield_g: Option<f64>,
    #[serde(default, deserialize_with = "crate::util::de_opt_f64")]
    pub time_s: Option<f64>,
    #[serde(default)]
    pub notes: String,
}

impl BagInput {
    /// Drop values outside sensible ranges.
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

fn fmt_date(d: Option<NaiveDate>) -> Option<String> {
    d.map(|d| d.format("%Y-%m-%d").to_string())
}

pub async fn create(db: &Db, b: &NewBag) -> Result<i64> {
    let r = sqlx::query(
        "INSERT INTO bags (coffee_id, roast_date, opened_date, card_photo, bean_photo, notes, \
         dose_g, yield_g, time_s, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(b.coffee_id)
    .bind(fmt_date(b.roast_date))
    .bind(fmt_date(b.opened_date))
    .bind(&b.card_photo)
    .bind(&b.bean_photo)
    .bind(b.notes.trim())
    .bind(b.dose_g)
    .bind(b.yield_g)
    .bind(b.time_s)
    .bind(now())
    .execute(db)
    .await?;
    super::coffees::touch(db, b.coffee_id).await?;
    Ok(r.last_insert_rowid())
}

pub async fn get(db: &Db, id: i64) -> Result<Option<Bag>> {
    Ok(sqlx::query_as(sql!("SELECT {COLS} FROM bags WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await?)
}

pub async fn for_coffee(db: &Db, coffee_id: i64) -> Result<Vec<Bag>> {
    Ok(sqlx::query_as(sql!(
        "SELECT {COLS} FROM bags WHERE coffee_id = ? ORDER BY coalesce(roast_date, '') DESC, id DESC"
    ))
    .bind(coffee_id)
    .fetch_all(db)
    .await?)
}

/// Bags, newest activity first. `open_only` leaves out finished bags.
pub async fn list(db: &Db, open_only: bool) -> Result<Vec<BagWithCoffee>> {
    let ids: Vec<i64> = sqlx::query_scalar(sql!(
        "SELECT b.id FROM bags b {} \
         ORDER BY coalesce((SELECT max(created_at) FROM grinds g WHERE g.bag_id = b.id), \
                           b.created_at) DESC, b.id DESC",
        if open_only {
            "WHERE b.finished = 0"
        } else {
            ""
        }
    ))
    .fetch_all(db)
    .await?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(bag) = get(db, id).await?
            && let Some(coffee) = super::coffees::get(db, bag.coffee_id).await?
        {
            let grind = super::grinds::for_bag(db, id).await?.into_iter().next();
            out.push(BagWithCoffee { bag, coffee, grind });
        }
    }
    Ok(out)
}

pub async fn update(db: &Db, id: i64, b: &BagInput) -> Result<()> {
    sqlx::query(
        "UPDATE bags SET roast_date = ?, opened_date = ?, rating = ?, dose_g = ?, yield_g = ?, \
         time_s = ?, notes = ? WHERE id = ?",
    )
    .bind(fmt_date(parse_date(Some(&b.roast_date))))
    .bind(fmt_date(parse_date(Some(&b.opened_date))))
    .bind(b.rating)
    .bind(b.dose_g)
    .bind(b.yield_g)
    .bind(b.time_s)
    .bind(&b.notes)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_finished(db: &Db, id: i64, finished: bool) -> Result<()> {
    sqlx::query("UPDATE bags SET finished = ? WHERE id = ?")
        .bind(finished)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// Replace a photo. Returns the previous file name, for the caller to remove.
pub async fn set_photo(db: &Db, id: i64, kind: PhotoKind, file: &str) -> Result<Option<String>> {
    let col = kind.column();
    let old: Option<String> = sqlx::query_scalar(sql!("SELECT {col} FROM bags WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .flatten();
    sqlx::query(sql!("UPDATE bags SET {col} = ? WHERE id = ?"))
        .bind(file)
        .bind(id)
        .execute(db)
        .await?;
    Ok(old)
}

/// Delete a bag with its grind settings. Returns its photo files.
pub async fn delete(db: &Db, id: i64) -> Result<Vec<String>> {
    let Some(bag) = get(db, id).await? else {
        return Ok(vec![]);
    };
    sqlx::query("DELETE FROM bags WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok([bag.card_photo, bag.bean_photo]
        .into_iter()
        .flatten()
        .collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoKind {
    Card,
    Beans,
}

impl PhotoKind {
    fn column(self) -> &'static str {
        match self {
            PhotoKind::Card => "card_photo",
            PhotoKind::Beans => "bean_photo",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "card" => Some(PhotoKind::Card),
            "beans" => Some(PhotoKind::Beans),
            _ => None,
        }
    }
}
