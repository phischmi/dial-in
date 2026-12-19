//! A roast (bag): its coffee, rating and recipe, photos, the history of
//! grind settings with the form for a new one, and the grind recommendation.

use std::collections::HashMap;

use askama::Template;
use axum::{
    Form,
    extract::{Multipart, Path, Query, State},
    response::Response,
};
use serde::Deserialize;

use super::{Flash, ScanPhotos, Upload, redirect_err, redirect_ok, render, save_photo};
use crate::{
    app::AppState,
    db::{
        self,
        bags::{Bag, BagInput, NewBag, PhotoKind, parse_date},
        coffees::Coffee,
        grinds::{Grind, GrindInput},
        setups::Setup,
    },
    error::{AppError, AppResult},
    recommend::{self, Method, Recommendation},
    util::num,
    web::{
        i18n::{Lang, Tr},
        views::today,
    },
};

/// The recommendation box, also served alone when the setup changes.
#[derive(Template)]
#[template(path = "_recommendation.html")]
struct RecoFragment {
    t: &'static Tr,
    setup: Option<Setup>,
    reco: Option<Recommendation>,
}

impl RecoFragment {
    fn method_text(&self) -> &'static str {
        match self.reco.as_ref().map(|r| r.method) {
            Some(Method::SameCoffee) => self.t.reco_same_coffee,
            Some(Method::Similar) | None => self.t.reco_similar,
        }
    }
}

struct GrindRow {
    grind: Grind,
    setup: String,
    /// The newest grind of this roast on its setup.
    current: bool,
}

#[derive(Template)]
#[template(path = "bag.html")]
struct BagPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    bag: Bag,
    coffee: Coffee,
    age_days: Option<i64>,
    grinds: Vec<GrindRow>,
    setups: Vec<Setup>,
    setup_id: i64,
    reco: RecoFragment,
    /// Prefilled grind: the current one on the setup, else the recommendation.
    grind: String,
    today: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct DetailQuery {
    setup: Option<i64>,
    #[serde(flatten)]
    flash: Flash,
}

