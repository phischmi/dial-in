//! Server-rendered UI pages (askama + htmx).

use askama::Template;
use axum::{
    Router,
    extract::{Multipart, Path, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::Deserialize;

use super::i18n::Lang;
use crate::{
    app::AppState,
    error::{AppError, AppResult},
    photos,
};

mod bags;
mod coffees;
mod dashboard;
mod scan;
mod settings;
mod setups;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(dashboard::page))
        .route("/coffees", get(coffees::list).post(coffees::create))
        .route("/coffees/new", get(coffees::new_form))
        .route("/coffees/{id}", get(coffees::detail).post(coffees::update))
        .route("/coffees/{id}/edit", get(coffees::edit_form))
        .route("/coffees/{id}/delete", post(coffees::delete))
        .route("/coffees/{id}/bags", post(bags::create))
        .route("/coffees/{id}/photo", post(coffees::upload_photo))
        .route("/coffees/{id}/photo/delete", post(coffees::delete_photo))
        .route("/scan", get(scan::page).post(scan::upload))
        .route("/bags/{id}", get(bags::detail).post(bags::update))
        .route("/bags/{id}/finished", post(bags::set_finished))
        .route("/bags/{id}/delete", post(bags::delete))
        .route("/bags/{id}/photo/{kind}", post(bags::upload_photo))
        .route("/bags/{id}/recommend", get(bags::recommend_fragment))
        .route("/bags/{id}/grinds", post(bags::add_grind))
        .route("/grinds/{id}/delete", post(bags::delete_grind))
        .route("/setups", get(setups::list).post(setups::create))
        .route("/setups/{id}", get(setups::edit_form).post(setups::update))
        .route("/setups/{id}/archive", post(setups::archive))
        .route("/setups/{id}/delete", post(setups::delete))
        .route("/settings", get(settings::page))
        .route("/settings/scan-mode", post(settings::set_scan_mode))
        .route("/photos/{name}", get(photo))
}

// ---------------------------------------------------------------------------
// Helpers

fn render<T: Template>(t: &T) -> AppResult<Response> {
    Ok(Html(t.render()?).into_response())
}

/// One-shot message passed via query string after a redirect.
#[derive(Debug, Default, Deserialize)]
pub struct Flash {
    ok: Option<String>,
    err: Option<String>,
}

pub(crate) fn redirect_ok(path: &str, msg: &str) -> Response {
    redirect_msg(path, "ok", msg)
}

pub(crate) fn redirect_err(path: &str, msg: &str) -> Response {
    redirect_msg(path, "err", msg)
}

fn redirect_msg(path: &str, kind: &str, msg: &str) -> Response {
    let q: String = url::form_urlencoded::Serializer::new(String::new())
        .append_pair(kind, msg)
        .finish();
    // The query goes before a #fragment, else the browser drops it.
    let (path, frag) = match path.split_once('#') {
        Some((p, f)) => (p, format!("#{f}")),
        None => (path, String::new()),
    };
    let sep = if path.contains('?') { '&' } else { '?' };
    Redirect::to(&format!("{path}{sep}{q}{frag}")).into_response()
}

/// A multipart form with one or more `photo` files; other fields are
/// ignored.
#[derive(Debug, Default)]
struct Upload {
    photos: Vec<Vec<u8>>,
}

impl Upload {
    async fn read(mut m: Multipart) -> AppResult<Upload> {
        let mut up = Upload::default();
        while let Some(field) = m
            .next_field()
            .await
            .map_err(|e| AppError::BadRequest(e.to_string()))?
        {
            let name = field.name().unwrap_or_default().to_string();
            if name == "photo" {
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(e.to_string()))?;
                if !bytes.is_empty() {
                    up.photos.push(bytes.to_vec());
                }
            }
        }
        Ok(up)
    }

    /// The first photo, for forms that take one.
    fn photo(self) -> Option<Vec<u8>> {
        self.photos.into_iter().next()
    }
}

/// `GET /photos/{name}`: a stored card or bean photo (behind the login).
async fn photo(State(s): State<AppState>, Path(name): Path<String>) -> Response {
    match s.photos.load(&name).await {
        Some((bytes, fmt)) => (
            [
                (header::CONTENT_TYPE, fmt.mime()),
                // Names are random and never reused.
                (
                    header::CACHE_CONTROL,
                    "private, max-age=31536000, immutable",
                ),
            ],
            bytes,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Store an uploaded photo; a message for the user if it is not an image.
async fn save_photo(s: &AppState, bytes: &[u8], lang: Lang) -> Result<String, String> {
    if photos::Format::sniff(bytes).is_none() {
        return Err(lang.tr().photo_invalid.into());
    }
    s.photos.save(bytes).await.map_err(|e| {
        tracing::error!(error = ?e, "storing photo failed");
        lang.tr().photo_failed.to_string()
    })
}

/// The photos of a card scan as they travel through the review form: their
/// file names, comma-separated, and the one chosen as cover.
pub(crate) struct ScanPhotos {
    /// The chosen cover, if it is one of the scan's photos.
    pub cover: Option<String>,
    /// The other photos, to be deleted.
    pub discard: Vec<String>,
}

impl ScanPhotos {
    pub fn parse(list: &str, cover: &str) -> Self {
        let mut names: Vec<String> = list
            .split(',')
            .map(str::trim)
            .filter(|n| photos::valid_name(n).is_some())
            .map(str::to_string)
            .collect();
        names.dedup();
        names.truncate(photos::MAX_SCAN);
        let cover = names
            .iter()
            .position(|n| n == cover)
            .map(|i| names.remove(i));
        Self {
            cover,
            discard: names,
        }
    }
}
