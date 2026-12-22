//! End-to-end tests of the web UI through the router.

mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::{JPEG, body, get, location, post_form, post_photo, post_photos};
use dial_in::{
    config::{Secret, UiAuth},
    db,
};
use tower::ServiceExt;

/// Create a setup through the form and return its id.
async fn add_setup(app: &axum::Router) -> i64 {
    let resp = post_form(
        app,
        "/setups",
        &[
            ("name", "Niche"),
            ("grinder", "Niche Zero"),
            ("burrs", "Mazzer Kony"),
            ("scale_min", "0"),
            ("scale_max", "50"),
            ("scale_step", "0,5"),
        ],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    1
}

/// Create a coffee with its first bag; returns the bag id.
async fn add_coffee(app: &axum::Router, name: &str, roast: &str, process: &str) -> i64 {
    let resp = post_form(
        app,
        "/coffees",
        &[
            ("name", name),
            ("roaster", "Röstwerk"),
            ("country", "Kenya"),
            ("process", process),
            ("roast_level", roast),
            ("altitude_m", "1800"),
            ("roast_date", "2026-12-01"),
            ("recipe_dose_g", "18"),
            ("recipe_yield_g", ""),
        ],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let loc = location(&resp);
    loc.trim_start_matches("/bags/")
        .split('?')
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

/// Save a grind setting for a roast; returns the redirect target.
async fn add_grind(app: &axum::Router, bag: i64, setup: i64, grind: &str, day: &str) -> String {
    let resp = post_form(
        app,
        &format!("/bags/{bag}/grinds"),
        &[
            ("setup_id", &setup.to_string()),
            ("grind", grind),
            ("day", day),
        ],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    location(&resp)
}

/// Rate a roast through its form.
async fn rate(app: &axum::Router, bag: i64, rating: &str) {
    let resp = post_form(
        app,
        &format!("/bags/{bag}"),
        &[("roast_date", "2026-12-01"), ("rating", rating)],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn all_pages_render_and_escape() {
    let t = common::setup().await;
    let app = t.app();
    let setup = add_setup(&app).await;
    let bag = add_coffee(&app, "<b>Kiamabara</b>", "2", "Washed").await;
    let loc = add_grind(&app, bag, setup, "12,5", "2026-12-10").await;
    assert!(loc.contains("ok="), "{loc}");
    rate(&app, bag, "4").await;

    for path in [
        "/",
        "/coffees",
        "/coffees?q=Kiam",
        "/coffees/new",
        "/coffees/1",
        "/coffees/1/edit",
        &format!("/bags/{bag}"),
        &format!("/bags/{bag}/recommend?setup_id={setup}"),
        "/scan",
        "/setups",
        &format!("/setups/{setup}"),
        "/settings",
        "/healthz",
        "/sw.js",
        "/static/app.css",
        "/static/app.js",
        "/static/htmx.min.js",
        "/static/logo.svg",
        "/static/manifest.webmanifest",
        "/static/icon-192.png",
        "/static/apple-touch-icon.png",
    ] {
        let resp = get(&app, path).await;
        assert_eq!(resp.status(), StatusCode::OK, "{path}");
        let html = body(resp).await;
        assert!(
            !html.contains("<b>Kiamabara</b>"),
            "{path}: names must be escaped"
        );
        // Static files are cached for good: pages must name them with ?v=.
        for (i, _) in html.match_indices("\"/static/") {
            let url = html[i + 1..].split('"').next().unwrap();
            assert!(
                url.contains("?v=") || url == "/static/manifest.webmanifest",
                "{path}: {url} without ?v="
            );
        }
        if html.contains("</html>") {
            assert!(
                html.contains(r#"<a href="https://github.com/phischmi/dial-in""#),
                "{path}: every page links to the source code (AGPL)"
            );
        }
    }
    let html = body(get(&app, &format!("/bags/{bag}")).await).await;
    assert!(html.contains("12.5"), "grind with decimal comma is stored");
}

#[tokio::test]
async fn roast_keeps_rating_recipe_and_newest_grind() {
    let t = common::setup().await;
    let app = t.app();
    let setup = add_setup(&app).await;
    let bag = add_coffee(&app, "Kiamabara", "2", "Washed").await;
    let b = db::bags::get(&t.db, bag).await.unwrap().unwrap();
    assert_eq!(b.dose_g, Some(18.0), "recipe taken from the card");

    let resp = post_form(
        &app,
        &format!("/bags/{bag}"),
        &[
            ("roast_date", "2026-12-01"),
            ("rating", "4"),
            ("dose_g", "18,5"),
            ("yield_g", "40"),
            ("time_s", "28"),
            ("notes", "  fruity "),
        ],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let b = db::bags::get(&t.db, bag).await.unwrap().unwrap();
    assert_eq!(b.rating, Some(4));
    assert_eq!(
        (b.dose_g, b.yield_g, b.time_s),
        (Some(18.5), Some(40.0), Some(28.0))
    );
    assert_eq!(b.notes, "fruity");

    // Saved out of order: the later day counts, not the later entry.
    add_grind(&app, bag, setup, "14", "2026-12-12").await;
    add_grind(&app, bag, setup, "11", "2026-12-05").await;
    let grinds = db::grinds::for_bag(&t.db, bag).await.unwrap();
    assert_eq!(grinds.len(), 2);
    assert_eq!(grinds[0].grind, 14.0);
    let current = db::grinds::current_on_setup(&t.db, setup).await.unwrap();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].grind, 14.0);

    let html = body(get(&app, "/").await).await;
    assert!(
        html.contains("Grind 14"),
        "dashboard shows the current grind"
    );
    assert!(html.contains("★★★★☆"), "dashboard shows the rating");
    let html = body(get(&app, &format!("/bags/{bag}")).await).await;
    assert!(
        html.contains(r#"value="14""#),
        "form starts at the current grind"
    );
    assert!(
        !html.contains(r#"class="reco-value""#),
        "no recommendation once dialled in"
    );

    let id = grinds[0].id;
    let resp = post_form(&app, &format!("/grinds/{id}/delete"), &[]).await;
    assert!(location(&resp).contains("ok="));
    let current = db::grinds::current_on_setup(&t.db, setup).await.unwrap();
    assert_eq!(current[0].grind, 11.0, "the older one counts again");
}

#[tokio::test]
async fn recommendation_for_a_similar_coffee() {
    let t = common::setup().await;
    let app = t.app();
    let setup = add_setup(&app).await;
    let washed = add_coffee(&app, "Kiamabara", "2", "Washed").await;
    let natural = add_coffee(&app, "Sidamo", "4", "Natural").await;
    for (bag, grind) in [(washed, "10"), (natural, "18")] {
        add_grind(&app, bag, setup, grind, "2026-12-10").await;
        rate(&app, bag, "5").await;
    }
    let target = add_coffee(&app, "Gichathaini", "2", "washed").await;
    let html = body(get(&app, &format!("/bags/{target}")).await).await;
    let reco = &html[html.find(r#"id="reco""#).expect("recommendation box")..];
    let value = reco
        .split(r#"class="reco-value">"#)
        .nth(1)
        .and_then(|s| s.split('<').next())
        .unwrap();
    let v: f64 = value.parse().unwrap();
    assert!(v < 14.0, "closer to the washed light roast: {v}");
    assert!(reco.contains("Kiamabara"), "names its neighbour");
}

#[tokio::test]
async fn grind_outside_the_dial_is_rejected() {
    let t = common::setup().await;
    let app = t.app();
    let setup = add_setup(&app).await;
    let bag = add_coffee(&app, "Kiamabara", "2", "Washed").await;
    let loc = add_grind(&app, bag, setup, "80", "").await;
    assert!(loc.contains("err="));
    assert!(db::grinds::for_bag(&t.db, bag).await.unwrap().is_empty());
}

#[tokio::test]
async fn setup_with_grinds_is_not_deleted() {
    let t = common::setup().await;
    let app = t.app();
    let setup = add_setup(&app).await;
    let bag = add_coffee(&app, "Kiamabara", "2", "Washed").await;
    add_grind(&app, bag, setup, "10", "").await;
    let resp = post_form(&app, &format!("/setups/{setup}/delete"), &[]).await;
    assert!(location(&resp).contains("err="));
    assert!(db::setups::get(&t.db, setup).await.unwrap().is_some());
}

#[tokio::test]
async fn photos_upload_and_cleanup() {
    let t = common::setup().await;
    let app = t.app();
    let bag = add_coffee(&app, "Kiamabara", "2", "Washed").await;
    let resp = post_photo(&app, &format!("/bags/{bag}/photo/beans"), JPEG).await;
    assert!(location(&resp).contains("ok="));
    let file = db::bags::get(&t.db, bag)
        .await
        .unwrap()
        .unwrap()
        .bean_photo
        .unwrap();
    let resp = get(&app, &format!("/photos/{file}")).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()[header::CONTENT_TYPE], "image/jpeg");

    // Not an image: refused.
    let resp = post_photo(&app, &format!("/bags/{bag}/photo/card"), b"<svg/>").await;
    assert!(location(&resp).contains("err="));
    // Path tricks find nothing.
    let resp = get(&app, "/photos/..%2Ftest.db").await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Deleting the coffee removes its photo files.
    post_form(&app, "/coffees/1/delete", &[]).await;
    assert!(!t.dir.path().join("photos").join(&file).exists());
}

#[tokio::test]
async fn scan_without_key_keeps_the_photo() {
    let t = common::setup().await;
    let app = t.app();
    let resp = post_photo(&app, "/scan", JPEG).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body(resp).await;
    assert!(html.contains(r#"name="photos" value=""#));
    assert!(
        html.contains(r#"name="cover""#),
        "offers the photo as cover"
    );

    // Six photos are too many.
    let resp = post_photos(&app, "/scan", &[JPEG; 6]).await;
    assert!(location(&resp).contains("err="));
}

/// The file names offered in a scan's cover choice.
fn cover_options(html: &str) -> Vec<String> {
    html.split(r#"name="cover" value=""#)
        .skip(1)
        .map(|s| s.split('"').next().unwrap().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn photo_exists(t: &common::TestEnv, name: &str) -> bool {
    t.dir.path().join("photos").join(name).exists()
}

#[tokio::test]
async fn scan_keeps_only_the_chosen_cover() {
    let t = common::setup().await;
    let app = t.app();
    let html = body(post_photos(&app, "/scan", &[JPEG, JPEG, JPEG]).await).await;
    let names = cover_options(&html);
    assert_eq!(names.len(), 3, "{html}");
    let resp = post_form(
        &app,
        "/coffees",
        &[
            ("name", "Kiamabara"),
            ("photos", &names.join(",")),
            ("cover", &names[1]),
        ],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let coffee = db::coffees::get(&t.db, 1).await.unwrap().unwrap();
    assert_eq!(coffee.photo.as_deref(), Some(names[1].as_str()));
    assert!(photo_exists(&t, &names[1]));
    assert!(!photo_exists(&t, &names[0]), "the others are deleted");
    assert!(!photo_exists(&t, &names[2]));

    // Another scan of it, added as a new bag with a new cover.
    let html = body(post_photos(&app, "/scan", &[JPEG, JPEG]).await).await;
    let more = cover_options(&html);
    let resp = post_form(
        &app,
        "/coffees/1/bags",
        &[
            ("name", "ignored"),
            ("roast_date", "2026-12-10"),
            ("photos", &more.join(",")),
            ("cover", &more[0]),
        ],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let coffee = db::coffees::get(&t.db, 1).await.unwrap().unwrap();
    assert_eq!(coffee.photo.as_deref(), Some(more[0].as_str()));
    assert!(!photo_exists(&t, &names[1]), "the old cover is gone");
    assert!(!photo_exists(&t, &more[1]));
    assert_eq!(db::bags::for_coffee(&t.db, 1).await.unwrap().len(), 2);
    assert_eq!(coffee.name, "Kiamabara", "the coffee is not changed");

    // Foreign names in the form are ignored.
    post_form(
        &app,
        "/coffees/1/bags",
        &[("photos", "../test.db"), ("cover", "../test.db")],
    )
    .await;
    let coffee = db::coffees::get(&t.db, 1).await.unwrap().unwrap();
    assert_eq!(coffee.photo.as_deref(), Some(more[0].as_str()));
}

#[tokio::test]
async fn cover_photo_on_the_coffee_page() {
    let t = common::setup().await;
    let app = t.app();
    add_coffee(&app, "Kiamabara", "2", "Washed").await;
    let resp = post_photo(&app, "/coffees/1/photo", JPEG).await;
    assert!(location(&resp).contains("ok="));
    let first = db::coffees::get(&t.db, 1)
        .await
        .unwrap()
        .unwrap()
        .photo
        .unwrap();
    let html = body(get(&app, "/coffees/1").await).await;
    assert!(html.contains(&format!("/photos/{first}")));
    assert!(body(get(&app, "/coffees").await).await.contains(&first));
    assert!(
        body(get(&app, "/").await).await.contains(&first),
        "bag card"
    );

    // Replacing deletes the old file, removing deletes the new one.
    post_photo(&app, "/coffees/1/photo", JPEG).await;
    let second = db::coffees::get(&t.db, 1)
        .await
        .unwrap()
        .unwrap()
        .photo
        .unwrap();
    assert_ne!(first, second);
    assert!(!photo_exists(&t, &first));
    post_form(&app, "/coffees/1/photo/delete", &[]).await;
    assert!(
        db::coffees::get(&t.db, 1)
            .await
            .unwrap()
            .unwrap()
            .photo
            .is_none()
    );
    assert!(!photo_exists(&t, &second));
}

/// Requests the Mistral stand-in received: (path, JSON body).
type Seen = std::sync::Arc<std::sync::Mutex<Vec<(String, serde_json::Value)>>>;

/// Mistral stand-in: `/v1/ocr` answers with a different text per photo,
/// `/v1/chat/completions` with a fixed annotation; both record the request.
async fn fake_mistral() -> (String, Seen) {
    use axum::{Json, Router, routing::post};
    let seen: Seen = Default::default();
    let (s1, s2) = (seen.clone(), seen.clone());
    let app = Router::new()
        .route(
            "/v1/ocr",
            post(move |Json(req): Json<serde_json::Value>| {
                let seen = s1.clone();
                async move {
                    let mut seen = seen.lock().unwrap();
                    seen.push(("ocr".into(), req));
                    let n = seen.len();
                    Json(serde_json::json!({
                        "pages": [{ "index": 0, "markdown": format!("text of photo {n}") }],
                        "model": "mistral-ocr-latest",
                    }))
                }
            }),
        )
        .route(
            "/v1/chat/completions",
            post(move |Json(req): Json<serde_json::Value>| {
                let seen = s2.clone();
                async move {
                    seen.lock().unwrap().push(("chat".into(), req));
                    let answer = serde_json::json!({
                        "name": "Kiamabara AA",
                        "roaster": "Röstwerk",
                        "country": "Kenya",
                        "region": "Nyeri",
                        "producer": null,
                        "variety": "SL28, SL34",
                        "process": "Washed",
                        "altitude_m": 1800,
                        "roast_level": 2,
                        "tasting_notes": "Blackcurrant",
                        "roast_date": "2026-12-01",
                        "recipe_dose_g": 18,
                        "recipe_yield_g": 40,
                        "recipe_time_s": 28,
                        "recipe_temp_c": 93
                    });
                    Json(serde_json::json!({
                        "choices": [{
                            "index": 0,
                            "message": { "role": "assistant", "content": answer.to_string() },
                        }],
                    }))
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}"), seen)
}

#[tokio::test]
async fn scan_with_mistral_prefills_the_form() {
    let mut t = common::setup().await;
    let (url, seen) = fake_mistral().await;
    t.cfg.mistral_api_key = Some(Secret("test-key".into()));
    t.cfg.mistral_base_url = url;
    let app = t.app();

    let html = body(post_photos(&app, "/scan", &[JPEG, JPEG]).await).await;
    assert!(html.contains(r#"value="Kiamabara AA""#), "{html}");
    assert!(html.contains(r#"value="SL28, SL34""#));
    assert!(html.contains(r#"value="2026-12-01""#));
    assert!(html.contains(r#"<option value="2" selected>"#));
    assert!(html.contains("text of photo 1"), "OCR texts are kept");

    let seen = std::mem::take(&mut *seen.lock().unwrap());
    let (ocr, chat): (Vec<_>, Vec<_>) = seen.into_iter().partition(|(p, _)| p == "ocr");
    assert_eq!(ocr.len(), 2, "one OCR request per photo");
    let req = &ocr[0].1;
    assert_eq!(req["model"], "mistral-ocr-latest");
    assert_eq!(req["document"]["type"], "image_url");
    assert!(
        req["document"]["image_url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/jpeg;base64,")
    );

    // One request assigns the fields, with every photo and every text.
    assert_eq!(chat.len(), 1);
    let req = &chat[0].1;
    assert_eq!(req["model"], "mistral-small-latest");
    assert_eq!(req["response_format"]["json_schema"]["strict"], true);
    let parts = req["messages"][1]["content"].as_array().unwrap();
    let images = parts.iter().filter(|p| p["type"] == "image_url").count();
    assert_eq!(images, 2);
    let text: String = parts.iter().filter_map(|p| p["text"].as_str()).collect();
    assert!(text.contains("text of photo 1") && text.contains("text of photo 2"));

    // Saved once, the next scan of the same card offers a new bag instead.
    add_coffee_from_scan(&app).await;
    let html = body(post_photo(&app, "/scan", JPEG).await).await;
    assert!(html.contains(r#"formaction="/coffees/1/bags""#), "{html}");
}

#[tokio::test]
async fn scan_with_the_model_only() {
    let mut t = common::setup().await;
    let (url, seen) = fake_mistral().await;
    t.cfg.mistral_api_key = Some(Secret("test-key".into()));
    t.cfg.mistral_base_url = url;
    let app = t.app();

    let resp = post_form(&app, "/settings/scan-mode", &[("scan_mode", "nonsense")]).await;
    assert!(location(&resp).contains("err="));
    let resp = post_form(&app, "/settings/scan-mode", &[("scan_mode", "model")]).await;
    assert!(location(&resp).contains("ok="));
    let html = body(get(&app, "/settings").await).await;
    assert!(html.contains(r#"value="model" checked"#), "{html}");

    let html = body(post_photos(&app, "/scan", &[JPEG, JPEG]).await).await;
    assert!(html.contains(r#"value="Kiamabara AA""#), "{html}");
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    assert_eq!(seen.len(), 1, "no OCR, one model request");
    let req = &seen[0].1;
    assert_eq!(seen[0].0, "chat");
    let parts = req["messages"][1]["content"].as_array().unwrap();
    assert_eq!(parts.iter().filter(|p| p["type"] == "image_url").count(), 2);
    let text: String = parts.iter().filter_map(|p| p["text"].as_str()).collect();
    assert!(!text.contains("OCR text"), "{text}");
}

async fn add_coffee_from_scan(app: &axum::Router) {
    let resp = post_form(
        app,
        "/coffees",
        &[("name", "Kiamabara AA"), ("roaster", "Röstwerk")],
    )
    .await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
async fn login_is_required_with_password_auth() {
    let mut t = common::setup().await;
    t.cfg.ui_auth = UiAuth::Password;
    let app = t.app();
    let resp = get(&app, "/coffees").await;
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    assert!(location(&resp).starts_with("/setup"));
    let resp = get(&app, "/photos/abcdefghijklmnopqrstuv.jpg").await;
    assert_eq!(
        resp.status(),
        StatusCode::SEE_OTHER,
        "photos need a login too"
    );
    assert_eq!(get(&app, "/healthz").await.status(), StatusCode::OK);
    assert_eq!(get(&app, "/setup").await.status(), StatusCode::OK);
}

#[tokio::test]
async fn cross_site_posts_are_blocked() {
    let t = common::setup().await;
    let app = t.app();
    let resp = app
        .clone()
        .oneshot(
            Request::post("/setups")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "cross-site")
                .body(Body::from("name=x&scale_min=0&scale_max=1&scale_step=1"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

/// Same footer wording as oxwire and easy-rustic (see CLAUDE.md).
#[tokio::test]
async fn footer_follows_language() {
    let t = common::setup().await;
    let app = t.app();
    for (lang, want, other) in [
        ("de", "mit ❤️ und 🤖 programmiert", "coded with"),
        ("en", "coded with ❤️ and 🤖", "programmiert"),
    ] {
        let resp = app
            .clone()
            .oneshot(
                Request::get("/")
                    .header(header::COOKIE, format!("dialin_lang={lang}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let html = body(resp).await;
        let footer = &html[html.find("<footer").expect("footer")..];
        assert!(footer.contains(want), "{lang}: {footer}");
        assert!(!footer.contains(other), "{lang}: {footer}");
    }
}
