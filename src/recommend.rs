//! Grind recommendation for a bag on a setup.
//!
//! Small data, so small and explainable models:
//!
//! 1. **Sensitivity** of the setup: seconds of extraction time per grind
//!    unit, from bags that were pulled at several grind settings (pooled
//!    within-bag regression of time on grind).
//! 2. **Ideal grind per bag**: shots rated 4–5 count as they are; other
//!    shots with a time are corrected towards the target time with the
//!    sensitivity. Later shots of a bag weigh more (dialling in converges).
//! 3. **Prediction** for a bag: its own ideal if it already has shots,
//!    else the k nearest bags by roast level, process, altitude, origin and
//!    roaster. With enough bags, a ridge regression (roast level, altitude,
//!    process, roast age) is averaged in.
//!
//! Grind values are only compared within one setup.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::NaiveDate;

use crate::db::{self, Db, setups::Setup};

/// Extraction time aimed at when the card gives none.
pub const DEFAULT_TARGET_TIME_S: f64 = 28.0;
/// Neighbours used for the prediction.
const K: usize = 5;
/// Bags with an ideal grind needed before the regression is used.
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
    pub target_time_s: f64,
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
            target_time_s: c
                .recipe_time_s
                .filter(|t| *t > 5.0)
                .unwrap_or(DEFAULT_TARGET_TIME_S),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShotPoint {
    pub grind: f64,
    pub time_s: Option<f64>,
    pub rating: Option<i64>,
    /// Days since roasting when the shot was pulled.
    pub age_days: Option<f64>,
}

/// One bag with its shots on the setup in question, oldest first.
#[derive(Debug, Clone)]
pub struct BagData {
    pub bag_id: i64,
    pub label: String,
    pub features: Features,
    pub shots: Vec<ShotPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// From this bag's own shots.
    ThisBag,
    /// From earlier bags of the same coffee.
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
    /// Seconds of extraction time per grind unit, if known.
    pub sensitivity: Option<f64>,
    /// Whether the regression contributed.
    pub regression: bool,
    /// Bags on this setup with a usable ideal grind.
    pub bags_used: usize,
}

/// Pooled within-bag slope of time over grind (s per unit).
pub fn sensitivity(bags: &[BagData]) -> Option<f64> {
    let (mut sxy, mut sxx, mut n) = (0.0, 0.0, 0usize);
    for b in bags {
        let pts: Vec<(f64, f64)> = b
            .shots
            .iter()
            .filter_map(|s| s.time_s.map(|t| (s.grind, t)))
            .collect();
        if pts.len() < 2 {
            continue;
        }
        let gm = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
        let tm = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
        for (g, t) in &pts {
            sxy += (g - gm) * (t - tm);
            sxx += (g - gm) * (g - gm);
        }
        n += pts.len();
    }
    if n < 3 || sxx < 1e-9 {
        return None;
    }
    let slope = sxy / sxx;
    (slope.abs() > 1e-6).then_some(slope)
}

fn rating_weight(r: Option<i64>) -> f64 {
    match r {
        Some(5) => 3.0,
        Some(4) => 2.0,
        Some(3) => 1.0,
        Some(_) => 0.5,
        None => 1.0,
    }
}

/// Best guess for one shot: where the ideal grind for this bag lies.
fn shot_estimate(s: &ShotPoint, target_time: f64, slope: Option<f64>) -> Option<f64> {
    if s.rating.is_some_and(|r| r >= 4) {
        return Some(s.grind);
    }
    match (s.time_s, slope) {
        // Too fast with a positive slope → finer (lower) etc.
        (Some(t), Some(k)) => Some(s.grind + (target_time - t) / k),
        // No way to tell the direction: only an unrated shot says something.
        _ if s.rating.is_none() => Some(s.grind),
        _ => None,
    }
}

