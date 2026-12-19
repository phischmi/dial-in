//! Start page: open roasts with their current grind setting.

use askama::Template;
use axum::{
    extract::{Query, State},
    response::Response,
};

use super::{Flash, render};
use crate::{
    app::AppState,
    db::{self, bags::BagWithCoffee},
    error::AppResult,
    web::i18n::{Lang, Tr},
};

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardPage {
    t: &'static Tr,
    lang: Lang,
    title: String,
    nav: &'static str,
    flash: Flash,
    bags: Vec<BagWithCoffee>,
    has_setups: bool,
    ocr: bool,
    today: chrono::NaiveDate,
}

pub async fn page(
    State(s): State<AppState>,
    lang: Lang,
    Query(flash): Query<Flash>,
) -> AppResult<Response> {
    let t = lang.tr();
    render(&DashboardPage {
        t,
        lang,
        title: t.nav_home.into(),
        nav: "home",
        flash,
        bags: db::bags::list(&s.db, true).await?,
        has_setups: !db::setups::list(&s.db, false).await?.is_empty(),
        ocr: s.ocr.configured(),
        today: crate::web::views::today(),
    })
}
