//! Settings: password, sessions, language, theme, card reading.

use askama::Template;
use axum::{
    Form,
    extract::{Query, State},
    response::Response,
};
use serde::Deserialize;

use super::{Flash, redirect_err, redirect_ok, render};
use crate::{
    app::AppState,
    config::UiAuth,
    db,
    error::AppResult,
    ocr::ScanMode,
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
    model: String,
    scan_mode: &'static str,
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
        model: s.cfg.mistral_model.clone(),
        scan_mode: ScanMode::load(&s.db).await?.as_str(),
    })
}

#[derive(Debug, Deserialize)]
pub struct ScanModeForm {
    #[serde(default)]
    scan_mode: String,
}

/// `POST /settings/scan-mode`: how card photos are read.
pub async fn set_scan_mode(
    State(s): State<AppState>,
    lang: Lang,
    Form(f): Form<ScanModeForm>,
) -> AppResult<Response> {
    let t = lang.tr();
    let Some(mode) = ScanMode::parse(&f.scan_mode) else {
        return Ok(redirect_err("/settings#ocr", t.scan_mode_invalid));
    };
    db::settings::set(&s.db, ScanMode::SETTING, mode.as_str()).await?;
    Ok(redirect_ok("/settings#ocr", t.settings_saved))
}