pub async fn detail(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Query(q): Query<DetailQuery>,
) -> AppResult<Response> {
    let bag = db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    let coffee = db::coffees::get(&s.db, bag.coffee_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let grinds = db::grinds::for_bag(&s.db, id).await?;
    let all_setups = db::setups::list(&s.db, true).await?;
    let names: HashMap<i64, String> = all_setups.iter().map(|u| (u.id, u.name.clone())).collect();
    let setups: Vec<Setup> = all_setups.into_iter().filter(|u| !u.archived).collect();

    // Setup: asked for, else this roast's last one, else the last used overall.
    let wanted = match q.setup {
        Some(x) => Some(x),
        None => match grinds.first() {
            Some(g) => Some(g.setup_id),
            None => db::grinds::last_setup(&s.db).await?,
        },
    };
    let setup = wanted
        .and_then(|w| setups.iter().find(|u| u.id == w))
        .or(setups.first())
        .cloned();
    let current = setup
        .as_ref()
        .and_then(|u| grinds.iter().find(|g| g.setup_id == u.id));
    // A recommendation only while the roast has no grind on this setup.
    let reco = match (&setup, current) {
        (Some(u), None) => recommend::for_bag(&s.db, u, id, today()).await?,
        _ => None,
    };
    let grind = current
        .map(|g| g.grind)
        .or(reco.as_ref().map(|r| r.grind))
        .map(num)
        .unwrap_or_default();

    let mut seen = std::collections::HashSet::new();
    let t = lang.tr();
    render(&BagPage {
        t,
        lang,
        title: coffee.name.clone(),
        nav: "home",
        flash: q.flash,
        age_days: bag.age_on(today()),
        setup_id: setup.as_ref().map(|u| u.id).unwrap_or_default(),
        reco: RecoFragment {
            t,
            setup: setup.filter(|_| current.is_none()),
            reco,
        },
        grinds: grinds
            .into_iter()
            .map(|g| GrindRow {
                setup: names.get(&g.setup_id).cloned().unwrap_or_default(),
                current: seen.insert(g.setup_id),
                grind: g,
            })
            .collect(),
        setups,
        grind,
        today: today().format("%Y-%m-%d").to_string(),
        bag,
        coffee,
    })
}

#[derive(Debug, Deserialize)]
pub struct RecoQuery {
    setup_id: i64,
}

/// `GET /bags/{id}/recommend?setup_id=…` (htmx, when the setup changes).
pub async fn recommend_fragment(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Query(q): Query<RecoQuery>,
) -> AppResult<Response> {
    let has_grind = db::grinds::for_bag(&s.db, id)
        .await?
        .iter()
        .any(|g| g.setup_id == q.setup_id);
    let setup = db::setups::get(&s.db, q.setup_id)
        .await?
        .filter(|_| !has_grind);
    let reco = match &setup {
        Some(u) => recommend::for_bag(&s.db, u, id, today()).await?,
        None => None,
    };
    render(&RecoFragment {
        t: lang.tr(),
        setup,
        reco,
    })
}

#[derive(Debug, Deserialize)]
pub struct NewBagForm {
    #[serde(default)]
    roast_date: String,
    /// From a scan: its photos and the one chosen as the new cover (empty
    /// keeps the coffee's current one).
    #[serde(default)]
    photos: String,
    #[serde(default)]
    cover: String,
}

/// `POST /coffees/{id}/bags`: another bag of a known coffee, from the coffee
/// page or from a scan of its card.
pub async fn create(
    State(s): State<AppState>,
    lang: Lang,
    Path(coffee_id): Path<i64>,
    Form(f): Form<NewBagForm>,
) -> AppResult<Response> {
    let coffee = db::coffees::get(&s.db, coffee_id)
        .await?
        .ok_or(AppError::NotFound)?;
    let scan = ScanPhotos::parse(&f.photos, &f.cover);
    let mut unused = scan.discard;
    if let Some(cover) = &scan.cover {
        unused.extend(db::coffees::set_photo(&s.db, coffee_id, Some(cover)).await?);
    }
    s.photos.remove(&unused).await;
    let id = db::bags::create(
        &s.db,
        &NewBag {
            coffee_id,
            roast_date: parse_date(Some(&f.roast_date)),
            ..NewBag::with_recipe_of(&coffee)
        },
    )
    .await?;
    Ok(redirect_ok(&format!("/bags/{id}"), lang.tr().bag_added))
}

pub async fn update(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<BagInput>,
) -> AppResult<Response> {
    db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    db::bags::update(&s.db, id, &f.normalized()).await?;
    Ok(redirect_ok(&format!("/bags/{id}"), lang.tr().bag_saved))
}

#[derive(Debug, Deserialize)]
pub struct FinishedForm {
    #[serde(default)]
    finished: String,
}

pub async fn set_finished(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<FinishedForm>,
) -> AppResult<Response> {
    let finished = f.finished == "1";
    db::bags::set_finished(&s.db, id, finished).await?;
    let t = lang.tr();
    let msg = if finished {
        t.bag_finished_msg
    } else {
        t.bag_reopened_msg
    };
    Ok(redirect_ok(&format!("/bags/{id}"), msg))
}

pub async fn delete(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let bag = db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    let photos = db::bags::delete(&s.db, id).await?;
    s.photos.remove(&photos).await;
    Ok(redirect_ok(
        &format!("/coffees/{}", bag.coffee_id),
        lang.tr().bag_deleted,
    ))
}

pub async fn upload_photo(
    State(s): State<AppState>,
    lang: Lang,
    Path((id, kind)): Path<(i64, String)>,
    multipart: Multipart,
) -> AppResult<Response> {
    let kind = PhotoKind::parse(&kind).ok_or(AppError::NotFound)?;
    db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    let back = format!("/bags/{id}");
    let up = Upload::read(multipart).await?;
    let Some(bytes) = up.photo() else {
        return Ok(redirect_err(&back, lang.tr().photo_missing));
    };
    let name = match save_photo(&s, &bytes, lang).await {
        Ok(n) => n,
        Err(msg) => return Ok(redirect_err(&back, &msg)),
    };
    if let Some(old) = db::bags::set_photo(&s.db, id, kind, &name).await? {
        s.photos.remove(&[old]).await;
    }
    Ok(redirect_ok(&back, lang.tr().photo_saved))
}

pub async fn add_grind(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<GrindInput>,
) -> AppResult<Response> {
    let t = lang.tr();
    let bag = db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    let back = format!("/bags/{id}?setup={}", f.setup_id);
    let Some(setup) = db::setups::get(&s.db, f.setup_id).await? else {
        return Ok(redirect_err(&format!("/bags/{id}"), t.grind_setup_missing));
    };
    if !f.grind.is_finite() || f.grind < setup.scale_min || f.grind > setup.scale_max {
        return Ok(redirect_err(
            &back,
            &(t.grind_out_of_range)(&num(setup.scale_min), &num(setup.scale_max)),
        ));
    }
    let day = parse_date(Some(&f.day)).unwrap_or_else(today);
    db::grinds::create(&s.db, id, &f, day).await?;
    db::coffees::touch(&s.db, bag.coffee_id).await?;
    Ok(redirect_ok(&format!("{back}#grinds"), t.grind_saved))
}

pub async fn delete_grind(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let g = db::grinds::get(&s.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    db::grinds::delete(&s.db, id).await?;
    Ok(redirect_ok(
        &format!("/bags/{}#grinds", g.bag_id),
        lang.tr().grind_deleted,
    ))
}
