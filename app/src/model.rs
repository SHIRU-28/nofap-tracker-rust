//! Data model, civil-date math and statistics.
//!
//! The on-disk marks format is intentionally identical to the original QML
//! plasmoid so existing data migrates losslessly:
//! `{ "2024-0": { "1": "clean", "2": "relapse" }, ... }`
//! where the month is 0-indexed (6 = July) and days are unpadded strings.
//! Statistics replicate the QML `recalc()` / InsightsView logic exactly.

use std::collections::BTreeMap;

pub type Marks = BTreeMap<String, BTreeMap<String, String>>;

pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
pub const WEEKDAY_LETTERS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];

pub fn normalize_state(s: &str) -> &str {
    match s {
        "ok" => "clean",
        "warn" => "edge",
        "bad" => "relapse",
        other => other,
    }
}

/// Sanitize an arbitrary JSON value into Marks (mirrors QML migration on load).
pub fn marks_from_json(v: &serde_json::Value) -> Marks {
    marks_from_json_counted(v).0
}

/// Like [`marks_from_json`], but also counts entries that were dropped
/// (non-object months, non-string day values, unknown states) so callers
/// can warn instead of silently sanitizing someone's history.
pub fn marks_from_json_counted(v: &serde_json::Value) -> (Marks, usize) {
    let mut out: Marks = BTreeMap::new();
    let mut dropped = 0usize;
    let Some(obj) = v.as_object() else {
        return (out, 0);
    };
    for (mk, month) in obj {
        let Some(days) = month.as_object() else {
            dropped += 1;
            continue;
        };
        let mut dm = BTreeMap::new();
        for (dk, dv) in days {
            let Some(s) = dv.as_str() else {
                dropped += 1;
                continue;
            };
            let n = normalize_state(s);
            if matches!(n, "clean" | "edge" | "relapse") {
                dm.insert(dk.clone(), n.to_string());
            } else {
                dropped += 1;
            }
        }
        if !dm.is_empty() {
            out.insert(mk.clone(), dm);
        }
    }
    (out, dropped)
}

pub fn month_key(y: i32, m0: u32) -> String {
    format!("{y}-{m0}")
}

pub fn parse_month_key(k: &str) -> Option<(i32, u32)> {
    let (y, m) = k.split_once('-')?;
    let y: i32 = y.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if m > 11 {
        return None;
    }
    Some((y, m))
}

pub fn get_state(marks: &Marks, y: i32, m0: u32, d: u32) -> &'static str {
    let Some(month) = marks.get(&month_key(y, m0)) else {
        return "";
    };
    let Some(v) = month.get(&d.to_string()) else {
        return "";
    };
    match normalize_state(v) {
        "clean" => "clean",
        "edge" => "edge",
        "relapse" => "relapse",
        _ => "",
    }
}

pub fn set_state(marks: &mut Marks, y: i32, m0: u32, d: u32, st: &str) {
    let k = month_key(y, m0);
    if st.is_empty() {
        if let Some(month) = marks.get_mut(&k) {
            month.remove(&d.to_string());
            if month.is_empty() {
                marks.remove(&k);
            }
        }
    } else {
        marks
            .entry(k)
            .or_default()
            .insert(d.to_string(), st.to_string());
    }
}

/// Cycle: empty -> clean -> edge -> relapse -> empty.
pub fn next_state(cur: &str) -> &'static str {
    match cur {
        "" => "clean",
        "clean" => "edge",
        "edge" => "relapse",
        _ => "",
    }
}

pub fn state_rgb(st: &str) -> (u8, u8, u8) {
    // Apple system colors (dark-mode variants), matching render.rs.
    match st {
        "clean" => (0x30, 0xc7, 0x59),
        "edge" => (0xff, 0x9f, 0x0a),
        "relapse" => (0xff, 0x45, 0x3a),
        _ => (0xc7, 0xc7, 0xcc),
    }
}

