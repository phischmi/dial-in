//! Grind recommendation for a roast (bag) on a setup.
//!
//! Small data, so small and explainable models. Every roast with a grind
//! setting on the setup is one data point: its current (newest) grind,
//! weighted by the roast's rating.
//!
//! 1. A coffee bought before: the grinds of its earlier roasts.
//! 2. Else the k nearest roasts by roast level, process, altitude, origin
//!    and roaster. With enough roasts, a ridge regression (roast level,
//!    altitude, process, roast age) is averaged in.
//!
//! Grind values are only compared within one setup.

use anyhow::Result;
use chrono::NaiveDate;

use crate::db::{self, Db, setups::Setup};

/// Neighbours used for the prediction.
const K: usize = 5;
/// Roasts with a grind needed before the regression is used.
const RIDGE_MIN_BAGS: usize = 12;
const RIDGE_LAMBDA: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Process {
    Washed,
    Natural,
    Honey,
    Other,
    Unknown,
}

impl Process {
    /// Map the free text of a card ("Washed", "gewaschen", "Black Honey",
    /// "Anaerobic Natural" …) to a category.
    pub fn classify(s: &str) -> Process {
        let s = s.to_lowercase();
        if s.trim().is_empty() {
            Process::Unknown
        } else if s.contains("honey") || s.contains("pulped") {
            Process::Honey
        } else if s.contains("anaerob")
            || s.contains("carbonic")
            || s.contains("ferment")
            || s.contains("infus")
        {
            Process::Other
        } else if s.contains("natur") || s.contains("dry") || s.contains("trocken") {
            Process::Natural
        } else if s.contains("wash") || s.contains("wasch") || s.contains("lavado") {
            Process::Washed
        } else {
            Process::Other
        }
    }
}

/// What the model knows about a coffee.
#[derive(Debug, Clone)]
pub struct Features {
    pub coffee_id: i64,
    pub roast_level: Option<f64>,
    pub altitude_m: Option<f64>,
    pub process: Process,
    pub roaster: String,
    pub country: String,
}

impl Features {
    pub fn of(c: &db::coffees::Coffee) -> Self {
        Self {
            coffee_id: c.id,
            roast_level: c.roast_level.map(|v| v as f64),
            altitude_m: c.altitude_m.map(|v| v as f64),
            process: Process::classify(&c.process),
            roaster: c.roaster.trim().to_lowercase(),
            country: c.country.trim().to_lowercase(),
        }
    }
}

/// One roast with its current grind on the setup in question.
#[derive(Debug, Clone)]
pub struct BagData {
    pub bag_id: i64,
    pub label: String,
    pub features: Features,
    pub grind: f64,
    pub rating: Option<i64>,
    /// Days since roasting when the grind was set.
    pub age_days: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// From earlier roasts of the same coffee.
    SameCoffee,
    /// From similar coffees.
    Similar,
}

#[derive(Debug, Clone)]
pub struct Neighbour {
    pub bag_id: i64,
    pub label: String,
    pub grind: f64,
}

#[derive(Debug, Clone)]
pub struct Recommendation {
    /// Snapped to the setup's dial.
    pub grind: f64,
    pub method: Method,
    pub neighbours: Vec<Neighbour>,
    /// Whether the regression contributed.
    pub regression: bool,
    /// Roasts on this setup with a grind.
    pub bags_used: usize,
}

/// How much a roast counts: well-rated roasts were dialled in well.
fn rating_weight(r: Option<i64>) -> f64 {
    match r {
        Some(5) => 3.0,
        Some(4) => 2.0,
        Some(3) => 1.0,
        Some(_) => 0.5,
        None => 1.0,
    }
}

