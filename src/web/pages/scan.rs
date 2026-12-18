//! Card scan: up to five photos → OCR model and LLM → prefilled coffee form for
//! review, where one photo is chosen as the coffee's cover. Without an API
//! key the photos are kept for that choice and the form starts empty.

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
    ocr::ScanMode,
    photos::MAX_SCAN,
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
    max_photos: usize,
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
        max_photos: MAX_SCAN,
    })
}

pub async fn upload(
    State(s): State<AppState>,
    lang: Lang,
    multipart: Multipart,
) -> AppResult<Response> {
    let t = lang.tr();
    let up = Upload::read(multipart).await?;
    if up.photos.is_empty() {
        return Ok(redirect_err("/scan", t.photo_missing));
    }
    if up.photos.len() > MAX_SCAN {
        return Ok(redirect_err("/scan", &(t.photos_too_many)(MAX_SCAN)));
    }
    let mut names = Vec::with_capacity(up.photos.len());
    for bytes in &up.photos {
        match save_photo(&s, bytes, lang).await {
            Ok(n) => names.push(n),
            Err(msg) => {
                s.photos.remove(&names).await;
                return Ok(redirect_err("/scan", &msg));
            }
        }
    }

    let mut page = FormPage::new(lang);
    page.title = t.scan_review.into();
    page.nav = "scan";
    page.cover = names[0].clone();
    page.photos = names;
    if s.ocr.configured() {
        match s.ocr.scan(&up.photos, ScanMode::load(&s.db).await?).await {
            Ok(scan) => {
                page.scanned = true;
                page.roast_date = scan.roast_date.unwrap_or_default();
                page.known = if scan.coffee.name.is_empty() {
                    None
                } else {
                    db::coffees::find_same(&s.db, &scan.coffee.roaster, &scan.coffee.name).await?
                };
                // A known coffee keeps its cover unless another is chosen.
                if page.known.as_ref().is_some_and(|k| k.photo.is_some()) {
                    page.cover.clear();
                }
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
