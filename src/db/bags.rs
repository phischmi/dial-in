//! Bags: one purchase (one roast batch) of a coffee, with its photos.

use anyhow::Result;
use chrono::NaiveDate;

use super::{Db, coffees::Coffee, now};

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

/// A bag together with its coffee, for lists.
#[derive(Debug, Clone)]
pub struct BagWithCoffee {
    pub bag: Bag,
    pub coffee: Coffee,
    pub shots: i64,
    pub last_shot_at: Option<i64>,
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
}

const COLS: &str =
    "id, coffee_id, roast_date, opened_date, finished, card_photo, bean_photo, notes, created_at";

fn fmt_date(d: Option<NaiveDate>) -> Option<String> {
    d.map(|d| d.format("%Y-%m-%d").to_string())
}

pub async fn create(db: &Db, b: &NewBag) -> Result<i64> {
    let r = sqlx::query(
        "INSERT INTO bags (coffee_id, roast_date, opened_date, card_photo, bean_photo, notes, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(b.coffee_id)
    .bind(fmt_date(b.roast_date))
    .bind(fmt_date(b.opened_date))
    .bind(&b.card_photo)
    .bind(&b.bean_photo)
    .bind(b.notes.trim())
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
    let rows: Vec<(i64, i64, Option<i64>)> = sqlx::query_as(sql!(
        "SELECT b.id, (SELECT count(*) FROM shots s WHERE s.bag_id = b.id), \
                (SELECT max(created_at) FROM shots s WHERE s.bag_id = b.id) AS last \
         FROM bags b {} \
         ORDER BY coalesce(last, b.created_at) DESC",
        if open_only {
            "WHERE b.finished = 0"
        } else {
            ""
        }
    ))
    .fetch_all(db)
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for (id, shots, last_shot_at) in rows {
        if let Some(bag) = get(db, id).await?
            && let Some(coffee) = super::coffees::get(db, bag.coffee_id).await?
        {
            out.push(BagWithCoffee {
                bag,
                coffee,
                shots,
                last_shot_at,
            });
        }
    }
    Ok(out)
}

pub async fn update(
    db: &Db,
    id: i64,
    roast_date: Option<NaiveDate>,
    opened_date: Option<NaiveDate>,
    notes: &str,
) -> Result<()> {
    sqlx::query("UPDATE bags SET roast_date = ?, opened_date = ?, notes = ? WHERE id = ?")
        .bind(fmt_date(roast_date))
        .bind(fmt_date(opened_date))
        .bind(notes.trim())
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

/// Delete a bag with its shots. Returns its photo files.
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