// ---------------- civil date math (Howard Hinnant algorithms) ----------------

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m0: u32) -> u32 {
    match m0 {
        1 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        3 | 5 | 8 | 10 => 30,
        0 | 2 | 4 | 6 | 7 | 9 | 11 => 31,
        _ => 30,
    }
}

/// Days since 1970-01-01 for (y, m1 in 1..=12, d).
pub fn days_from_civil(y_in: i32, m: u32, d: u32) -> i64 {
    let mut y = y_in as i64;
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = (m as i64 + 9) % 12; // Mar=0 .. Feb=11
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z_in: i64) -> (i32, u32, u32) {
    let z = z_in + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SimpleDate {
    pub y: i32,
    /// 0-indexed month (0 = January), matching JS/QML and the data format.
    pub m0: u32,
    pub d: u32,
}

impl SimpleDate {
    pub fn new(y: i32, m0: u32, d: u32) -> Self {
        Self { y, m0, d }
    }
    pub fn days(self) -> i64 {
        days_from_civil(self.y, self.m0 + 1, self.d)
    }
    pub fn from_days(days: i64) -> Self {
        let (y, m1, d) = civil_from_days(days);
        Self { y, m0: m1 - 1, d }
    }
    pub fn add_days(self, n: i64) -> Self {
        Self::from_days(self.days() + n)
    }
    /// 0 = Sunday .. 6 = Saturday.
    pub fn weekday(self) -> usize {
        (((self.days() + 4) % 7 + 7) % 7) as usize
    }
    pub fn dim(self) -> u32 {
        days_in_month(self.y, self.m0)
    }
    pub fn month_index(self) -> i32 {
        self.y * 12 + self.m0 as i32
    }
}

/// Local today via chrono (portable across Linux/Windows/macOS).
pub fn today_local() -> SimpleDate {
    use chrono::Datelike;
    let now = chrono::Local::now();
    SimpleDate {
        y: now.year(),
        m0: now.month() - 1,
        d: now.day(),
    }
}

// ---------------- statistics (replicating QML recalc exactly) ----------------

pub fn current_streak(marks: &Marks, today: SimpleDate) -> u32 {
    let mut streak = 0u32;
    let mut cur = today;
    loop {
        let s = get_state(marks, cur.y, cur.m0, cur.d);
        if s == "clean" {
            streak += 1;
        } else if s == "relapse" || s == "edge" {
            break;
        } else if cur != today {
            break;
        }
        cur = cur.add_days(-1);
        if streak > 3650 {
            break;
        }
    }
    streak
}

pub fn best_streak(marks: &Marks) -> u32 {
    let mut keys: Vec<(i32, u32)> = marks.keys().filter_map(|k| parse_month_key(k)).collect();
    keys.sort();
    let Some((fy, fm)) = keys.first().copied() else {
        return 0;
    };
    let (ly, lm) = *keys.last().unwrap();
    let (mut y, mut m) = (fy, fm);
    let (mut run, mut best) = (0u32, 0u32);
    loop {
        for d in 1..=days_in_month(y, m) {
            if get_state(marks, y, m, d) == "clean" {
                run += 1;
                if run > best {
                    best = run;
                }
            } else {
                run = 0;
            }
        }
        if y == ly && m == lm {
            break;
        }
        m += 1;
        if m > 11 {
            m = 0;
            y += 1;
        }
    }
    best
}

pub fn month_clean(marks: &Marks, y: i32, m0: u32) -> u32 {
    (1..=days_in_month(y, m0))
        .filter(|&d| get_state(marks, y, m0, d) == "clean")
        .count() as u32
}

#[derive(Clone, Debug)]
pub struct HeatCell {
    pub state: &'static str,
    pub date: SimpleDate,
}

#[derive(Clone, Debug)]
pub struct InsightStats {
    pub clean: u32,
    pub edge: u32,
    pub relapse: u32,
    pub total: u32,
    pub pct: u32,
    pub radar_clean: [u32; 7],
    pub radar_edge: [u32; 7],
    pub radar_relapse: [u32; 7],
    pub radar_max: u32,
    pub relapse_max: u32,
    /// +1 clean, -1 relapse, 0 otherwise.
    pub momentum: Vec<i8>,
    pub heat: Vec<HeatCell>,
    pub heat_label: String,
    pub best: u32,
    pub vulnerable: String,
}

pub fn compute_insights(
    marks: &Marks,
    display_y: i32,
    display_m0: u32,
    today: SimpleDate,
    all_time: bool,
) -> InsightStats {
    let mut s = InsightStats {
        clean: 0,
        edge: 0,
        relapse: 0,
        total: 0,
        pct: 0,
        radar_clean: [0; 7],
        radar_edge: [0; 7],
        radar_relapse: [0; 7],
        radar_max: 1,
        relapse_max: 1,
        momentum: Vec::new(),
        heat: Vec::new(),
        heat_label: String::new(),
        best: 0,
        vulnerable: "None".to_string(),
    };

    let mut run = 0u32;
    let mut best = 0u32;
    macro_rules! add_state {
        ($st:expr, $date:expr) => {
            match $st {
                "clean" => {
                    s.clean += 1;
                    s.radar_clean[$date.weekday()] += 1;
                }
                "edge" => {
                    s.edge += 1;
                    s.radar_edge[$date.weekday()] += 1;
                }
                "relapse" => {
                    s.relapse += 1;
                    s.radar_relapse[$date.weekday()] += 1;
                }
                _ => {}
            }
        };
    }

    if all_time {
        let mut keys: Vec<(i32, u32)> = marks.keys().filter_map(|k| parse_month_key(k)).collect();
        keys.sort_by_key(|&(y, m)| y * 12 + m as i32);
        let mut prev_index: Option<i32> = None;
        for &(y, m) in &keys {
            let idx = y * 12 + m as i32;
            if let Some(p) = prev_index {
                if idx != p + 1 {
                    run = 0;
                }
            }
            prev_index = Some(idx);
            for d in 1..=days_in_month(y, m) {
                let date = SimpleDate::new(y, m, d);
                let st = get_state(marks, y, m, d);
                if st == "clean" {
                    run += 1;
                    if run > best {
                        best = run;
                    }
                } else {
                    run = 0;
                }
                if st != "" {
                    add_state!(st, date);
                }
            }
        }
        s.best = best;
        s.heat_label = "Last 32 days".to_string();
        for i in (0..32i64).rev() {
            let date = today.add_days(-i);
            let st = get_state(marks, date.y, date.m0, date.d);
            s.momentum.push(if st == "clean" {
                1
            } else if st == "relapse" {
                -1
            } else {
                0
            });
            s.heat.push(HeatCell { state: st, date });
        }
    } else {
        s.heat_label = MONTH_NAMES[display_m0 as usize].to_string();
        for d in 1..=days_in_month(display_y, display_m0) {
            let date = SimpleDate::new(display_y, display_m0, d);
            let st = get_state(marks, display_y, display_m0, d);
            if st == "clean" {
                run += 1;
                if run > best {
                    best = run;
                }
            } else {
                run = 0;
            }
            if st != "" {
                add_state!(st, date);
            }
            s.momentum.push(if st == "clean" {
                1
            } else if st == "relapse" {
                -1
            } else {
                0
            });
            s.heat.push(HeatCell { state: st, date });
        }
        s.best = best;
    }

    s.total = s.clean + s.edge + s.relapse;
    s.pct = if s.total > 0 {
        ((s.clean as f64 * 100.0 / s.total as f64).round()) as u32
    } else {
        0
    };
    let mut mx = 1u32;
    let mut rmx = 1u32;
    for i in 0..7 {
        // Shared radar scale across all three series, matching the
        // plasmoid (InsightsView radarMax = max of clean/edge/relapse).
        mx = mx
            .max(s.radar_clean[i])
            .max(s.radar_edge[i])
            .max(s.radar_relapse[i]);
        if s.radar_relapse[i] > rmx {
            rmx = s.radar_relapse[i];
        }
    }
    s.radar_max = mx;
    s.relapse_max = rmx;
    let (mut vm, mut vi) = (0u32, 0usize);
    for i in 0..7 {
        if s.radar_relapse[i] > vm {
            vm = s.radar_relapse[i];
            vi = i;
        }
    }
    s.vulnerable = if vm > 0 {
        format!("{}s", DAY_NAMES[vi])
    } else {
        "None".to_string()
    };
    s
}

// ---------------- UI actions ----------------

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    PrevMonth,
    NextMonth,
    Today,
    ToggleClear,
    Tab(usize),
    InsightsMode(u8),
    Day { y: i32, m0: u32, d: u32 },
}

