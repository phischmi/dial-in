//! Settings: password, sessions, language, theme and OCR status.

use askama::Template;
use axum::{
    extract::{Query, State},
    response::Response,
};

use super::{Flash, render};
use crate::{
    app::AppState,
    config::UiAuth,
    db,
    error::AppResult,
    web::i18n::{Lang, Tr},
};

#[derive(Template)]
#[template(path = "settings.html")]
struct SettingsPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    password_login: bool,
    sessions: i64,
    min_len: usize,
    ocr: bool,
    ocr_model: String,
}

pub async fn page(
    State(s): State<AppState>,
    lang: Lang,
    Query(flash): Query<Flash>,
) -> AppResult<Response> {
    let t = lang.tr();
    render(&SettingsPage {
        t,
        lang,
        title: t.nav_settings.into(),
        nav: "settings",
        flash,
        password_login: s.cfg.ui_auth == UiAuth::Password,
        sessions: db::ui_sessions::count(&s.db).await?,
        min_len: crate::auth::MIN_LEN,
        ocr: s.ocr.configured(),
        ocr_model: s.cfg.mistral_ocr_model.clone(),
    })
}
