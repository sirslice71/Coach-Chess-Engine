//! Search settings that the Coach 4.0 re-tune adjusts (feature
//! `coach4-tune`). Without the feature, `tp!(NAME)` is the fixed constant
//! below, so normal builds are unchanged. With it, each setting is a UCI spin
//! option `Tune_NAME`, read at search time; the defaults equal the constants.

/// name, default, min, max, SPSA perturbation at the end of a run (c_end).
pub const PARAMS: &[(&str, i32, i32, i32, f64)] = &[
    ("ASPIRATION_WINDOW", 25, 10, 60, 3.0),
    ("NULL_MOVE_BASE_R", 3, 1, 5, 1.0),
    ("NULL_MOVE_DEPTH_DIV", 4, 2, 8, 1.0),
    ("NULL_MOVE_EVAL_DIV", 200, 80, 400, 20.0),
    ("NULL_MOVE_DECISIVE_MARGIN", 500, 200, 1000, 40.0),
    ("REVERSE_FUTILITY_MARGIN", 300, 80, 600, 25.0),
    ("RAZOR_MARGIN_BASE", 400, 150, 700, 30.0),
    ("RAZOR_MARGIN_PER_DEPTH", 300, 100, 500, 25.0),
    ("SEE_PRUNE_CAPTURE_MARGIN", 100, 30, 250, 10.0),
    ("SEE_PRUNE_QUIET_MARGIN", 50, 10, 150, 6.0),
    ("LATE_MOVE_PRUNING_MIN_INDEX", 7, 3, 15, 1.0),
    ("LATE_MOVE_PRUNING_STATIC_MARGIN", 200, 50, 400, 20.0),
    ("LMR_BASE_X100", 75, 25, 125, 8.0),
    ("LMR_DIV_X100", 225, 150, 350, 12.0),
    ("SINGULAR_MARGIN", 2, 1, 6, 1.0),
    ("HISTORY_MAX_BONUS", 400, 100, 800, 40.0),
    ("QSEARCH_SEE_PRUNE_THRESHOLD", -250, -500, -50, 25.0),
];

/// The defaults by name, taken from `PARAMS`, so a re-tune result is pasted in
/// one place only (the `PARAMS` table above).
pub mod defaults {
    use super::default_of;
    pub const ASPIRATION_WINDOW: i32 = default_of("ASPIRATION_WINDOW");
    pub const NULL_MOVE_BASE_R: i32 = default_of("NULL_MOVE_BASE_R");
    pub const NULL_MOVE_DEPTH_DIV: i32 = default_of("NULL_MOVE_DEPTH_DIV");
    pub const NULL_MOVE_EVAL_DIV: i32 = default_of("NULL_MOVE_EVAL_DIV");
    pub const NULL_MOVE_DECISIVE_MARGIN: i32 = default_of("NULL_MOVE_DECISIVE_MARGIN");
    pub const REVERSE_FUTILITY_MARGIN: i32 = default_of("REVERSE_FUTILITY_MARGIN");
    pub const RAZOR_MARGIN_BASE: i32 = default_of("RAZOR_MARGIN_BASE");
    pub const RAZOR_MARGIN_PER_DEPTH: i32 = default_of("RAZOR_MARGIN_PER_DEPTH");
    pub const SEE_PRUNE_CAPTURE_MARGIN: i32 = default_of("SEE_PRUNE_CAPTURE_MARGIN");
    pub const SEE_PRUNE_QUIET_MARGIN: i32 = default_of("SEE_PRUNE_QUIET_MARGIN");
    pub const LATE_MOVE_PRUNING_MIN_INDEX: i32 = default_of("LATE_MOVE_PRUNING_MIN_INDEX");
    pub const LATE_MOVE_PRUNING_STATIC_MARGIN: i32 = default_of("LATE_MOVE_PRUNING_STATIC_MARGIN");
    pub const LMR_BASE_X100: i32 = default_of("LMR_BASE_X100");
    pub const LMR_DIV_X100: i32 = default_of("LMR_DIV_X100");
    pub const SINGULAR_MARGIN: i32 = default_of("SINGULAR_MARGIN");
    pub const HISTORY_MAX_BONUS: i32 = default_of("HISTORY_MAX_BONUS");
    pub const QSEARCH_SEE_PRUNE_THRESHOLD: i32 = default_of("QSEARCH_SEE_PRUNE_THRESHOLD");
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn default_of(name: &str) -> i32 {
    let mut i = 0;
    while i < PARAMS.len() {
        if same(PARAMS[i].0, name) {
            return PARAMS[i].1;
        }
        i += 1;
    }
    panic!("no such search setting in PARAMS");
}

/// `floor(base + ln d * ln m / div)` with base and div in hundredths (the
/// released table is base 0.75, div 2.25); 0 for d < 1 or m = 0.
pub fn lmr_value(d: usize, m: usize, base_x100: i32, div_x100: i32) -> i32 {
    if d < 1 || m == 0 {
        return 0;
    }
    (f64::from(base_x100) / 100.0
        + (d as f64).ln() * (m as f64).ln() / (f64::from(div_x100) / 100.0))
        .floor() as i32
}

#[cfg(feature = "coach4-tune")]
mod live {
    //! Per thread, because a search runs on the thread that set its options
    //! (and tests run in parallel threads without sharing settings).
    use super::PARAMS;
    use std::cell::{Cell, RefCell};