/// Distance between two coffees; 0 = same coffee.
fn distance(a: &Features, b: &Features) -> f64 {
    if a.coffee_id == b.coffee_id {
        return 0.0;
    }
    let mut d = 0.0;
    d += match (a.roast_level, b.roast_level) {
        (Some(x), Some(y)) => (x - y).abs(),
        _ => 0.5,
    };
    d += match (a.process, b.process) {
        (Process::Unknown, _) | (_, Process::Unknown) => 0.5,
        (x, y) if x == y => 0.0,
        _ => 1.0,
    };
    d += match (a.altitude_m, b.altitude_m) {
        (Some(x), Some(y)) => ((x - y).abs() / 500.0).min(2.0),
        _ => 0.5,
    };
    if a.country.is_empty() || a.country != b.country {
        d += 0.3;
    }
    if a.roaster.is_empty() || a.roaster != b.roaster {
        d += 0.3;
    }
    d
}

/// Ridge regression on standardised features (closed form, Gaussian
/// elimination; a handful of features needs nothing more).
#[derive(Debug, Clone)]
pub struct Ridge {
    mean_x: Vec<f64>,
    sd_x: Vec<f64>,
    mean_y: f64,
    beta: Vec<f64>,
}

impl Ridge {
    pub fn fit(xs: &[Vec<f64>], ys: &[f64], lambda: f64) -> Option<Ridge> {
        let n = xs.len();
        let p = xs.first()?.len();
        if n < 2 || ys.len() != n {
            return None;
        }
        let mean_x: Vec<f64> = (0..p)
            .map(|j| xs.iter().map(|r| r[j]).sum::<f64>() / n as f64)
            .collect();
        let sd_x: Vec<f64> = (0..p)
            .map(|j| {
                let v = xs.iter().map(|r| (r[j] - mean_x[j]).powi(2)).sum::<f64>() / n as f64;
                if v > 1e-12 { v.sqrt() } else { 1.0 }
            })
            .collect();
        let mean_y = ys.iter().sum::<f64>() / n as f64;
        let z: Vec<Vec<f64>> = xs
            .iter()
            .map(|r| (0..p).map(|j| (r[j] - mean_x[j]) / sd_x[j]).collect())
            .collect();
        // A = ZᵀZ + λI, b = Zᵀ(y − ȳ)
        let mut a = vec![vec![0.0; p + 1]; p];
        for i in 0..p {
            for j in 0..p {
                a[i][j] = z.iter().map(|r| r[i] * r[j]).sum::<f64>();
            }
            a[i][i] += lambda;
            a[i][p] = z.iter().zip(ys).map(|(r, y)| r[i] * (y - mean_y)).sum();
        }
        let beta = solve(a)?;
        Some(Ridge {
            mean_x,
            sd_x,
            mean_y,
            beta,
        })
    }

    pub fn predict(&self, x: &[f64]) -> f64 {
        self.mean_y
            + x.iter()
                .enumerate()
                .map(|(j, v)| self.beta[j] * (v - self.mean_x[j]) / self.sd_x[j])
                .sum::<f64>()
    }
}

/// Solve an augmented system `[A | b]` with partial pivoting.
fn solve(mut a: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let p = a.len();
    for c in 0..p {
        let piv = (c..p).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[piv][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, piv);
        let pivot = a[c].clone();
        for (r, row) in a.iter_mut().enumerate() {
            if r != c {
                let f = row[c] / pivot[c];
                for (x, pv) in row.iter_mut().zip(&pivot).skip(c) {
                    *x -= f * pv;
                }
            }
        }
    }
    Some((0..p).map(|i| a[i][p] / a[i][i]).collect())
}

/// Feature vector for the regression; missing values are imputed with the
/// given means.
fn ridge_row(f: &Features, age: Option<f64>, means: &[f64; 3]) -> Vec<f64> {
    let one_hot = |p: Process| if f.process == p { 1.0 } else { 0.0 };
    vec![
        f.roast_level.unwrap_or(means[0]),
        f.altitude_m.unwrap_or(means[1]) / 1000.0,
        one_hot(Process::Washed),
        one_hot(Process::Natural),
        one_hot(Process::Honey),
        age.unwrap_or(means[2]),
    ]
}

fn mean(it: impl Iterator<Item = f64>, default: f64) -> f64 {
    let (s, n) = it.fold((0.0, 0.0), |(s, n), v| (s + v, n + 1.0));
    if n > 0.0 { s / n } else { default }
}