#[derive(Clone, Debug)]
pub struct HitRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: Action,
}

impl HitRect {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x as f64
            && px < (self.x + self.w) as f64
            && py >= self.y as f64
            && py < (self.y + self.h) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(pairs: &[(&str, &str, &str)]) -> Marks {
        // (month_key, day, state)
        let mut m: Marks = BTreeMap::new();
        for (mk, d, s) in pairs {
            m.entry(mk.to_string())
                .or_default()
                .insert(d.to_string(), s.to_string());
        }
        m
    }

    #[test]
    fn weekday_known_dates() {
        // 1970-01-01 = Thursday, 2026-12-27 = Sunday, 2024-02-29 = Thursday
        assert_eq!(SimpleDate::new(1970, 0, 1).weekday(), 4);
        assert_eq!(SimpleDate::new(2026, 11, 27).weekday(), 0);
        assert_eq!(SimpleDate::new(2024, 1, 29).weekday(), 4);
    }

    #[test]
    fn civil_roundtrip() {
        for (y, m0, d) in [
            (2026, 11, 27),
            (2024, 1, 29),
            (2000, 1, 29),
            (1900, 2, 1),
            (2027, 0, 1),
        ] {
            let date = SimpleDate::new(y, m0, d);
            assert_eq!(SimpleDate::from_days(date.days()), date);
        }
        assert_eq!(
            SimpleDate::new(2026, 11, 27).add_days(5),
            SimpleDate::new(2027, 0, 1)
        );
        assert_eq!(
            SimpleDate::new(2027, 0, 1).add_days(-1),
            SimpleDate::new(2026, 11, 31)
        );
    }

