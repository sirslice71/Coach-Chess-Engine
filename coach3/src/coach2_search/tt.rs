//! Literal port of released Coach2 `transpositiontable.js`.
use super::pos::JsMove;
use std::sync::{Arc, Mutex};

// One lock covers the full key, payload, age and occupied bit. No guard
// escapes probe/store and no operation ever takes two locks.
const SHARDS: usize = 1024;
struct Shard {
    slots: Vec<Slot>,
    used: Vec<u64>,
}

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
    shared: Option<Arc<[Mutex<Shard>]>>,
    slots: Vec<Slot>,
    /// One bit per slot: the released `used` flag, kept apart so a reset
    /// clears a few kilobytes instead of touching every slot.
    used: Vec<u64>,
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
            entry: Entry {
                depth: 0,
                score: 0,
                flag: Flag::Exact,
                mv: None,
            },
        };
        Self {
            size_mb,
            shared: None,
            slots: vec![empty; entries],
            used: vec![0; entries.div_ceil(64)],
            mask: (entries - 1) as u64,
            age: 0,
        }
    }

    pub(super) fn shared(size_mb: usize) -> Self {
        let mut table = Self::new(0);
        let count = (size_mb * 1024 * 1024 / 32).next_power_of_two();
        let count = if count > size_mb * 1024 * 1024 / 32 {
            count / 2
        } else {
            count
        };
        table.size_mb = size_mb;
        table.mask = (count - 1) as u64;
        let n = count / SHARDS;
        table.shared = Some(
            (0..SHARDS)
                .map(|_| {
                    Mutex::new(Shard {
                        slots: vec![table.slots[0]; n],
                        used: vec![0; n.div_ceil(64)],
                    })
                })
                .collect(),
        );
        table
    }

    pub(super) fn is_shared(&self) -> bool {
        self.shared.is_some()
    }

    pub(super) fn helper(&self) -> Self {
        assert!(self.is_shared());
        Self {
            size_mb: self.size_mb,
            shared: self.shared.clone(),
            slots: Vec::new(),
            used: Vec::new(),
            mask: self.mask,
            age: self.age,
        }
    }

    /// `resetTableToFresh` (fresh = true) or `clear()` (fresh = false):
    /// every slot unused and without a move; only a fresh reset zeroes the age.
    pub fn reset(&mut self, fresh: bool) {
        if let Some(shards) = &self.shared {
            for shard in shards.iter() {
                shard.lock().unwrap().used.fill(0);
            }
        }
        self.used.fill(0);
        if fresh {
            self.age = 0;
        }
    }

    pub fn entries(&self) -> usize {
        self.mask as usize + 1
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

    #[inline(always)]
    pub fn probe(&self, key: u64) -> Option<Entry> {
        let index = self.index(key);
        if let Some(shards) = &self.shared {
            return Self::shared_probe(shards, index, key);
        }
        if !self.is_used(index) {
            return None;
        }
        let slot = &self.slots[index];
        (slot.key == key).then_some(slot.entry)
    }

    #[inline(never)]
    fn shared_probe(shards: &[Mutex<Shard>], index: usize, key: u64) -> Option<Entry> {
        let shard = shards[index % SHARDS].lock().unwrap();
        let i = index / SHARDS;
        let slot = &shard.slots[i];
        (shard.used[i / 64] >> (i % 64) & 1 != 0 && slot.key == key).then_some(slot.entry)
    }

    #[inline(always)]
    pub fn store(&mut self, key: u64, depth: i32, score: i32, flag: Flag, mv: Option<JsMove>) {
        let index = self.index(key);
        let new = Slot {
            key,
            age: self.age,
            entry: Entry {
                depth,
                score,
                flag,
                mv,
            },
        };
        if let Some(shards) = &self.shared {
            Self::shared_store(shards, index, new);
        } else {
            Self::replace(&mut self.slots, &mut self.used, index, new);
        }
    }

    #[inline(never)]
    fn shared_store(shards: &[Mutex<Shard>], index: usize, new: Slot) {
        let mut guard = shards[index % SHARDS].lock().unwrap();
        let Shard { slots, used } = &mut *guard;
        Self::replace(slots, used, index / SHARDS, new);
    }

    #[inline(always)]
    fn replace(slots: &mut [Slot], used: &mut [u64], index: usize, new: Slot) {
        let slot = &mut slots[index];
        let mask = 1 << (index % 64);
        if used[index / 64] & mask != 0
            && slot.key != new.key
            && new.entry.depth <= slot.entry.depth
            && slot.age == new.age
        {
            return;
        }
        used[index / 64] |= mask;
        *slot = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_slots_publish_a_complete_record() {
        let mut table = Table::shared(1);
        let other = table.helper();
        let mut writers = Vec::new();
        for i in 0..4 {
            let mut t = table.helper();
            writers.push(std::thread::spawn(move || {
                for n in 0..10000 {
                    let score = 4 * n + i;
                    t.store(
                        73,
                        score,
                        -score,
                        if score % 2 == 0 {
                            Flag::Upper
                        } else {
                            Flag::Lower
                        },
                        None,
                    );
                    let e = t.probe(73).unwrap();
                    assert_eq!(e.depth, -e.score);
                    assert_eq!(e.flag == Flag::Upper, e.depth % 2 == 0);
                    assert!(t.probe(73 + t.entries() as u64).is_none());
                }
            }));
        }
        for w in writers {
            w.join().unwrap();
        }
        assert!(other.probe(73).is_some());
        table.reset(true);
        assert!(other.probe(73).is_none());
    }
}