    thread_local! {
        static VALUES: [Cell<i32>; 17] = std::array::from_fn(|i| Cell::new(PARAMS[i].1));
        static LMR: RefCell<Vec<i32>> = RefCell::new(table(
            PARAMS[index("LMR_BASE_X100")].1,
            PARAMS[index("LMR_DIV_X100")].1,
        ));
    }

    fn table(base: i32, div: i32) -> Vec<i32> {
        let mut t = vec![0; 64 * 64];
        for d in 0..64 {
            for m in 0..64 {
                t[d * 64 + m] = super::lmr_value(d, m, base, div);
            }
        }
        t
    }

    fn rebuild_lmr() {
        let base = get(index("LMR_BASE_X100"));
        let div = get(index("LMR_DIV_X100"));
        LMR.with(|t| *t.borrow_mut() = table(base, div));
    }

    pub fn index(name: &str) -> usize {
        PARAMS
            .iter()
            .position(|p| p.0 == name)
            .unwrap_or_else(|| panic!("unknown tunable {name}"))
    }

    pub fn get(i: usize) -> i32 {
        VALUES.with(|v| v[i].get())
    }

    pub fn lmr(d: usize, m: usize) -> i32 {
        LMR.with(|t| t.borrow()[d * 64 + m])
    }

    /// Sets `name` (without the `Tune_` prefix); false if unknown or out of range.
    pub fn set(name: &str, value: i32) -> bool {
        let Some(i) = PARAMS.iter().position(|p| p.0 == name) else {
            return false;
        };
        let (_, _, min, max, _) = PARAMS[i];
        if value < min || value > max {
            return false;
        }
        VALUES.with(|v| v[i].set(value));
        if name.starts_with("LMR_") {
            rebuild_lmr();
        }
        true
    }

    pub fn reset() {
        VALUES.with(|v| {
            for (i, p) in PARAMS.iter().enumerate() {
                v[i].set(p.1);
            }
        });
        rebuild_lmr();
    }
}

#[cfg(feature = "coach4-tune")]
pub use live::{get, index, lmr, reset, set};

/// The value of a tunable search setting.
#[cfg(feature = "coach4-tune")]
macro_rules! tp {
    ($name:ident) => {{
        static INDEX: std::sync::LazyLock<usize> =
            std::sync::LazyLock::new(|| $crate::coach2_search::tune::index(stringify!($name)));
        $crate::coach2_search::tune::get(*INDEX)
    }};
}
#[cfg(not(feature = "coach4-tune"))]
macro_rules! tp {
    ($name:ident) => {
        $crate::coach2_search::tune::defaults::$name
    };
}
pub(crate) use tp;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_param_list() {
        let d = [
            defaults::ASPIRATION_WINDOW,
            defaults::NULL_MOVE_BASE_R,
            defaults::NULL_MOVE_DEPTH_DIV,
            defaults::NULL_MOVE_EVAL_DIV,
            defaults::NULL_MOVE_DECISIVE_MARGIN,
            defaults::REVERSE_FUTILITY_MARGIN,
            defaults::RAZOR_MARGIN_BASE,
            defaults::RAZOR_MARGIN_PER_DEPTH,
            defaults::SEE_PRUNE_CAPTURE_MARGIN,
            defaults::SEE_PRUNE_QUIET_MARGIN,
            defaults::LATE_MOVE_PRUNING_MIN_INDEX,
            defaults::LATE_MOVE_PRUNING_STATIC_MARGIN,
            defaults::LMR_BASE_X100,
            defaults::LMR_DIV_X100,
            defaults::SINGULAR_MARGIN,
            defaults::HISTORY_MAX_BONUS,
            defaults::QSEARCH_SEE_PRUNE_THRESHOLD,
        ];
        assert_eq!(d.len(), PARAMS.len());
        for (v, p) in d.iter().zip(PARAMS) {
            assert_eq!(*v, p.1, "{}", p.0);
            assert!(p.2 <= p.1 && p.1 <= p.3, "{}", p.0);
        }
    }

    #[test]
    fn lmr_table_is_built_from_the_defaults() {
        for d in 0..64 {
            for m in 0..64 {
                assert_eq!(
                    lmr_value(d, m, defaults::LMR_BASE_X100, defaults::LMR_DIV_X100),
                    super::super::search::LMR_TABLE[d][m],
                    "d {d} m {m}"
                );
            }
        }
    }

    #[test]
    fn released_lmr_settings_give_the_released_table() {
        // 0.75 + ln d * ln m / 2.25, the table of Coach 3.x and 4.0 so far.
        for d in 1..64usize {
            for m in 1..64usize {
                let old = (0.75 + (d as f64).ln() * (m as f64).ln() / 2.25).floor() as i32;
                assert_eq!(lmr_value(d, m, 75, 225), old, "d {d} m {m}");
            }
        }
    }
}
