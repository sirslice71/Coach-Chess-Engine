//! Training-label scale, not an engine evaluation change.
pub const SCHEMA: u32 = 3;
pub const UNITS: &str = "wdl-logit-400-cap-1000-v1";
pub const SCALE: f64 = 400.0;
pub const CAP: i32 = 1000;
#[cfg(test)]
pub fn chance(cp: i32) -> f64 {
    chance_scaled(cp, 1.0)
}
pub fn chance_scaled(cp: i32, scale: f64) -> f64 {
    1.0 / (1.0 + (-(cp.clamp(-CAP, CAP) as f64) / (SCALE * scale)).exp())
}
#[cfg(test)]
pub fn from_wdl(wdl: [u16; 3]) -> i32 {
    from_wdl_scaled(wdl, 1.0)
}
pub fn from_wdl_scaled(wdl: [u16; 3], scale: f64) -> i32 {
    let p = (f64::from(wdl[0]) + 0.5 * f64::from(wdl[1])) / 1000.0;
    if p <= 0.0 {
        return -CAP;
    }
    if p >= 1.0 {
        return CAP;
    }
    (SCALE * scale * (p / (1.0 - p)).ln())
        .round()
        .clamp(-f64::from(CAP), f64::from(CAP)) as i32
}
#[cfg(test)]
pub fn disagreement(coach: i32, teacher: i32) -> f64 {
    disagreement_scaled(coach, teacher, 1.0)
}
pub fn disagreement_scaled(coach: i32, teacher: i32, scale: f64) -> f64 {
    100.0 * (chance_scaled(coach, scale) - chance_scaled(teacher, scale)).abs()
}
pub fn bucket(points: f64) -> usize {
    if points <= 5.0 {
        0
    } else if points <= 10.0 {
        1
    } else if points <= 20.0 {
        2
    } else if points <= 40.0 {
        3
    } else {
        4
    }
}
