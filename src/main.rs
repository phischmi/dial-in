use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use dial_in::{app::AppState, config::Config, db, web};
use tracing::info;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

fn init_logging(json: bool) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,tower_http=info,sqlx=warn"));
    let registry = tracing_subscriber::registry().with(filter);
    if json {
        registry
            .with(
                fmt::layer()
                    .json()
                    .flatten_event(true)
                    .with_current_span(false),
            )
            .init();
    } else {
        registry.with(fmt::layer().compact()).init();
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    dial_in::util::init_crypto();
    match std::env::args().nth(1).as_deref() {
        None | Some("serve") => serve().await,
        Some("healthcheck") => healthcheck().await,
        Some("reset-password") => reset_password().await,
        Some("--version" | "-V" | "version") => {
            println!("dial-in {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(other) => {
            eprintln!(
                "unknown command {other:?}. Usage: dial-in [serve|healthcheck|reset-password|version]"
            );
            std::process::exit(2);
        }
    }
}

/// Forget the web UI password and sign out every browser. The next visit
/// leads to `/setup`; the setup code appears in the server log.
async fn reset_password() -> Result<()> {
    let cfg = Config::from_env()?;
    let db = db::connect(&cfg.database_url).await?;
    dial_in::auth::reset(&db).await?;
    println!(
        "Password removed and all browsers signed out.\n\
         Open {}/setup – the setup code is in the log: docker compose logs dial-in | grep setup",
        cfg.base()
    );
    Ok(())
}

/// Used as Docker HEALTHCHECK (the runtime image has no curl).
async fn healthcheck() -> Result<()> {
    let port = std::env::var("DIALIN_BIND")
        .ok()
        .and_then(|b| b.rsplit(':').next().map(str::to_string))
        .unwrap_or_else(|| "8080".into());
    let resp = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()?
        .get(format!("http://127.0.0.1:{port}/healthz"))
        .send()
        .await
        .context("health endpoint not reachable")?;
    if resp.status().is_success() {
        Ok(())
    } else {
        anyhow::bail!("unhealthy: HTTP {}", resp.status())
    }
}

async fn serve() -> Result<()> {
    let cfg = Arc::new(Config::from_env()?);
    init_logging(cfg.log_json);
    info!(version = env!("CARGO_PKG_VERSION"), public_url = %cfg.base(), "starting dial-in");

    if !cfg.database_url.contains(":memory:") {
        std::fs::create_dir_all(&cfg.data_dir).ok();
    }
    for (old, new) in &cfg.legacy_env {
        tracing::warn!("{old} is deprecated, please rename it to {new}");
    }
    web::views::set_timezone(cfg.timezone);
    let db = db::connect(&cfg.database_url).await?;
    let state = AppState::new(db, cfg.clone())?;
    state.photos.ensure_dir().await?;
    if cfg.ui_auth == dial_in::config::UiAuth::Password
        && !dial_in::auth::password_is_set(&state.db).await?
    {
        state.login.setup_code(&cfg.base());
    }
    if state.ocr.configured() {
        info!(ocr_model = %cfg.ocr_model, llm_model = %cfg.llm_model, "API key found – card reading available");
    } else {
        info!("no DIALIN_LLM_API_KEY – cards are entered by hand");
    }

    tokio::spawn(sweep_photos(state.clone()));

    let app = web::router(state);
    let listener = tokio::net::TcpListener::bind(cfg.bind)
        .await
        .with_context(|| format!("binding {}", cfg.bind))?;
    info!(addr = %cfg.bind, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    info!("bye");
    Ok(())
}

/// Every few hours, delete photo files nothing refers to any more (scans
/// that were never saved).
async fn sweep_photos(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(6 * 3600));
    loop {
        tick.tick().await;
        let result = async {
            let keep = db::photo_names(&state.db).await?;
            state
                .photos
                .sweep(&keep, dial_in::photos::SWEEP_GRACE)
                .await
        }
        .await;
        match result {
            Ok(0) => {}
            Ok(n) => info!(count = n, "removed unused photos"),
            Err(e) => tracing::warn!(error = ?e, "photo cleanup failed"),
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    info!("shutting down");
}
