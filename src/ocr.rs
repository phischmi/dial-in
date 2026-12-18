//! Reading a coffee's card with an OCR model and an LLM, in two steps:
//!
//! 1. `POST /v1/ocr` per photo (in parallel): the printed text as markdown.
//!    Skipped in [`ScanMode::ModelOnly`], which is cheaper.
//! 2. One `POST /v1/chat/completions` with all photos and their texts, so an
//!    LLM with image input looks at everything together before it assigns the fields
//!    (which name is the roaster, which the coffee, which date the roast
//!    date). The answer is forced into a JSON schema.
//!
//! The requests follow the Mistral API (the default); another provider needs
//! the same endpoints. The user always reviews the fields in the coffee form before anything is
//! saved.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    config::{Config, Secret},
    db::coffees::CoffeeInput,
    photos::Format,
};

#[derive(Clone)]
pub struct Ocr {
    http: reqwest::Client,
    key: Option<Secret>,
    base_url: String,
    ocr_model: String,
    llm_model: String,
}

/// How photos are read, chosen on the settings page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScanMode {
    /// OCR per photo, then the model with photos and texts. More exact with
    /// small print.
    #[default]
    OcrAndModel,
    /// Only the model, reading the photos itself. Cheaper, no card text.
    ModelOnly,
}

impl ScanMode {
    /// Key in the settings table.
    pub const SETTING: &str = "scan_mode";

    pub fn as_str(self) -> &'static str {
        match self {
            ScanMode::OcrAndModel => "ocr",
            ScanMode::ModelOnly => "model",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ocr" => Some(ScanMode::OcrAndModel),
            "model" => Some(ScanMode::ModelOnly),
            _ => None,
        }
    }

    pub async fn load(db: &crate::db::Db) -> Result<Self> {
        Ok(crate::db::settings::get(db, Self::SETTING)
            .await?
            .and_then(|v| Self::parse(&v))
            .unwrap_or_default())
    }
}

/// What the card yields: the coffee's fields and its roast date.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardScan {
    pub coffee: CoffeeInput,
    /// YYYY-MM-DD, if printed on the card.
    pub roast_date: Option<String>,
}

const PROMPT: &str = "You get photos that a user took of one coffee they bought from a \
roaster: usually the card shipped with it (front and back), the bag, sometimes the roasted \
beans. A photo may come with the text an OCR read from it, which is more exact than your own \
reading for small print. Fill in the fields of the schema for this one coffee.

Look at all photos together first and work out what each piece of text is, then decide:
- roaster: the company that roasted and sells the coffee – its logo, brand, website, address \
or 'roasted by'. It is never the farm, producer, cooperative, washing station or importer, \
even when their name is printed large.
- name: what the roaster calls this coffee, e.g. the farm, lot, region or blend name.
- When photos disagree, prefer the more specific and more legible one. Information that \
appears on several photos is more reliable.
- roast_date: the roasting date only, not a best-before or packing date. Dates like \
05.12.26 are day.month.year.
- roast_level: as stated or shown on the card; if nothing states it but a photo shows the \
roasted beans, judge it from their colour.
- Copy names (coffee, roaster, farm, region, variety) exactly as printed.
- Use null for anything the photos do not state. Do not guess.";

/// Most photos one LLM request takes (Mistral allows 8).
const MAX_IMAGES: usize = 8;

/// The JSON schema of the annotation. Strict mode wants every property
/// required; missing values come back as null.
fn schema() -> Value {
    // Nullable fields as `anyOf`, the form Pydantic and Zod generate.
    fn nullable(ty: &str, desc: &str) -> Value {
        json!({ "anyOf": [{ "type": ty }, { "type": "null" }], "description": desc })
    }
    let s = |d: &str| nullable("string", d);
    let n = |d: &str| nullable("number", d);
    let props = json!({
        "name": s("Name of the coffee as printed, e.g. the farm, lot or blend name."),
        "roaster": s("Name of the roastery."),
        "country": s("Country of origin, in English."),
        "region": s("Region or area within the country."),
        "producer": s("Farm, washing station, cooperative or producer."),
        "variety": s("Coffee varieties/cultivars, comma-separated, e.g. 'SL28, SL34'."),
        "process": s("Processing method, e.g. washed, natural, honey, anaerobic."),
        "altitude_m": n("Growing altitude in metres above sea level. For a range use its middle."),
        "roast_level": nullable(
            "integer",
            "Roast level from 1 (very light) to 5 (dark), only if the card states or shows it.",
        ),
        "tasting_notes": s("Tasting notes / flavour descriptors, comma-separated."),
        "roast_date": s("Roast date as YYYY-MM-DD."),
        "recipe_dose_g": n("Espresso recipe: dose of ground coffee in grams."),
        "recipe_yield_g": n("Espresso recipe: beverage yield in grams."),
        "recipe_time_s": n("Espresso recipe: extraction time in seconds. For a range use its middle."),
        "recipe_temp_c": n("Espresso recipe: brew water temperature in °C."),
    });
    let required: Vec<&String> = props.as_object().unwrap().keys().collect();
    json!({
        "type": "object",
        "title": "CoffeeCard",
        "properties": props,
        "required": required,
        "additionalProperties": false,
    })
}

