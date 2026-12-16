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

#[derive(Clone, Copy)]
struct Slot {
    key: u64,
    age: i32,
    used: bool,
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
    mask: u64,
    pub age: i32,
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
            used: false,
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
            mask: (entries - 1) as u64,
            age: 0,
        }
    }

    /// `resetTableToFresh` (fresh = true) or `clear()` (fresh = false):
    /// every slot unused and without a move; only a fresh reset zeroes the age.
    pub fn reset(&mut self, fresh: bool) {
        for slot in &mut self.slots {
            slot.used = false;
            slot.entry.mv = None;
        }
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

    pub fn probe(&self, key: u64) -> Option<Entry> {
        let slot = &self.slots[self.index(key)];
        (slot.used && slot.key == key).then_some(slot.entry)
    }

    pub fn store(&mut self, key: u64, depth: i32, score: i32, flag: Flag, mv: Option<JsMove>) {
        let age = self.age;
        let index = self.index(key);
        let slot = &mut self.slots[index];
        if slot.used && slot.key != key && depth <= slot.entry.depth && slot.age == age {
            return;
        }
        *slot = Slot {
            key,
            age,
            used: true,
            entry: Entry {
                depth,
                score,
                flag,
                mv,
            },
        };
    }
}