    #[test]
    fn days_in_month_leap() {
        assert_eq!(days_in_month(2024, 1), 29);
        assert_eq!(days_in_month(2026, 1), 28);
        assert_eq!(days_in_month(2000, 1), 29);
        assert_eq!(days_in_month(1900, 1), 28);
        assert_eq!(days_in_month(2026, 11), 31);
    }

    #[test]
    fn streak_rules_match_qml() {
        let today = SimpleDate::new(2026, 11, 27);
        // today clean, yesterday empty -> streak 1 (empty non-today day stops)
        let m = marks(&[("2026-11", "27", "clean")]);
        assert_eq!(current_streak(&m, today), 1);
        // today clean, yesterday clean, day before relapse -> 2
        let m = marks(&[
            ("2026-11", "27", "clean"),
            ("2026-11", "26", "clean"),
            ("2026-11", "25", "relapse"),
        ]);
        assert_eq!(current_streak(&m, today), 2);
        // today edge -> 0 immediately
        let m = marks(&[("2026-11", "27", "edge"), ("2026-11", "26", "clean")]);
        assert_eq!(current_streak(&m, today), 0);
        // today empty, yesterday clean -> streak counts yesterday.. (QML skips today)
        let m = marks(&[("2026-11", "26", "clean"), ("2026-11", "25", "clean")]);
        assert_eq!(current_streak(&m, today), 2);
    }