/// Recommend a grind on `setup` for a roast of `target` (its features)
/// with roast age `target_age` today. `history` holds every other roast with
/// a grind on this setup.
pub fn recommend(
    setup: &Setup,
    history: &[BagData],
    target: &Features,
    target_age: Option<f64>,
) -> Option<Recommendation> {
    if history.is_empty() {
        return None;
    }

    // 1. Nearest roasts; a coffee bought before only looks at itself.
    let mut near: Vec<(f64, &BagData)> = history
        .iter()
        .map(|b| (distance(target, &b.features), b))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let same = |b: &BagData| b.features.coffee_id == target.coffee_id;
    let same_coffee = near.iter().any(|n| same(n.1));
    if same_coffee {
        near.retain(|n| same(n.1));
    }
    near.truncate(K);
    let (s, ws) = near.iter().fold((0.0, 0.0), |(s, ws), (d, b)| {
        let sim = rating_weight(b.rating) / (0.25 + d).powi(2);
        (s + sim * b.grind, ws + sim)
    });
    let knn = s / ws;

    // 2. Regression, once there is enough data (not for a re-bought coffee:
    // its own history says more).
    let mut grind = knn;
    let mut regression = false;
    if !same_coffee && history.len() >= RIDGE_MIN_BAGS {
        let means = [
            mean(history.iter().filter_map(|b| b.features.roast_level), 3.0),
            mean(history.iter().filter_map(|b| b.features.altitude_m), 1500.0),
            mean(history.iter().filter_map(|b| b.age_days), 14.0),
        ];
        let xs: Vec<Vec<f64>> = history
            .iter()
            .map(|b| ridge_row(&b.features, b.age_days, &means))
            .collect();
        let ys: Vec<f64> = history.iter().map(|b| b.grind).collect();
        if let Some(model) = Ridge::fit(&xs, &ys, RIDGE_LAMBDA) {
            let pred = model.predict(&ridge_row(target, target_age, &means));
            if pred.is_finite() {
                grind = (knn + pred) / 2.0;
                regression = true;
            }
        }
    }

    Some(Recommendation {
        grind: setup.snap(grind),
        method: if same_coffee {
            Method::SameCoffee
        } else {
            Method::Similar
        },
        neighbours: near
            .iter()
            .map(|(_, b)| Neighbour {
                bag_id: b.bag_id,
                label: b.label.clone(),
                grind: setup.snap(b.grind),
            })
            .collect(),
        regression,
        bags_used: history.len(),
    })
}

