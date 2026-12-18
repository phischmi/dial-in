//! Card OCR through Mistral: `POST /v1/ocr` with a document annotation in a
//! JSON schema, so the card's fields come back structured. The user always
//! reviews them in the coffee form before anything is saved.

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
    model: String,
}

/// What the card yields: the coffee's fields and its roast date.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardScan {
    pub coffee: CoffeeInput,
    /// YYYY-MM-DD, if printed on the card.
    pub roast_date: Option<String>,
}

const PROMPT: &str = "This is a photo of a card that a coffee roaster ships with a bag of \
coffee. Extract the fields of the schema. Copy names (coffee, roaster, farm, region, variety) \
exactly as printed. Use null for anything the card does not state; do not guess.";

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
    /// A JSON string with the annotation.
    document_annotation: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OcrPage {
    #[serde(default)]
    markdown: String,
}

/// The annotation as Mistral returns it. Lenient: numbers may arrive as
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

impl CardScan {
    /// Combine the scans of several photos of one coffee (front and back of
    /// the card, the bag): each field from the first photo that has it, the
    /// texts of all photos one after another.
    pub fn merge(scans: Vec<CardScan>) -> CardScan {
        fn text(out: &mut String, v: String) {
            if out.is_empty() {
                *out = v;
            }
        }
        fn opt<T>(out: &mut Option<T>, v: Option<T>) {
            if out.is_none() {
                *out = v;
            }
        }
        let mut m = CardScan::default();
        let mut texts = Vec::new();
        for s in scans {
            let (o, c) = (&mut m.coffee, s.coffee);
            text(&mut o.roaster, c.roaster);
            text(&mut o.name, c.name);
            text(&mut o.country, c.country);
            text(&mut o.region, c.region);
            text(&mut o.producer, c.producer);
            text(&mut o.variety, c.variety);
            text(&mut o.process, c.process);
            opt(&mut o.altitude_m, c.altitude_m);
            opt(&mut o.roast_level, c.roast_level);
            text(&mut o.tasting_notes, c.tasting_notes);
            opt(&mut o.recipe_dose_g, c.recipe_dose_g);
            opt(&mut o.recipe_yield_g, c.recipe_yield_g);
            opt(&mut o.recipe_time_s, c.recipe_time_s);
            opt(&mut o.recipe_temp_c, c.recipe_temp_c);
            opt(&mut m.roast_date, s.roast_date);
            if !c.card_text.is_empty() {
                texts.push(c.card_text);
            }
        }
        m.coffee.card_text = texts.join("\n\n---\n\n");
        m
    }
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
                .timeout(Duration::from_secs(90))
                .user_agent(concat!("dial-in/", env!("CARGO_PKG_VERSION")))
                .build()?,
            key: cfg.mistral_api_key.clone(),
            base_url: cfg.mistral_base_url.clone(),
            model: cfg.mistral_ocr_model.clone(),
        })
    }

    pub fn configured(&self) -> bool {
        self.key.is_some()
    }

    /// Read several photos of one coffee at once and merge what they show.
    /// Photos that fail are skipped; an error only if none could be read.
    pub async fn scan_all(&self, images: &[Vec<u8>]) -> Result<CardScan> {
        let mut jobs = tokio::task::JoinSet::new();
        for (i, img) in images.iter().enumerate() {
            let (ocr, img) = (self.clone(), img.clone());
            jobs.spawn(async move { (i, ocr.scan(&img).await) });
        }
        let mut done = Vec::with_capacity(images.len());
        let mut first_err = None;
        while let Some(joined) = jobs.join_next().await {
            match joined.context("OCR task failed")? {
                (i, Ok(scan)) => done.push((i, scan)),
                (i, Err(e)) => {
                    tracing::warn!(photo = i + 1, error = ?e, "card OCR failed for one photo");
                    first_err.get_or_insert(e);
                }
            }
        }
        if done.is_empty() {
            return Err(first_err.unwrap_or_else(|| anyhow::anyhow!("no photo to read")));
        }
        // Keep the order the photos were taken in.
        done.sort_by_key(|(i, _)| *i);
        Ok(CardScan::merge(done.into_iter().map(|(_, s)| s).collect()))
    }

    /// Read one photo.
    pub async fn scan(&self, image: &[u8]) -> Result<CardScan> {
        let Some(key) = &self.key else {
            bail!("no Mistral API key configured");
        };
        let fmt = Format::sniff(image).context("not a JPEG, PNG or WebP image")?;
        let body = json!({
            "model": self.model,
            "document": {
                "type": "image_url",
                "image_url": format!("data:{};base64,{}", fmt.mime(), STANDARD.encode(image)),
            },
            "document_annotation_format": {
                "type": "json_schema",
                "json_schema": { "name": "coffee_card", "strict": true, "schema": schema() },
            },
            "document_annotation_prompt": PROMPT,
        });
        let resp = self
            .http
            .post(format!("{}/v1/ocr", self.base_url))
            .bearer_auth(&key.0)
            .json(&body)
            .send()
            .await
            .context("Mistral OCR not reachable")?;
        let status = resp.status();
        if !status.is_success() {
            let detail: String = resp
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect();
            bail!("Mistral OCR answered HTTP {status}: {detail}");
        }
        let r: OcrResponse = resp.json().await.context("unexpected OCR response")?;
        let card_text = r
            .pages
            .iter()
            .map(|p| p.markdown.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let annotation = match r.document_annotation.as_deref() {
            Some(s) if !s.trim().is_empty() => serde_json::from_str(s).unwrap_or_else(|e| {
                tracing::warn!(error = %e, "OCR annotation is not valid JSON");
                Annotation::default()
            }),
            _ => Annotation::default(),
        };
        Ok(to_scan(annotation, card_text))
    }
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
    fn merge_takes_each_field_from_the_first_photo_that_has_it() {
        let front = CardScan {
            coffee: CoffeeInput {
                name: "Kiamabara AA".into(),
                country: "Kenya".into(),
                card_text: "# Kiamabara AA".into(),
                ..Default::default()
            },
            roast_date: None,
        };
        let back = CardScan {
            coffee: CoffeeInput {
                name: "Kiamabara".into(),
                variety: "SL28".into(),
                recipe_dose_g: Some(18.0),
                card_text: "Brew: 18 g".into(),
                ..Default::default()
            },
            roast_date: Some("2026-12-01".into()),
        };
        let m = CardScan::merge(vec![front, back]);
        assert_eq!(m.coffee.name, "Kiamabara AA");
        assert_eq!(m.coffee.country, "Kenya");
        assert_eq!(m.coffee.variety, "SL28");
        assert_eq!(m.coffee.recipe_dose_g, Some(18.0));
        assert_eq!(m.roast_date.as_deref(), Some("2026-12-01"));
        assert_eq!(m.coffee.card_text, "# Kiamabara AA\n\n---\n\nBrew: 18 g");
    }
}