    #[test]
    fn best_streak_across_months() {
        // Month keys are 0-indexed: "2026-9" = October (31d), "2026-10" = November (30d),
        // "2026-11" = December (31d).
        let m = marks(&[
            ("2026-9", "30", "clean"),
            ("2026-9", "31", "clean"),
            ("2026-11", "1", "clean"),
            ("2026-11", "2", "clean"),
            ("2026-11", "3", "relapse"),
            ("2026-11", "5", "clean"),
        ]);
        // Nov (no marks) breaks the run, so the best run is Dec 1-2 = 2.
        assert_eq!(best_streak(&m), 2);
        let m2 = marks(&[
            ("2026-9", "30", "clean"),
            ("2026-9", "31", "clean"),
            ("2026-10", "1", "clean"),
            ("2026-10", "2", "clean"),
        ]);
        assert_eq!(best_streak(&m2), 4);
    }

    #[test]
    fn cycle_and_set_state() {
        assert_eq!(next_state(""), "clean");
        assert_eq!(next_state("clean"), "edge");
        assert_eq!(next_state("edge"), "relapse");
        assert_eq!(next_state("relapse"), "");
        let mut m = Marks::new();
        set_state(&mut m, 2026, 11, 27, "clean");
        assert_eq!(get_state(&m, 2026, 11, 27), "clean");
        set_state(&mut m, 2026, 11, 27, "");
        assert!(m.is_empty()); // empty month pruned like QML
        // legacy state names normalize
        let m = marks_from_json(
            &serde_json::json!({"2024-0": {"1": "ok", "2": "bad", "3": "warn", "4": "junk"}}),
        );
        assert_eq!(get_state(&m, 2024, 0, 1), "clean");
        assert_eq!(get_state(&m, 2024, 0, 2), "relapse");
        assert_eq!(get_state(&m, 2024, 0, 3), "edge");
        assert_eq!(get_state(&m, 2024, 0, 4), "");
    }

    #[test]
    fn insights_month_and_all_time() {
        let today = SimpleDate::new(2026, 11, 27);
        let m = marks(&[
            ("2026-11", "1", "clean"),   // Tue
            ("2026-11", "2", "relapse"), // Wed
            ("2026-11", "8", "clean"),   // Tue
            ("2026-11", "9", "edge"),    // Wed
        ]);
        let s = compute_insights(&m, 2026, 11, today, false);
        assert_eq!(
            (s.clean, s.edge, s.relapse, s.total, s.pct),
            (2, 1, 1, 4, 50)
        );
        assert_eq!(s.heat_label, "December");
        assert_eq!(s.momentum.len(), 31);
        assert_eq!(s.vulnerable, "Wednesdays");
        let s = compute_insights(&m, 2026, 11, today, true);
        assert_eq!(s.heat_label, "Last 32 days");
        assert_eq!(s.heat.len(), 32);
        // last heat cell is today
        assert_eq!(s.heat.last().unwrap().date, today);
    }

    #[test]
    fn marks_from_json_counted_reports_dropped_entries() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"2024-0":{"1":"clean","2":"bogus","3":5,"4":"ok"},"bad":5,"2024-1":{}}"#,
        )
        .unwrap();
        let (m, dropped) = marks_from_json_counted(&v);
        // kept: day1 clean + day4 (legacy "ok" normalizes to clean)
        assert_eq!(get_state(&m, 2024, 0, 1), "clean");
        assert_eq!(get_state(&m, 2024, 0, 4), "clean");
        // dropped: bogus state, non-string value, non-object month
        assert_eq!(dropped, 3);
    }

    #[test]
    fn radar_max_includes_relapse_series() {
        // Mondays in Jan 2024: 1, 8, 15, 22, 29 (2024-01-01 was a Monday).
        let m = marks(&[
            ("2024-0", "1", "relapse"),
            ("2024-0", "8", "relapse"),
            ("2024-0", "15", "relapse"),
            ("2024-0", "22", "relapse"),
            ("2024-0", "29", "relapse"),
        ]);
        let today = SimpleDate::new(2024, 0, 31);
        let s = compute_insights(&m, 2024, 0, today, true);
        assert_eq!(s.radar_relapse[1], 5, "Monday relapse count");
        assert_eq!(s.radar_max, 5, "shared radar scale includes relapse");
    }
}