/// Load the current grinds on `setup` and recommend one for `bag_id`.
pub async fn for_bag(
    db: &Db,
    setup: &Setup,
    bag_id: i64,
    today: NaiveDate,
) -> Result<Option<Recommendation>> {
    let Some(bag) = db::bags::get(db, bag_id).await? else {
        return Ok(None);
    };
    let Some(coffee) = db::coffees::get(db, bag.coffee_id).await? else {
        return Ok(None);
    };
    let target_age = bag.age_on(today).map(|d| d as f64);
    let mut history = Vec::new();
    for g in db::grinds::current_on_setup(db, setup.id).await? {
        if g.bag_id == bag_id {
            continue;
        }
        let Some(b) = db::bags::get(db, g.bag_id).await? else {
            continue;
        };
        let Some(c) = db::coffees::get(db, b.coffee_id).await? else {
            continue;
        };
        history.push(BagData {
            bag_id: b.id,
            label: c.name.clone(),
            features: Features::of(&c),
            grind: g.grind,
            rating: b.rating,
            age_days: g.date().and_then(|d| b.age_on(d)).map(|d| d as f64),
        });
    }
    Ok(recommend(
        setup,
        &history,
        &Features::of(&coffee),
        target_age,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Setup {
        Setup {
            id: 1,
            name: "Niche".into(),
            grinder: String::new(),
            burrs: String::new(),
            scale_min: 0.0,
            scale_max: 50.0,
            scale_step: 0.5,
            notes: String::new(),
            archived: false,
            created_at: 0,
        }
    }

    fn features(id: i64, roast: f64, process: &str, alt: f64) -> Features {
        Features {
            coffee_id: id,
            roast_level: Some(roast),
            altitude_m: Some(alt),
            process: Process::classify(process),
            roaster: "r".into(),
            country: "kenya".into(),
        }
    }

    fn bag(id: i64, f: Features, grind: f64, rating: Option<i64>) -> BagData {
        BagData {
            bag_id: id,
            label: format!("bag {id}"),
            features: f,
            grind,
            rating,
            age_days: Some(10.0),
        }
    }

    #[test]
    fn process_categories() {
        assert_eq!(Process::classify("Washed"), Process::Washed);
        assert_eq!(Process::classify("gewaschen"), Process::Washed);
        assert_eq!(Process::classify("Natural"), Process::Natural);
        assert_eq!(Process::classify("Red Honey"), Process::Honey);
        assert_eq!(Process::classify("Anaerobic Natural"), Process::Other);
        assert_eq!(Process::classify(""), Process::Unknown);
    }

    #[test]
    fn similar_coffee_wins() {
        let light_washed = bag(1, features(1, 1.0, "washed", 2000.0), 8.0, Some(5));
        let dark_natural = bag(2, features(2, 5.0, "natural", 1200.0), 20.0, Some(5));
        let target = features(3, 1.0, "washed", 1950.0);
        let r = recommend(&setup(), &[light_washed, dark_natural], &target, Some(7.0)).unwrap();
        assert_eq!(r.method, Method::Similar);
        assert!(r.grind < 10.0, "{}", r.grind);
        assert_eq!(r.neighbours[0].bag_id, 1);
    }

    #[test]
    fn rebought_coffee_uses_its_history() {
        let old = bag(1, features(7, 2.0, "washed", 1800.0), 12.0, Some(4));
        let older = bag(4, features(7, 2.0, "washed", 1800.0), 14.0, Some(1));
        let other = bag(2, features(8, 2.0, "washed", 1800.0), 20.0, Some(5));
        let target = features(7, 2.0, "washed", 1800.0);
        let r = recommend(&setup(), &[old, older, other], &target, None).unwrap();
        assert_eq!(r.method, Method::SameCoffee);
        assert_eq!(r.neighbours.len(), 2);
        // The well-rated roast counts four times as much: 12.4 → 12.5.
        assert_eq!(r.grind, 12.5);
    }

    #[test]
    fn nothing_known_means_no_recommendation() {
        let target = features(3, 1.0, "washed", 1950.0);
        assert!(recommend(&setup(), &[], &target, None).is_none());
    }

    #[test]
    fn ridge_recovers_a_linear_trend() {
        // grind = 5 + 3·roast
        let xs: Vec<Vec<f64>> = (1..=5).map(|r| vec![r as f64]).collect();
        let ys: Vec<f64> = (1..=5).map(|r| 5.0 + 3.0 * r as f64).collect();
        let m = Ridge::fit(&xs, &ys, 1e-6).unwrap();
        assert!((m.predict(&[4.0]) - 17.0).abs() < 1e-3);
        // Regularisation pulls towards the mean, never past it.
        let m = Ridge::fit(&xs, &ys, 5.0).unwrap();
        let p = m.predict(&[5.0]);
        assert!(p < 20.0 && p > 14.0, "{p}");
    }

    #[test]
    fn regression_kicks_in_with_enough_bags() {
        let history: Vec<BagData> = (0..14)
            .map(|i| {
                let roast = 1.0 + (i % 5) as f64;
                bag(
                    i,
                    features(
                        i,
                        roast,
                        if i % 2 == 0 { "washed" } else { "natural" },
                        1500.0,
                    ),
                    6.0 + 3.0 * roast,
                    Some(5),
                )
            })
            .collect();
        let target = features(99, 3.0, "washed", 1500.0);
        let r = recommend(&setup(), &history, &target, Some(10.0)).unwrap();
        assert!(r.regression);
        assert!((r.grind - 15.0).abs() <= 1.0, "{}", r.grind);
    }
}
