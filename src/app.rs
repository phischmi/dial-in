//! Shared application state.

use std::sync::Arc;

use crate::{auth::LoginGuard, config::Config, db::Db, ocr::Ocr, photos::Photos};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub cfg: Arc<Config>,
    pub login: Arc<LoginGuard>,
    /// Card reading with OCR model and LLM (inactive without a key).
    pub ocr: Ocr,
    pub photos: Photos,
}

impl AppState {
    pub fn new(db: Db, cfg: Arc<Config>) -> anyhow::Result<Self> {
        Ok(Self {
            ocr: Ocr::new(&cfg)?,
            photos: Photos::new(cfg.photo_dir()),
            login: Arc::default(),
            db,
            cfg,
        })
    }
}