/// Ideal grind of a bag, its weight (confidence) and the mean roast age of
/// the shots behind it.
pub fn bag_ideal(b: &BagData, slope: Option<f64>) -> Option<(f64, f64, Option<f64>)> {
    let n = b.shots.len();
    let (mut sum, mut wsum, mut ages, mut age_n) = (0.0, 0.0, 0.0, 0.0);
    for (i, s) in b.shots.iter().enumerate() {
        let Some(e) = shot_estimate(s, b.features.target_time_s, slope) else {
            continue;
        };
        let w = rating_weight(s.rating) * (1.0 + i as f64 / n as f64);
        sum += w * e;
        wsum += w;
        if let Some(a) = s.age_days {
            ages += a;
            age_n += 1.0;
        }
    }
    (wsum > 0.0).then(|| (sum / wsum, wsum, (age_n > 0.0).then(|| ages / age_n)))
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

/// Recommend a grind for `target` on `setup`. `history` holds every bag with
/// shots on this setup (it may include the target). `target_age` is the
/// roast age today.
pub fn recommend(
    setup: &Setup,
    history: &[BagData],
    target: &BagData,
    target_age: Option<f64>,
) -> Option<Recommendation> {
    let slope = sensitivity(history);
    let ideals: Vec<(&BagData, f64, f64, Option<f64>)> = history
        .iter()
        .filter_map(|b| bag_ideal(b, slope).map(|(g, w, a)| (b, g, w, a)))
        .collect();
    let bags_used = ideals.len();

    // 1. The bag has its own shots on this setup: follow them.
    if let Some(own) = history.iter().find(|b| b.bag_id == target.bag_id)
        && let Some(last) = own.shots.last()
    {
        let grind = match shot_estimate(last, own.features.target_time_s, slope) {
            Some(g) => g,
            None => bag_ideal(own, slope).map(|x| x.0).unwrap_or(last.grind),
        };
        return Some(Recommendation {
            grind: setup.snap(grind),
            method: Method::ThisBag,
            neighbours: vec![],
            sensitivity: slope,
            regression: false,
            bags_used,
        });
    }
    if ideals.is_empty() {
        return None;
    }

    // 2. Nearest bags.
    let mut near: Vec<(f64, &BagData, f64, f64)> = ideals
        .iter()
        .map(|(b, g, w, _)| (distance(&target.features, &b.features), *b, *g, *w))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(K);
    let same = |b: &BagData| b.features.coffee_id == target.features.coffee_id;
    let same_coffee = near.iter().any(|n| same(n.1));
    if same_coffee {
        near.retain(|n| same(n.1));
    }
    let (s, ws) = near.iter().fold((0.0, 0.0), |(s, ws), (d, _, g, w)| {
        let sim = w / (0.25 + d).powi(2);
        (s + sim * g, ws + sim)
    });
    let knn = s / ws;

    // 3. Regression, once there is enough data (not for a re-bought coffee:
    // its own history says more).
    let mut grind = knn;
    let mut regression = false;
    if !same_coffee && ideals.len() >= RIDGE_MIN_BAGS {
        let means = [
            mean(ideals.iter().filter_map(|i| i.0.features.roast_level), 3.0),
            mean(
                ideals.iter().filter_map(|i| i.0.features.altitude_m),
                1500.0,
            ),
            mean(ideals.iter().filter_map(|i| i.3), 14.0),
        ];
        let xs: Vec<Vec<f64>> = ideals
            .iter()
            .map(|(b, _, _, a)| ridge_row(&b.features, *a, &means))
            .collect();
        let ys: Vec<f64> = ideals.iter().map(|i| i.1).collect();
        if let Some(model) = Ridge::fit(&xs, &ys, RIDGE_LAMBDA) {
            let pred = model.predict(&ridge_row(&target.features, target_age, &means));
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
            .map(|(_, b, g, _)| Neighbour {
                bag_id: b.bag_id,
                label: b.label.clone(),
                grind: setup.snap(*g),
            })
            .collect(),
        sensitivity: slope,
        regression,
        bags_used,
    })
}

/// Load the history of `setup` and recommend a grind for `bag_id`.
pub async fn for_bag(
    db: &Db,
    setup: &Setup,
    bag_id: i64,
    today: NaiveDate,
) -> Result<Option<Recommendation>> {
    let Some(target) = load_bag(db, bag_id, vec![]).await? else {
        return Ok(None);
    };
    let target_bag = db::bags::get(db, bag_id).await?;
    let target_age = target_bag.and_then(|b| b.age_on(today)).map(|d| d as f64);

    let mut by_bag: BTreeMap<i64, Vec<db::shots::Shot>> = BTreeMap::new();
    for s in db::shots::for_setup(db, setup.id).await? {
        by_bag.entry(s.bag_id).or_default().push(s);
    }
    let mut history = Vec::with_capacity(by_bag.len());
    for (id, shots) in by_bag {
        if let Some(b) = load_bag(db, id, shots).await? {
            history.push(b);
        }
    }
    Ok(recommend(setup, &history, &target, target_age))
}

async fn load_bag(db: &Db, bag_id: i64, shots: Vec<db::shots::Shot>) -> Result<Option<BagData>> {
    let Some(bag) = db::bags::get(db, bag_id).await? else {
        return Ok(None);
    };
    let Some(coffee) = db::coffees::get(db, bag.coffee_id).await? else {
        return Ok(None);
    };
    let roast = bag.roast_day();
    let tz = crate::web::views::tz();
    let points = shots
        .iter()
        .map(|s| ShotPoint {
            grind: s.grind,
            time_s: s.time_s,
            rating: s.rating,
            age_days: roast.and_then(|r| {
                chrono::DateTime::from_timestamp(s.created_at, 0)
                    .map(|t| (t.with_timezone(&tz).date_naive() - r).num_days() as f64)
            }),
        })
        .collect();
    let label = coffee.name.clone();
    Ok(Some(BagData {
        bag_id,
        label,
        features: Features::of(&coffee),
        shots: points,
    }))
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
            target_time_s: 28.0,
        }
    }

    fn shot(grind: f64, time: f64, rating: Option<i64>) -> ShotPoint {
        ShotPoint {
            grind,
            time_s: Some(time),
            rating,
            age_days: Some(10.0),
        }
    }

    fn bag(id: i64, f: Features, shots: Vec<ShotPoint>) -> BagData {
        BagData {
            bag_id: id,
            label: format!("bag {id}"),
            features: f,
            shots,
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
    fn sensitivity_from_dialling_in() {
        // Coarser by 1 → 4 s faster, in two bags.
        let b1 = bag(
            1,
            features(1, 2.0, "washed", 1800.0),
            vec![shot(10.0, 32.0, None), shot(11.0, 28.0, None)],
        );
        let b2 = bag(
            2,
            features(2, 3.0, "natural", 1500.0),
            vec![shot(14.0, 30.0, None), shot(15.0, 26.0, None)],
        );
        let k = sensitivity(&[b1, b2]).unwrap();
        assert!((k + 4.0).abs() < 1e-9, "{k}");
        assert_eq!(sensitivity(&[]), None);
    }

    #[test]
    fn slow_shot_is_corrected_coarser() {
        // −4 s per unit: 36 s at 10 is 8 s too slow → 2 units coarser.
        let s = shot(10.0, 36.0, Some(2));
        assert_eq!(shot_estimate(&s, 28.0, Some(-4.0)), Some(12.0));
        // A good shot stays where it is.
        assert_eq!(
            shot_estimate(&shot(10.0, 36.0, Some(5)), 28.0, Some(-4.0)),
            Some(10.0)
        );
        // A bad shot without a slope says nothing.
        assert_eq!(shot_estimate(&shot(10.0, 36.0, Some(2)), 28.0, None), None);
    }

    #[test]
    fn this_bag_follows_its_last_shot() {
        let b = bag(
            1,
            features(1, 2.0, "washed", 1800.0),
            vec![shot(10.0, 32.0, Some(3)), shot(11.0, 28.0, Some(5))],
        );
        let r = recommend(&setup(), std::slice::from_ref(&b), &b, Some(12.0)).unwrap();
        assert_eq!(r.method, Method::ThisBag);
        assert_eq!(r.grind, 11.0);
    }

    #[test]
    fn similar_coffee_wins() {
        let light_washed = bag(
            1,
            features(1, 1.0, "washed", 2000.0),
            vec![shot(8.0, 28.0, Some(5))],
        );
        let dark_natural = bag(
            2,
            features(2, 5.0, "natural", 1200.0),
            vec![shot(20.0, 28.0, Some(5))],
        );
        let target = bag(3, features(3, 1.0, "washed", 1950.0), vec![]);
        let r = recommend(&setup(), &[light_washed, dark_natural], &target, Some(7.0)).unwrap();
        assert_eq!(r.method, Method::Similar);
        assert!(r.grind < 10.0, "{}", r.grind);
        assert_eq!(r.neighbours[0].bag_id, 1);
    }

    #[test]
    fn rebought_coffee_uses_its_history() {
        let old = bag(
            1,
            features(7, 2.0, "washed", 1800.0),
            vec![shot(12.0, 28.0, Some(5))],
        );
        let other = bag(
            2,
            features(8, 2.0, "washed", 1800.0),
            vec![shot(20.0, 28.0, Some(5))],
        );
        let target = bag(3, features(7, 2.0, "washed", 1800.0), vec![]);
        let r = recommend(&setup(), &[old, other], &target, None).unwrap();
        assert_eq!(r.method, Method::SameCoffee);
        assert_eq!(r.grind, 12.0);
        assert_eq!(r.neighbours.len(), 1);
    }

    #[test]
    fn nothing_known_means_no_recommendation() {
        let target = bag(3, features(3, 1.0, "washed", 1950.0), vec![]);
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
                    vec![shot(6.0 + 3.0 * roast, 28.0, Some(5))],
                )
            })
            .collect();
        let target = bag(99, features(99, 3.0, "washed", 1500.0), vec![]);
        let r = recommend(&setup(), &history, &target, Some(10.0)).unwrap();
        assert!(r.regression);
        assert!((r.grind - 15.0).abs() <= 1.0, "{}", r.grind);
    }
}
