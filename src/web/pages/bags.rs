//! A bag: its coffee, photos, shots, the shot form and the grind
//! recommendation.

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
        bags::{Bag, NewBag, PhotoKind, parse_date},
        coffees::Coffee,
        setups::Setup,
        shots::{Shot, ShotInput},
    },
    error::{AppError, AppResult},
    recommend::{self, Method, Recommendation},
    util::{num, opt_num},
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
            Some(Method::ThisBag) => self.t.reco_this_bag,
            Some(Method::SameCoffee) => self.t.reco_same_coffee,
            Some(Method::Similar) | None => self.t.reco_similar,
        }
    }
}

struct ShotRow {
    shot: Shot,
    setup: String,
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
    shots: Vec<ShotRow>,
    setups: Vec<Setup>,
    setup_id: i64,
    reco: RecoFragment,
    /// Prefilled values of the shot form.
    grind: String,
    dose: String,
    yield_g: String,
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
    let shots = db::shots::for_bag(&s.db, id).await?;
    let all_setups = db::setups::list(&s.db, true).await?;
    let names: HashMap<i64, String> = all_setups.iter().map(|u| (u.id, u.name.clone())).collect();
    let setups: Vec<Setup> = all_setups.into_iter().filter(|u| !u.archived).collect();

    // Setup: asked for, else this bag's last one, else the last used overall.
    let wanted = match q.setup {
        Some(x) => Some(x),
        None => match shots.first() {
            Some(sh) => Some(sh.setup_id),
            None => db::shots::last_setup(&s.db).await?,
        },
    };
    let setup = wanted
        .and_then(|w| setups.iter().find(|u| u.id == w))
        .or(setups.first())
        .cloned();
    let reco = match &setup {
        Some(u) => recommend::for_bag(&s.db, u, id, today()).await?,
        None => None,
    };

    // Prefill: the recommendation, else this bag's last shot on the setup.
    let last_here = setup
        .as_ref()
        .and_then(|u| shots.iter().find(|sh| sh.setup_id == u.id));
    let last_any = shots.first();
    let grind = reco
        .as_ref()
        .map(|r| r.grind)
        .or(last_here.map(|sh| sh.grind))
        .map(num)
        .unwrap_or_default();
    let dose = opt_num(last_any.and_then(|sh| sh.dose_g).or(coffee.recipe_dose_g));
    let yield_g = opt_num(last_any.and_then(|sh| sh.yield_g).or(coffee.recipe_yield_g));

    let t = lang.tr();
    render(&BagPage {
        t,
        lang,
        title: coffee.name.clone(),
        nav: "home",
        flash: q.flash,
        age_days: bag.age_on(today()),
        setup_id: setup.as_ref().map(|u| u.id).unwrap_or_default(),
        reco: RecoFragment { t, setup, reco },
        shots: shots
            .into_iter()
            .map(|shot| ShotRow {
                setup: names.get(&shot.setup_id).cloned().unwrap_or_default(),
                shot,
            })
            .collect(),
        setups,
        grind,
        dose,
        yield_g,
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
    let setup = db::setups::get(&s.db, q.setup_id).await?;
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
    db::coffees::get(&s.db, coffee_id)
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
            ..Default::default()
        },
    )
    .await?;
    Ok(redirect_ok(&format!("/bags/{id}"), lang.tr().bag_added))
}

#[derive(Debug, Deserialize)]
pub struct BagForm {
    #[serde(default)]
    roast_date: String,
    #[serde(default)]
    opened_date: String,
    #[serde(default)]
    notes: String,
}

pub async fn update(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<BagForm>,
) -> AppResult<Response> {
    db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    db::bags::update(
        &s.db,
        id,
        parse_date(Some(&f.roast_date)),
        parse_date(Some(&f.opened_date)),
        &f.notes,
    )
    .await?;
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

pub async fn add_shot(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<ShotInput>,
) -> AppResult<Response> {
    let t = lang.tr();
    let bag = db::bags::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    let back = format!("/bags/{id}?setup={}", f.setup_id);
    let Some(setup) = db::setups::get(&s.db, f.setup_id).await? else {
        return Ok(redirect_err(&format!("/bags/{id}"), t.shot_setup_missing));
    };
    let f = f.normalized();
    if !f.grind.is_finite() || f.grind < setup.scale_min || f.grind > setup.scale_max {
        return Ok(redirect_err(
            &back,
            &(t.shot_grind_out_of_range)(&num(setup.scale_min), &num(setup.scale_max)),
        ));
    }
    db::shots::create(&s.db, id, &f).await?;
    db::coffees::touch(&s.db, bag.coffee_id).await?;
    Ok(redirect_ok(&format!("{back}#shots"), t.shot_saved))
}

pub async fn delete_shot(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let shot = db::shots::get(&s.db, id).await?.ok_or(AppError::NotFound)?;
    db::shots::delete(&s.db, id).await?;
    Ok(redirect_ok(
        &format!("/bags/{}#shots", shot.bag_id),
        lang.tr().shot_deleted,
    ))
}
