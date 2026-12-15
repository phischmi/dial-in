//! Setups: grinder + burrs, with the scale of the grind dial.

use askama::Template;
use axum::{
    Form,
    extract::{Path, Query, State},
    response::Response,
};

use super::{Flash, redirect_err, redirect_ok, render};
use crate::{
    app::AppState,
    db::{
        self,
        setups::{Setup, SetupInput},
    },
    error::{AppError, AppResult},
    web::i18n::{Lang, Tr},
};

#[derive(Template)]
#[template(path = "setups.html")]
struct ListPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    setups: Vec<Setup>,
}

pub async fn list(
    State(s): State<AppState>,
    lang: Lang,
    Query(flash): Query<Flash>,
) -> AppResult<Response> {
    let t = lang.tr();
    render(&ListPage {
        t,
        lang,
        title: t.nav_setups.into(),
        nav: "setups",
        flash,
        setups: db::setups::list(&s.db, true).await?,
    })
}

#[derive(Template)]
#[template(path = "setup_form.html")]
struct EditPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    setup: Setup,
}

pub async fn edit_form(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Query(flash): Query<Flash>,
) -> AppResult<Response> {
    let setup = db::setups::get(&s.db, id)
        .await?
        .ok_or(AppError::NotFound)?;
    render(&EditPage {
        t: lang.tr(),
        lang,
        title: setup.name.clone(),
        nav: "setups",
        flash,
        setup,
    })
}

pub async fn create(
    State(s): State<AppState>,
    lang: Lang,
    Form(f): Form<SetupInput>,
) -> AppResult<Response> {
    let t = lang.tr();
    if !f.is_valid() {
        return Ok(redirect_err("/setups", t.setup_invalid));
    }
    db::setups::create(&s.db, &f).await?;
    Ok(redirect_ok("/setups", t.setup_saved))
}

pub async fn update(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<SetupInput>,
) -> AppResult<Response> {
    let t = lang.tr();
    if !f.is_valid() {
        return Ok(redirect_err(&format!("/setups/{id}"), t.setup_invalid));
    }
    if !db::setups::update(&s.db, id, &f).await? {
        return Err(AppError::NotFound);
    }
    Ok(redirect_ok("/setups", t.setup_saved))
}

#[derive(Debug, serde::Deserialize)]
pub struct ArchiveForm {
    #[serde(default)]
    archived: String,
}

pub async fn archive(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
    Form(f): Form<ArchiveForm>,
) -> AppResult<Response> {
    db::setups::set_archived(&s.db, id, f.archived == "1").await?;
    Ok(redirect_ok("/setups", lang.tr().setup_saved))
}

pub async fn delete(
    State(s): State<AppState>,
    lang: Lang,
    Path(id): Path<i64>,
) -> AppResult<Response> {
    let t = lang.tr();
    if db::setups::delete(&s.db, id).await? {
        Ok(redirect_ok("/setups", t.setup_deleted))
    } else {
        Ok(redirect_err("/setups", t.setup_in_use))
    }
}
