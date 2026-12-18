#![allow(dead_code)]

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, header},
    response::Response,
};
use dial_in::{app::AppState, config::Config, db};
use tower::ServiceExt;

pub struct TestEnv {
    pub db: db::Db,
    pub cfg: Config,
    pub dir: tempfile::TempDir,
}

pub async fn setup() -> TestEnv {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}", dir.path().join("test.db").display());
    let db = db::connect(&url).await.unwrap();
    TestEnv {
        db,
        cfg: Config::for_tests(url, dir.path().to_path_buf()),
        dir,
    }
}

impl TestEnv {
    pub fn app(&self) -> axum::Router {
        let state = AppState::new(self.db.clone(), Arc::new(self.cfg.clone())).unwrap();
        dial_in::web::router(state)
    }
}

pub async fn body(resp: Response) -> String {
    let b = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    String::from_utf8_lossy(&b).into_owned()
}

pub async fn get(app: &axum::Router, path: &str) -> Response {
    app.clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

/// A same-origin form post, as a browser sends it.
pub async fn post_form(app: &axum::Router, path: &str, form: &[(&str, &str)]) -> Response {
    let body: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    app.clone()
        .oneshot(
            Request::post(path)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

/// A same-origin multipart post with one file field `photo`.
pub async fn post_photo(app: &axum::Router, path: &str, bytes: &[u8]) -> Response {
    post_photos(app, path, &[bytes]).await
}

/// A same-origin multipart post with a `photo` field per file.
pub async fn post_photos(app: &axum::Router, path: &str, files: &[&[u8]]) -> Response {
    let boundary = "XdialinBoundaryX";
    let mut body = Vec::new();
    for (i, bytes) in files.iter().enumerate() {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"card{i}.jpg\"\r\n\
                 Content-Type: image/jpeg\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    app.clone()
        .oneshot(
            Request::post(path)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

pub fn location(resp: &Response) -> String {
    resp.headers()
        .get(header::LOCATION)
        .expect("redirect")
        .to_str()
        .unwrap()
        .to_string()
}

/// Smallest thing that passes as a JPEG.
pub const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0];
