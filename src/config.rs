//! Configuration from environment variables (`DIALIN_*`).

use std::{env, net::SocketAddr, path::PathBuf};

use anyhow::{Result, bail};
use url::Url;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub database_url: String,
    /// Public base URL without trailing slash, e.g. `https://dial-in.example.com`.
    pub public_url: Url,
    pub log_json: bool,
    /// Time zone for displaying timestamps in the UI.
    pub timezone: chrono_tz::Tz,
    /// Who protects the web UI.
    pub ui_auth: UiAuth,
    /// Key for the AI API that serves the OCR and the LLM model. Without it,
    /// cards are entered by hand.
    pub llm_api_key: Option<Secret>,
    /// Base URL of that API, without trailing slash (default: Mistral).
    pub llm_base_url: String,
    /// OCR model that reads the text of each photo.
    pub ocr_model: String,
    /// LLM that reads all photos of a scan together and assigns the fields
    /// (needs image input and structured output).
    pub llm_model: String,
    /// Old variable names still in use, `(old, new)`, to warn about once
    /// logging runs.
    pub legacy_env: Vec<(&'static str, &'static str)>,
}

/// A credential that never shows up in `Debug` output or logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// How the web UI is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAuth {
    /// Built-in login with password and session cookie (default).
    Password,
    /// A reverse proxy in front of dial-in handles authentication.
    Proxy,
}

fn var(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn parse_var<T: std::str::FromStr>(name: &str, default: T) -> Result<T>
where
    T::Err: std::fmt::Display,
{
    match var(name) {
        None => Ok(default),
        Some(v) => v
            .parse::<T>()
            .map_err(|e| anyhow::anyhow!("invalid value for {name}: {e}")),
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let bind: SocketAddr = parse_var("DIALIN_BIND", "0.0.0.0:8080".parse().unwrap())?;
        let data_dir = PathBuf::from(var("DIALIN_DATA_DIR").unwrap_or_else(|| "/data".into()));
        let database_url = var("DIALIN_DATABASE_URL")
            .unwrap_or_else(|| format!("sqlite://{}", data_dir.join("dial-in.db").display()));
        let public_url = match var("DIALIN_PUBLIC_URL") {
            Some(u) => Url::parse(u.trim_end_matches('/'))
                .map_err(|e| anyhow::anyhow!("invalid DIALIN_PUBLIC_URL: {e}"))?,
            None => Url::parse(&format!("http://localhost:{}", bind.port()))?,
        };
        let log_json = match var("DIALIN_LOG_FORMAT").as_deref() {
            None | Some("json") => true,
            Some("pretty") => false,
            Some(other) => bail!("invalid DIALIN_LOG_FORMAT {other:?} (json or pretty)"),
        };
        let timezone: chrono_tz::Tz = parse_var("DIALIN_TIMEZONE", chrono_tz::Europe::Berlin)?;
        let ui_auth = match var("DIALIN_UI_AUTH").as_deref() {
            None | Some("password") => UiAuth::Password,
            Some("proxy") => UiAuth::Proxy,
            Some(other) => bail!("invalid DIALIN_UI_AUTH {other:?} (password or proxy)"),
        };
        // Renamed in 0.2.2; the old names still work.
        let mut legacy_env = Vec::new();
        let mut renamed = |new: &'static str, old: &'static str| {
            var(new).or_else(|| {
                let v = var(old);
                if v.is_some() {
                    legacy_env.push((old, new));
                }
                v
            })
        };
        let llm_api_key = renamed("DIALIN_LLM_API_KEY", "DIALIN_MISTRAL_API_KEY").map(Secret);
        let llm_base_url = renamed("DIALIN_LLM_BASE_URL", "DIALIN_MISTRAL_BASE_URL")
            .unwrap_or_else(|| "https://api.mistral.ai".into())
            .trim_end_matches('/')
            .to_string();
        let ocr_model = renamed("DIALIN_OCR_MODEL", "DIALIN_MISTRAL_OCR_MODEL")
            .unwrap_or_else(|| "mistral-ocr-latest".into());
        let llm_model = renamed("DIALIN_LLM_MODEL", "DIALIN_MISTRAL_MODEL")
            .unwrap_or_else(|| "mistral-small-latest".into());
        Ok(Self {
            bind,
            data_dir,
            database_url,
            public_url,
            log_json,
            timezone,
            ui_auth,
            llm_api_key,
            llm_base_url,
            ocr_model,
            llm_model,
            legacy_env,
        })
    }

    /// Configuration for tests: an explicit database, data in `data_dir`,
    /// sign-in left to a (pretend) proxy so pages are reachable directly.
    pub fn for_tests(database_url: String, data_dir: PathBuf) -> Self {
        Self {
            bind: "127.0.0.1:0".parse().unwrap(),
            data_dir,
            database_url,
            public_url: Url::parse("http://localhost:8080").unwrap(),
            log_json: false,
            timezone: chrono_tz::Europe::Berlin,
            ui_auth: UiAuth::Proxy,
            llm_api_key: None,
            llm_base_url: "http://127.0.0.1:9".into(),
            ocr_model: "mistral-ocr-latest".into(),
            llm_model: "mistral-small-latest".into(),
            legacy_env: Vec::new(),
        }
    }

    /// Base URL as string without trailing slash.
    pub fn base(&self) -> String {
        self.public_url.as_str().trim_end_matches('/').to_string()
    }

    /// Cookies get `Secure` when the app is reached over https.
    pub fn secure_cookies(&self) -> bool {
        self.public_url.scheme() == "https"
    }

    /// Where photos of cards and beans are stored.
    pub fn photo_dir(&self) -> PathBuf {
        self.data_dir.join("photos")
    }
}
