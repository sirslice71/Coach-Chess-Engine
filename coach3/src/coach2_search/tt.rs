//! Literal port of released Coach2 `transpositiontable.js`.
use super::pos::JsMove;

pub const MATE: i32 = 100_000;
pub const MATE_THRESHOLD: i32 = 90_000;
pub const INFINITY: i32 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub depth: i32,
    pub score: i32,
    pub flag: Flag,
    pub mv: Option<JsMove>,
}

/// A slot's fields are read only while its `used` bit is set, and `store`
/// overwrites all of them, so a cleared slot's stale contents are never seen.
#[derive(Clone, Copy)]
struct Slot {
    key: u64,
    age: i32,
    entry: Entry,
}

pub fn is_mate_score(score: i32) -> bool {
    score.abs() >= MATE_THRESHOLD && score.abs() <= MATE
}

pub fn score_to_tt(score: i32, ply: i32) -> i32 {
    if !is_mate_score(score) {
        score
    } else if score > 0 {
        score + ply
    } else {
        score - ply
    }
}

pub fn score_from_tt(score: i32, ply: i32) -> i32 {
    if !is_mate_score(score) {
        score
    } else if score > 0 {
        score - ply
    } else {
        score + ply
    }
}

pub struct Table {
    pub size_mb: usize,
    slots: Vec<Slot>,
    /// One bit per slot: the released `used` flag, kept apart so a reset
    /// clears a few kilobytes instead of touching every slot.
    used: Vec<u64>,
    mask: u64,
    pub age: i32,
    #[cfg(feature = "corrhist-mateguard-matepv")]
    mate_pv: Vec<Option<(u64, Entry)>>,
}

impl Table {
    pub fn new(size_mb: usize) -> Self {
        let bytes = size_mb * 1024 * 1024;
        let mut entries = 1usize;
        while entries * 2 <= bytes / 32 {
            entries *= 2;
        }
        let empty = Slot {
            key: 0,
            age: 0,
            entry: Entry {
                depth: 0,
                score: 0,
                flag: Flag::Exact,
                mv: None,
            },
        };
        Self {
            size_mb,
            slots: vec![empty; entries],
            used: vec![0; entries.div_ceil(64)],
            mask: (entries - 1) as u64,
            age: 0,
            #[cfg(feature = "corrhist-mateguard-matepv")]
            mate_pv: Vec::new(),
        }
    }

    /// `resetTableToFresh` (fresh = true) or `clear()` (fresh = false):
    /// every slot unused and without a move; only a fresh reset zeroes the age.
    pub fn reset(&mut self, fresh: bool) {
        self.used.fill(0);
        #[cfg(feature = "corrhist-mateguard-matepv")]
        self.clear_mate_pv();
        if fresh {
            self.age = 0;
        }
    }

    pub fn entries(&self) -> usize {
        self.slots.len()
    }

    pub fn next_age(&mut self) {
        self.age += 1;
    }

    /// Index is the low 32 bits masked, as in `probeLH`.
    fn index(&self, key: u64) -> usize {
        (key & 0xffff_ffff & self.mask) as usize
    }

    fn is_used(&self, index: usize) -> bool {
        self.used[index / 64] >> (index % 64) & 1 != 0
    }

    pub fn probe(&self, key: u64) -> Option<Entry> {
        let index = self.index(key);
        let slot = &self.slots[index];
        (self.is_used(index) && slot.key == key).then_some(slot.entry)
    }

    #[cfg(feature = "corrhist-mateguard-matepv")]
    pub fn clear_mate_pv(&mut self) {
        self.mate_pv.fill(None);
    }

    #[cfg(feature = "corrhist-mateguard-matepv")]
    pub fn probe_mate_pv(&self, key: u64) -> Option<Entry> {
        if self.mate_pv.is_empty() {
            return None;
        }
        let index = ((key ^ (key >> 32)) as usize) & 4095;
        self.mate_pv[index]
            .filter(|(stored, _)| *stored == key)
            .map(|(_, entry)| entry)
    }

    pub fn store(&mut self, key: u64, depth: i32, score: i32, flag: Flag, mv: Option<JsMove>) {
        #[cfg(feature = "corrhist-mateguard-matepv")]
        if flag == Flag::Exact && is_mate_score(score) && mv.is_some() {
            if self.mate_pv.is_empty() {
                self.mate_pv.resize(4096, None);
            }
            let index = ((key ^ (key >> 32)) as usize) & 4095;
            self.mate_pv[index] = Some((
                key,
                Entry {
                    depth,
                    score,
                    flag,
                    mv,
                },
            ));
        }
        let age = self.age;
        let index = self.index(key);
        let used = self.is_used(index);
        let slot = &mut self.slots[index];
        if used && slot.key != key && depth <= slot.entry.depth && slot.age == age {
            return;
        }
        self.used[index / 64] |= 1 << (index % 64);
        *slot = Slot {
            key,
            age,
            entry: Entry {
                depth,
                score,
                flag,
                mv,
            },
        };
    }
}
