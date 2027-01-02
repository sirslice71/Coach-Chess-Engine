//! Bounded two-source record mixer. Unmixed training does not use this reader.
use bullet_trainer::reader::DataReader;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;

const DENOMINATOR: u64 = 1_000_000;
const CHUNK: usize = 4096;

#[derive(Clone)]
pub struct MixedReader<A, B> {
    leela: A,
    selfplay: B,
    parts: u64,
    seed: u64,
    replay: Option<usize>,
}
impl<A, B> MixedReader<A, B> {
    pub fn new(leela: A, selfplay: B, share: f64) -> Self {
        assert!(
            share.is_finite() && share > 0.0 && share < 1.0,
            "Selfplay share must be between 0 and 1"
        );
        let parts = (share * DENOMINATOR as f64).round() as u64;
        assert!(
            parts > 0 && parts < DENOMINATOR,
            "Share precision is one part per million"
        );
        Self {
            replay: None,
            leela,
            selfplay,
            parts,
            seed: 0x436f616368,
        }
    }
    // The normal binpack loader ignores offsets. Recreate the exact trial stream
    // from row zero and discard already trained blocks without any GPU updates.
    pub fn replay_from(mut self, rows: usize) -> Self {
        assert!(rows.is_multiple_of(CHUNK));
        self.replay = Some(rows);
        self
    }
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed.max(1);
        self
    }
}
struct Cursor<T> {
    receiver: Receiver<Vec<T>>,
    buffer: Vec<T>,
    index: usize,
}
impl<T: Copy> Cursor<T> {
    fn take(&mut self) -> T {
        while self.index == self.buffer.len() {
            self.buffer = self
                .receiver
                .recv()
                .expect("Mixed training source ended or failed");
            self.index = 0;
        }
        let result = self.buffer[self.index];
        self.index += 1;
        result
    }
}
fn produce<T, R>(reader: R, skip: usize, sender: SyncSender<Vec<T>>)
where
    T: Copy + Send + Sync + 'static,
    R: DataReader<T>,
{
    reader.read_chunks(skip, |chunk| {
        for part in chunk.chunks(CHUNK) {
            if sender.send(part.to_vec()).is_err() {
                return true;
            }
        }
        false
    });
}
impl<T, A, B> DataReader<T> for MixedReader<A, B>
where
    T: Copy + Send + Sync + 'static,
    A: DataReader<T>,
    B: DataReader<T>,
{
    fn read_chunks<F: FnMut(&[T]) -> bool>(&self, skip_count: usize, mut f: F) {
        let mut discard = self.replay.unwrap_or_default();
        let skip_count = if self.replay.is_some() { 0 } else { skip_count };
        let self_skip = ((skip_count as u128 * self.parts as u128) / DENOMINATOR as u128) as usize;
        let mut carry = ((skip_count as u128 * self.parts as u128) % DENOMINATOR as u128) as u64;
        let mut random = self.seed.wrapping_add(skip_count as u64).max(1);
        let (a_sender, a_receiver) = mpsc::sync_channel(2);
        let (b_sender, b_receiver) = mpsc::sync_channel(2);
        thread::scope(|scope| {
            scope.spawn(|| produce(self.leela.clone(), skip_count - self_skip, a_sender));
            scope.spawn(|| produce(self.selfplay.clone(), self_skip, b_sender));
            let mut a = Cursor {
                receiver: a_receiver,
                buffer: Vec::new(),
                index: 0,
            };
            let mut b = Cursor {
                receiver: b_receiver,
                buffer: Vec::new(),
                index: 0,
            };
            loop {
                let mut output = Vec::with_capacity(CHUNK);
                for _ in 0..CHUNK {
                    carry += self.parts;
                    if carry >= DENOMINATOR {
                        carry -= DENOMINATOR;
                        output.push(b.take());
                    } else {
                        output.push(a.take());
                    }
                }
                // Source quota is exact; shuffle within output blocks to avoid
                // a periodic source pattern inside GPU batches.
                for i in (1..output.len()).rev() {
                    random ^= random << 13;
                    random ^= random >> 7;
                    random ^= random << 17;
                    output.swap(i, (random % (i as u64 + 1)) as usize);
                }
                if discard > 0 {
                    discard -= CHUNK;
                } else if f(&output) {
                    break;
                }
            }
            // Release bounded queues before scoped joins, including early stop.
            drop(a);
            drop(b);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Clone)]
    struct Cycle(u8);
    impl DataReader<u8> for Cycle {
        fn read_chunks<F: FnMut(&[u8]) -> bool>(&self, _: usize, mut f: F) {
            while !f(&[self.0; 103]) {}
        }
    }
    #[test]
    fn replay_matches_uninterrupted_block() {
        let reader = MixedReader::new(Cycle(0), Cycle(1), 0.029123).with_seed(20261223);
        let mut expected = Vec::new();
        reader.read_chunks(0, |chunk| {
            expected.extend_from_slice(chunk);
            expected.len() == CHUNK * 4
        });
        reader.replay_from(CHUNK * 3).read_chunks(CHUNK * 3, |chunk| {
            assert_eq!(chunk, &expected[CHUNK * 3..]);
            true
        });
    }
    #[test]
    fn ten_percent_records_not_file_count_and_early_stop_drains() {
        let reader = MixedReader::new(Cycle(0), Cycle(1), 0.1);
        let mut rows = 0;
        let mut selfplay = 0;
        reader.read_chunks(0, |chunk| {
            rows += chunk.len();
            selfplay += chunk.iter().filter(|&&x| x == 1).count();
            rows >= CHUNK * 10
        });
        assert_eq!(rows, 40960);
        assert_eq!(selfplay, 4096);
    }
    #[test]
    fn arbitrary_share_and_start_offset_preserve_integer_quota() {
        let reader = MixedReader::new(Cycle(0), Cycle(1), 0.33);
        let mut n = 0;
        let mut selected = 0;
        reader.read_chunks(123, |chunk| {
            n += chunk.len();
            selected += chunk.iter().filter(|&&x| x == 1).count();
            n >= CHUNK * 3
        });
        assert_eq!(selected, ((123 + n) * 33 / 100) - (123 * 33 / 100));
    }
    #[test]
    fn three_percent_after_interleaving_is_exact_across_resume() {
        for skip in [0, 6104 * 16384] {
            let reader = MixedReader::new(Cycle(0), Cycle(1), 0.03);
            let (mut n, mut own) = (0, 0);
            reader.read_chunks(skip, |chunk| {
                n += chunk.len();
                own += chunk.iter().filter(|&&x| x == 1).count();
                assert_eq!(own, (skip + n) * 3 / 100 - skip * 3 / 100);
                n == 25 * CHUNK
            });
            assert_eq!(own, 3072);
        }
    }
    #[test]
    fn invalid_share_is_refused() {
        for share in [f64::NAN, f64::INFINITY, 0.0, 1.0, -0.1] {
            assert!(
                std::panic::catch_unwind(|| MixedReader::new(Cycle(0), Cycle(1), share)).is_err()
            );
        }
    }
}
