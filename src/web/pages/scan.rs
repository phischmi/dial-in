//! Card scan: photo → Mistral OCR → prefilled coffee form for review.
//! Without an API key the photo is kept and the form starts empty.

use askama::Template;
use axum::{
    extract::{Multipart, Query, State},
    response::Response,
};

use super::{Flash, Upload, coffees::FormPage, redirect_err, render, save_photo};
use crate::{
    app::AppState,
    db,
    error::AppResult,
    web::i18n::{Lang, Tr},
};

#[derive(Template)]
#[template(path = "scan.html")]
struct ScanPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    ocr: bool,
}

pub async fn page(
    State(s): State<AppState>,
    lang: Lang,
    Query(flash): Query<Flash>,
) -> AppResult<Response> {
    let t = lang.tr();
    render(&ScanPage {
        t,
        lang,
        title: t.scan_title.into(),
        nav: "scan",
        flash,
        ocr: s.ocr.configured(),
    })
}

pub async fn upload(
    State(s): State<AppState>,
    lang: Lang,
    multipart: Multipart,
) -> AppResult<Response> {
    let t = lang.tr();
    let up = Upload::read(multipart).await?;
    let Some(bytes) = up.photo else {
        return Ok(redirect_err("/scan", t.photo_missing));
    };
    let name = match save_photo(&s, &bytes, lang).await {
        Ok(n) => n,
        Err(msg) => return Ok(redirect_err("/scan", &msg)),
    };

    let mut page = FormPage::new(lang);
    page.title = t.scan_review.into();
    page.nav = "scan";
    page.card_photo = name;
    if s.ocr.configured() {
        match s.ocr.scan(&bytes).await {
            Ok(scan) => {
                page.scanned = true;
                page.roast_date = scan.roast_date.unwrap_or_default();
                page.known = if scan.coffee.name.is_empty() {
                    None
                } else {
                    db::coffees::find_same(&s.db, &scan.coffee.roaster, &scan.coffee.name).await?
                };
                page.c = scan.coffee;
            }
            Err(e) => {
                tracing::warn!(error = ?e, "card OCR failed");
                page.error = Some(t.scan_failed.into());
            }
        }
    }
    render(&page)
}