#[derive(Debug, Deserialize)]
struct OcrResponse {
    #[serde(default)]
    pages: Vec<OcrPage>,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    /// The JSON answer.
    #[serde(default)]
    content: Value,
}

#[derive(Debug, Deserialize)]
struct OcrPage {
    #[serde(default)]
    markdown: String,
}

/// The annotation as the LLM returns it. Lenient: numbers may arrive as
/// strings, unknown fields are ignored.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Annotation {
    name: Option<String>,
    roaster: Option<String>,
    country: Option<String>,
    region: Option<String>,
    producer: Option<String>,
    variety: Option<String>,
    process: Option<String>,
    altitude_m: Option<Value>,
    roast_level: Option<Value>,
    tasting_notes: Option<String>,
    roast_date: Option<String>,
    recipe_dose_g: Option<Value>,
    recipe_yield_g: Option<Value>,
    recipe_time_s: Option<Value>,
    recipe_temp_c: Option<Value>,
}

/// A number, or the first number in a string ("18 g", "1.800–2.000 m" → 1800).
fn number(v: &Option<Value>) -> Option<f64> {
    match v.as_ref()? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let digits: String = s
                .trim()
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
                .collect();
            // "1.800" is a thousands separator, "2,5" a decimal comma.
            let cleaned = if digits.matches('.').count() == 1
                && digits.split('.').nth(1).is_some_and(|d| d.len() == 3)
            {
                digits.replace('.', "")
            } else {
                digits.replace(',', ".")
            };
            cleaned.parse().ok()
        }
        _ => None,
    }
}

fn text(v: Option<String>) -> String {
    v.map(|s| s.trim().to_string())
        .filter(|s| !s.eq_ignore_ascii_case("null"))
        .unwrap_or_default()
}

/// Turn the annotation and page text into form values.
fn to_scan(a: Annotation, card_text: String) -> CardScan {
    let roast_date = a
        .roast_date
        .as_deref()
        .and_then(|d| chrono::NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok())
        .map(|d| d.format("%Y-%m-%d").to_string());
    let coffee = CoffeeInput {
        roaster: text(a.roaster),
        name: text(a.name),
        country: text(a.country),
        region: text(a.region),
        producer: text(a.producer),
        variety: text(a.variety),
        process: text(a.process),
        altitude_m: number(&a.altitude_m).map(|v| v.round() as i64),
        roast_level: number(&a.roast_level).map(|v| v.round() as i64),
        tasting_notes: text(a.tasting_notes),
        recipe_dose_g: number(&a.recipe_dose_g),
        recipe_yield_g: number(&a.recipe_yield_g),
        recipe_time_s: number(&a.recipe_time_s),
        recipe_temp_c: number(&a.recipe_temp_c),
        card_text,
        notes: String::new(),
    }
    .normalized();
    CardScan { coffee, roast_date }
}

