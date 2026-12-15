//! Coffees: list, detail with bags, create/edit form.

use askama::Template;
use axum::{
    Form,
    extract::{Path, Query, State},
    response::Response,
};
use serde::Deserialize;

use super::{Flash, redirect_ok, render};
use crate::{
    app::AppState,
    db::{
        self,
        bags::{Bag, NewBag, parse_date},
        coffees::{Coffee, CoffeeInput, CoffeeRow},
    },
    error::{AppError, AppResult},
    web::i18n::{Lang, Tr},
};

#[derive(Template)]
#[template(path = "coffees.html")]
struct ListPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    q: String,
    coffees: Vec<CoffeeRow>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    q: String,
    #[serde(flatten)]
    flash: Flash,
}

pub async fn list(
    State(s): State<AppState>,
    lang: Lang,
    Query(q): Query<ListQuery>,
) -> AppResult<Response> {
    let t = lang.tr();
    render(&ListPage {
        t,
        lang,
        title: t.nav_coffees.into(),
        nav: "coffees",
        flash: q.flash,
        coffees: db::coffees::list(&s.db, &q.q).await?,
        q: q.q,
    })
}

#[derive(Template)]
#[template(path = "coffee.html")]
struct DetailPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    coffee: Coffee,
    bags: Vec<Bag>,
    today: String,
}

pub async fn detail(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Query(flash): Query<Flash>,
) -> AppResult<Response> {
    let coffee = db::coffees::get(&s.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    render(&DetailPage {
        t: lang.tr(),
        lang,
        title: coffee.name.clone(),
        nav: "coffees",
        flash,
        bags: db::bags::for_coffee(&s.db, id).await?,
        coffee,
        today: crate::web::views::today().format("%Y-%m-%d").to_string(),
    })
}

/// The coffee form: new, edit, or the result of a card scan.
#[derive(Template)]
#[template(path = "coffee_form.html")]
pub struct FormPage {
    pub t: &'static Tr,
    pub lang: Lang,
    pub title: String,
    pub nav: &'static str,
    /// Set when editing.
    pub id: Option<i64>,
    pub c: CoffeeInput,
    /// For a new coffee: the first bag.
    pub roast_date: String,
    pub card_photo: String,
    /// A scan found a coffee that is already known.
    pub known: Option<Coffee>,
    /// The scan ran (so the fields came from OCR).
    pub scanned: bool,
    pub error: Option<String>,
}

impl FormPage {
    pub fn new(lang: Lang) -> Self {
        let t = lang.tr();
        Self {
            t,
            lang,
            title: t.coffee_new.into(),
            nav: "coffees",
            id: None,
            c: CoffeeInput::default(),
            roast_date: String::new(),
            card_photo: String::new(),
            known: None,
            scanned: false,
            error: None,
        }
    }
}

pub async fn new_form(lang: Lang) -> AppResult<Response> {
    render(&FormPage::new(lang))
}

pub async fn edit_form(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let coffee = db::coffees::get(&s.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    let mut page = FormPage::new(lang);
    page.title = coffee.name.clone();
    page.id = Some(id);
    page.c = CoffeeInput::from_coffee(&coffee);
    render(&page)
}

#[derive(Debug, Deserialize)]
pub struct CreateForm {
    #[serde(flatten)]
    coffee: CoffeeInput,
    #[serde(default)]
    roast_date: String,
    #[serde(default)]
    card_photo: String,
}

pub async fn create(
    State(s): State<AppState>,
    lang: Lang,
    Form(f): Form<CreateForm>,
) -> AppResult<Response> {
    let c = f.coffee.normalized();
    if c.name.is_empty() {
        let mut page = FormPage::new(lang);
        page.c = c;
        page.roast_date = f.roast_date;
        page.card_photo = f.card_photo;
        page.error = Some(lang.tr().coffee_name_required.into());
        return render(&page);
    }
    let id = db::coffees::create(&s.db, &c).await?;
    let card_photo = Some(f.card_photo).filter(|p| crate::photos::valid_name(p).is_some());
    let bag = db::bags::create(
        &s.db,
        &NewBag {
            coffee_id: id,
            roast_date: parse_date(Some(&f.roast_date)),
            card_photo,
            ..Default::default()
        },
    )
    .await?;
    Ok(redirect_ok(&format!("/bags/{bag}"), lang.tr().coffee_saved))
}

pub async fn update(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(c): Form<CoffeeInput>,
) -> AppResult<Response> {
    let c = c.normalized();
    if c.name.is_empty() {
        let mut page = FormPage::new(lang);
        page.id = Some(id);
        page.c = c;
        page.error = Some(lang.tr().coffee_name_required.into());
        return render(&page);
    }
    if !db::coffees::update(&s.db, id, &c).await? {
        return Err(AppError::NotFound);
    }
    Ok(redirect_ok(
        &format!("/coffees/{id}"),
        lang.tr().coffee_saved,
    ))
}

pub async fn delete(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let photos = db::coffees::delete(&s.db, id).await?;
    s.photos.remove(&photos).await;
    Ok(redirect_ok("/coffees", lang.tr().coffee_deleted))
}