impl Ocr {
    pub fn new(cfg: &Config) -> Result<Self> {
        crate::util::init_crypto();
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .user_agent(concat!("dial-in/", env!("CARGO_PKG_VERSION")))
                .build()?,
            key: cfg.llm_api_key.clone(),
            base_url: cfg.llm_base_url.clone(),
            ocr_model: cfg.ocr_model.clone(),
            llm_model: cfg.llm_model.clone(),
        })
    }

    pub fn configured(&self) -> bool {
        self.key.is_some()
    }

    /// Read the photos of one coffee: the text of each (unless `mode` says
    /// model only), then all of them together into the form's fields.
    pub async fn scan(&self, images: &[Vec<u8>], mode: ScanMode) -> Result<CardScan> {
        let images = &images[..images.len().min(MAX_IMAGES)];
        if mode == ScanMode::ModelOnly {
            let annotation = self.assign(images, None).await?;
            return Ok(to_scan(annotation, String::new()));
        }
        let mut jobs = tokio::task::JoinSet::new();
        for (i, img) in images.iter().enumerate() {
            let (ocr, img) = (self.clone(), img.clone());
            jobs.spawn(async move { (i, ocr.read_text(&img).await) });
        }
        // A photo the OCR fails on still goes to the model, without text.
        let mut texts = vec![String::new(); images.len()];
        while let Some(joined) = jobs.join_next().await {
            match joined.context("OCR task failed")? {
                (i, Ok(t)) => texts[i] = t,
                (i, Err(e)) => {
                    tracing::warn!(photo = i + 1, error = ?e, "OCR failed for one photo")
                }
            }
        }
        let annotation = self.assign(images, Some(&texts)).await?;
        Ok(to_scan(annotation, card_text(&texts)))
    }

    /// Step 1: the printed text of one photo, as markdown.
    async fn read_text(&self, image: &[u8]) -> Result<String> {
        let body = json!({
            "model": self.ocr_model,
            "document": { "type": "image_url", "image_url": data_url(image)? },
        });
        let r: OcrResponse = self.post("/v1/ocr", &body).await?;
        Ok(r.pages
            .iter()
            .map(|p| p.markdown.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n"))
    }

    /// Step 2: all photos and their texts in one request; the model assigns
    /// the fields looking at everything at once.
    /// Without `texts` (model only) the model reads the photos itself.
    async fn assign(&self, images: &[Vec<u8>], texts: Option<&[String]>) -> Result<Annotation> {
        let mut content = vec![json!({
            "type": "text",
            "text": format!("{} photo(s) of the same coffee follow.", images.len()),
        })];
        for (i, img) in images.iter().enumerate() {
            let n = i + 1;
            let label = match texts.map(|t| t[i].as_str()) {
                None => format!("Photo {n}."),
                Some("") => format!("Photo {n}. OCR text: (no text recognised)"),
                Some(text) => format!("Photo {n}. OCR text:\n{text}"),
            };
            content.push(json!({ "type": "text", "text": label }));
            content.push(json!({ "type": "image_url", "image_url": data_url(img)? }));
        }
        let body = json!({
            "model": self.llm_model,
            "temperature": 0,
            "messages": [
                { "role": "system", "content": PROMPT },
                { "role": "user", "content": content },
            ],
            "response_format": {
                "type": "json_schema",
                "json_schema": { "name": "coffee_card", "strict": true, "schema": schema() },
            },
        });
        let r: ChatResponse = self.post("/v1/chat/completions", &body).await?;
        let content = r
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .context("empty answer from the model")?;
        // The answer is a JSON string; some proxies hand it back parsed.
        let parsed = match content {
            Value::String(s) => serde_json::from_str(&s),
            other => serde_json::from_value(other),
        };
        parsed.context("the model's answer does not match the schema")
    }

    async fn post<T: serde::de::DeserializeOwned>(&self, path: &str, body: &Value) -> Result<T> {
        let Some(key) = &self.key else {
            bail!("no API key configured (DIALIN_LLM_API_KEY)");
        };
        let resp = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(&key.0)
            .json(body)
            .send()
            .await
            .context("AI API not reachable")?;
        let status = resp.status();
        if !status.is_success() {
            let detail: String = resp
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect();
            bail!("{path} answered HTTP {status}: {detail}");
        }
        resp.json()
            .await
            .with_context(|| format!("unexpected answer from {path}"))
    }
}

fn data_url(image: &[u8]) -> Result<String> {
    let fmt = Format::sniff(image).context("not a JPEG, PNG or WebP image")?;
    Ok(format!(
        "data:{};base64,{}",
        fmt.mime(),
        STANDARD.encode(image)
    ))
}

/// The texts of all photos, kept with the coffee for reference.
fn card_text(texts: &[String]) -> String {
    let parts: Vec<&str> = texts
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    parts.join("\n\n---\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_requires_every_field() {
        let s = schema();
        let props = s["properties"].as_object().unwrap().len();
        assert_eq!(s["required"].as_array().unwrap().len(), props);
        assert_eq!(s["additionalProperties"], false);
    }

    #[test]
    fn numbers_from_text() {
        assert_eq!(number(&Some(json!(18))), Some(18.0));
        assert_eq!(number(&Some(json!("18 g"))), Some(18.0));
        assert_eq!(number(&Some(json!("ca. 1.850 m"))), Some(1850.0));
        assert_eq!(number(&Some(json!("2,5"))), Some(2.5));
        assert_eq!(number(&Some(json!("27.5s"))), Some(27.5));
        assert_eq!(number(&Some(json!("n/a"))), None);
        assert_eq!(number(&None), None);
    }

    #[test]
    fn annotation_to_form() {
        let a: Annotation = serde_json::from_value(json!({
            "name": "Kiamabara AA",
            "roaster": "Röstwerk",
            "country": "Kenya",
            "region": "Nyeri",
            "producer": null,
            "variety": "SL28, SL34",
            "process": "washed",
            "altitude_m": "1.800 m",
            "roast_level": 2,
            "tasting_notes": "blackcurrant, grapefruit",
            "roast_date": "2026-12-01",
            "recipe_dose_g": 18,
            "recipe_yield_g": "40 g",
            "recipe_time_s": 28,
            "recipe_temp_c": 93.5,
            "something_else": true
        }))
        .unwrap();
        let s = to_scan(a, "# Kiamabara".into());
        assert_eq!(s.coffee.name, "Kiamabara AA");
        assert_eq!(s.coffee.producer, "");
        assert_eq!(s.coffee.altitude_m, Some(1800));
        assert_eq!(s.coffee.roast_level, Some(2));
        assert_eq!(s.coffee.recipe_yield_g, Some(40.0));
        assert_eq!(s.coffee.card_text, "# Kiamabara");
        assert_eq!(s.roast_date.as_deref(), Some("2026-12-01"));
    }

    #[test]
    fn card_text_joins_the_photos() {
        let texts = ["# Front".to_string(), " ".into(), "Back\n".into()];
        assert_eq!(card_text(&texts), "# Front\n\n---\n\nBack");
    }

    #[test]
    fn prompt_and_schema_agree() {
        for field in ["roaster", "name", "roast_date", "roast_level"] {
            assert!(PROMPT.contains(field), "{field}");
            assert!(schema()["properties"].get(field).is_some(), "{field}");
        }
    }
}
