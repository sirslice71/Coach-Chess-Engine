//! A binpack loader that mixes several files all through each pass.
//!
//! bullet's `SfBinpackLoader::new_concat_multiple` reads the files one after
//! the other, so with six months of data the net spends each part of a pass on
//! one month, and the end of training (where the learning rate is smallest)
//! sees mostly whichever month the last pass stopped in. This loader instead
//! keeps every file open and always reads the next chunk from the file that is
//! furthest behind, measured as the share of its bytes read so far. Bigger files
//! are read more often, so all files finish a pass together and every chunk is
//! read exactly once per pass. The rest (conversion on several threads, the
//! filter, the shuffle buffer) works as in bullet's loader.
//!
//! Chunks are read straight from a large buffered reader per file, without the
//! seeks bullet's reader makes for every chunk, so each file is read from disk
//! in long sequential runs even though the files take turns.

use std::{
    fs::File,
    io::{BufReader, ErrorKind, Read},
    sync::mpsc::{self, SyncSender},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use bullet::game::formats::bulletformat::ChessBoard;
use bullet_trainer::reader::DataReader;
use sfbinpack::{
    ChunkReader, TrainingDataEntry,
    chess::{color::Color, piecetype::PieceType},
};

/// Bytes of read-ahead per file: long sequential reads even when files alternate.
const READ_AHEAD: usize = 16 * 1024 * 1024;
/// The largest chunk sfbinpack accepts.
const MAX_CHUNK: u32 = 100 * 1024 * 1024;

#[derive(Clone)]
pub struct MixedBinpackLoader<T: Fn(&TrainingDataEntry) -> bool> {
    files: Vec<String>,
    sizes: Vec<u64>,
    buffer_size: usize,
    threads: usize,
    filter: T,
    seed: Option<u64>,
}

impl<T: Fn(&TrainingDataEntry) -> bool> MixedBinpackLoader<T> {
    /// `buffer_size_mb` is the shuffle buffer, counted as bullet counts it.
    pub fn new(paths: &[&str], buffer_size_mb: usize, threads: usize, filter: T) -> Self {
        let positions = buffer_size_mb * 1024 * 1024 / std::mem::size_of::<ChessBoard>() / 2;
        Self::with_buffer_positions(paths, positions, threads, filter)
    }

    pub fn with_buffer_positions(
        paths: &[&str],
        positions: usize,
        threads: usize,
        filter: T,
    ) -> Self {
        let sizes = paths
            .iter()
            .map(|p| {
                let len = std::fs::metadata(p)
                    .unwrap_or_else(|e| panic!("cannot read {p}: {e}"))
                    .len();
                assert!(len > 0, "data file is empty: {p}");
                len
            })
            .collect();
        Self {
            files: paths.iter().map(|p| p.to_string()).collect(),
            sizes,
            buffer_size: positions.max(1),
            threads: threads.max(1),
            filter,
            seed: None,
        }
    }

    pub fn seeded(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }
}

/// The file to read next: the unfinished one with the smallest share of its
/// bytes read so far (ties go to the earlier file). None once all are done.
pub fn next_file(read: &[u64], sizes: &[u64], done: &[bool]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for i in 0..read.len() {
        if done[i] {
            continue;
        }
        best = match best {
            None => Some(i),
            // read[i]/sizes[i] < read[b]/sizes[b], without rounding.
            Some(b)
                if (read[i] as u128) * (sizes[b] as u128)
                    < (read[b] as u128) * (sizes[i] as u128) =>
            {
                Some(i)
            }
            keep => keep,
        };
    }
    best
}

/// Reads one chunk ("BINP", u32 size, data). Returns the bytes it took from the
/// file, or None at a clean end of file.
fn read_chunk(reader: &mut impl Read, chunk: &mut Vec<u8>, path: &str) -> Option<u64> {
    let mut header = [0u8; 8];
    let mut got = 0;
    while got < header.len() {
        match reader.read(&mut header[got..]) {
            Ok(0) if got == 0 => return None,
            Ok(0) => panic!("{path}: the file ends inside a chunk header"),
            Ok(n) => got += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => panic!("{path}: {e}"),
        }
    }
    assert!(
        &header[..4] == b"BINP",
        "{path}: not a binpack chunk (bad magic)"
    );
    let size = u32::from_le_bytes(header[4..].try_into().unwrap());
    assert!(
        size <= MAX_CHUNK,
        "{path}: chunk of {size} bytes is too large"
    );
    chunk.resize(size as usize, 0);
    reader
        .read_exact(chunk)
        .unwrap_or_else(|e| panic!("{path}: the file ends inside a chunk ({e})"));
    Some(8 + size as u64)
}

/// Reads every chunk of every file once, in mixed order, handing each to
/// `send(file index, chunk)`. Returns false if `send` asked to stop.
pub fn read_pass(
    files: &[String],
    sizes: &[u64],
    mut send: impl FnMut(usize, Vec<u8>) -> bool,
) -> bool {
    let mut readers: Vec<BufReader<File>> = files
        .iter()
        .map(|p| {
            BufReader::with_capacity(
                READ_AHEAD,
                File::open(p).unwrap_or_else(|e| panic!("{p}: {e}")),
            )
        })
        .collect();
    let mut read = vec![0u64; files.len()];
    let mut done = vec![false; files.len()];
    let mut chunk = Vec::new();
    while let Some(i) = next_file(&read, sizes, &done) {
        match read_chunk(&mut readers[i], &mut chunk, &files[i]) {
            Some(bytes) => {
                read[i] += bytes;
                if !send(i, std::mem::take(&mut chunk)) {
                    return false;
                }
            }
            None => done[i] = true,
        }
    }
    true
}

impl<T> DataReader<ChessBoard> for MixedBinpackLoader<T>
where
    T: Fn(&TrainingDataEntry) -> bool + Clone + Send + Sync + 'static,
{
    fn read_chunks<F: FnMut(&[ChessBoard]) -> bool>(&self, _: usize, mut f: F) {
        let files = self.files.clone();
        let sizes = self.sizes.clone();
        let buffer_size = self.buffer_size;
        let threads = self.threads;
        let seed = self.seed;
        let filter = self.filter.clone();

        // Reader: chunks in mixed order, `threads` at a time, pass after pass.
        let (reader_sender, reader_receiver) = mpsc::sync_channel::<Vec<Vec<u8>>>(4);
        let (reader_msg_sender, reader_msg_receiver) = mpsc::sync_channel::<bool>(1);
        thread::spawn(move || {
            let mut games = Vec::new();
            loop {
                let more = read_pass(&files, &sizes, |_, chunk| {
                    games.push(chunk);
                    if games.len() == threads {
                        if reader_msg_receiver.try_recv().unwrap_or(false)
                            || reader_sender.send(std::mem::take(&mut games)).is_err()
                        {
                            return false;
                        }
                    }
                    true
                });
                if !more {
                    break;
                }
                if !games.is_empty()
                    && (reader_msg_receiver.try_recv().unwrap_or(false)
                        || reader_sender.send(std::mem::take(&mut games)).is_err())
                {
                    break;
                }
            }
        });

        // Converter: decode chunks on several threads, keep what the filter keeps.
        let (converted_sender, converted_receiver) =
            mpsc::sync_channel::<Vec<ChessBoard>>(4 * threads);
        let (converted_msg_sender, converted_msg_receiver) = mpsc::sync_channel::<bool>(1);
        thread::spawn(move || {
            let filter = &filter;
            while let Ok(chunks) = reader_receiver.recv() {
                if converted_msg_receiver.try_recv().unwrap_or(false)
                    || convert_buffer(threads, &converted_sender, &chunks, filter, seed.is_some())
                {
                    let _ = reader_msg_sender.send(true);
                    break;
                }
            }
        });

        // Shuffler: fill the buffer, shuffle it, hand it to the trainer.
        let (buffer_sender, buffer_receiver) = mpsc::sync_channel::<Vec<ChessBoard>>(0);
        let (buffer_msg_sender, buffer_msg_receiver) = mpsc::sync_channel::<bool>(1);
        thread::spawn(move || {
            let mut rng = seed.map(Rng).unwrap_or_else(Rng::seeded);
            let mut shuffle_buffer = Vec::with_capacity(buffer_size);
            'dataloading: while let Ok(converted) = converted_receiver.recv() {
                for entry in converted {
                    shuffle_buffer.push(entry);
                    if shuffle_buffer.len() == buffer_size {
                        rng.shuffle(&mut shuffle_buffer);
                        if buffer_msg_receiver.try_recv().unwrap_or(false)
                            || buffer_sender.send(shuffle_buffer).is_err()
                        {
                            let _ = converted_msg_sender.send(true);
                            break 'dataloading;
                        }
                        shuffle_buffer = Vec::with_capacity(buffer_size);
                    }
                }
            }
        });

        while let Ok(shuffle_buffer) = buffer_receiver.recv() {
            if f(&shuffle_buffer) {
                let _ = buffer_msg_sender.send(true);
                break;
            }
        }
    }
}

fn convert_buffer<T>(
    threads: usize,
    sender: &SyncSender<Vec<ChessBoard>>,
    chunks: &[Vec<u8>],
    filter: &T,
    ordered: bool,
) -> bool
where
    T: Fn(&TrainingDataEntry) -> bool + Sync,
{
    let chunk_size = chunks.len().div_ceil(threads).max(1);
    let mut should_break = false;
    thread::scope(|s| {
        let handles: Vec<_> = chunks
            .chunks(chunk_size)
            .map(|group| {
                let sender = sender.clone();
                s.spawn(move || {
                    let mut buffer = Vec::new();
                    for chunk in group {
                        let mut reader = ChunkReader::default();
                        while reader.has_next(chunk) {
                            let entry = reader.next(chunk);
                            if filter(&entry) {
                                buffer.push(to_bulletformat(&entry));
                            }
                        }
                    }
                    // Trial workers decode in parallel but publish in file order.
                    if ordered {
                        Ok(Some(buffer))
                    } else {
                        sender.send(buffer).map(|_| None)
                    }
                })
            })
            .collect();
        for handle in handles {
            let sent = handle.join().unwrap().and_then(|result| match result {
                Some(buffer) => sender.send(buffer),
                None => Ok(()),
            });
            if sent.is_err() {
                should_break = true;
            }
        }
    });
    should_break
}

/// The same conversion as bullet's binpack loader (side to move's view).
pub fn to_bulletformat(entry: &TrainingDataEntry) -> ChessBoard {
    let mut bbs = [0; 8];
    let stm = usize::from(entry.pos.side_to_move().ordinal());
    let pc_bb = |pt| {
        entry.pos.pieces_bb_color(Color::Black, pt).bits()
            | entry.pos.pieces_bb_color(Color::White, pt).bits()
    };
    bbs[0] = entry.pos.pieces_bb(Color::White).bits();
    bbs[1] = entry.pos.pieces_bb(Color::Black).bits();
    bbs[2] = pc_bb(PieceType::Pawn);
    bbs[3] = pc_bb(PieceType::Knight);
    bbs[4] = pc_bb(PieceType::Bishop);
    bbs[5] = pc_bb(PieceType::Rook);
    bbs[6] = pc_bb(PieceType::Queen);
    bbs[7] = pc_bb(PieceType::King);
    let mut score = entry.score;
    let mut result = f32::from(1 + entry.result) / 2.0;
    if stm > 0 {
        score = -score;
        result = 1.0 - result;
    }
    ChessBoard::from_raw(bbs, stm, score, result).expect("Binpack must be malformed!")
}

/// splitmix64, seeded from the clock (as bullet seeds its shuffle).
struct Rng(u64);

impl Rng {
    fn seeded() -> Self {
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;
        Self(t ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn shuffle<X>(&mut self, data: &mut [X]) {
        for i in (1..data.len()).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            data.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bullet::game::formats::bulletformat::BulletFormat;
    use sfbinpack::{
        CompressedTrainingDataEntryWriter,
        chess::{
            coords::Square,
            r#move::{Move, MoveType},
            piece::Piece,
            position::Position,
        },
    };

    #[test]
    fn next_file_reads_every_chunk_once_and_keeps_the_files_in_step() {
        let mut rng = Rng(7);
        // Three files of very different sizes, chunks of uneven size.
        let chunks: Vec<Vec<u64>> = [400usize, 150, 37]
            .iter()
            .map(|&n| (0..n).map(|_| 600 + rng.next() % 900).collect())
            .collect();
        let sizes: Vec<u64> = chunks.iter().map(|c| c.iter().sum()).collect();
        let largest: f64 = (0..3)
            .map(|i| *chunks[i].iter().max().unwrap() as f64 / sizes[i] as f64)
            .fold(0.0, f64::max);
        let mut next = [0usize; 3];
        let mut read = [0u64; 3];
        let mut done = [false; 3];
        while let Some(i) = next_file(&read, &sizes, &done) {
            if next[i] == chunks[i].len() {
                done[i] = true;
                continue;
            }
            read[i] += chunks[i][next[i]];
            next[i] += 1;
            let share: Vec<f64> = (0..3).map(|j| read[j] as f64 / sizes[j] as f64).collect();
            let hi = share.iter().cloned().fold(0.0, f64::max);
            let lo = share.iter().cloned().fold(1.0, f64::min);
            assert!(hi - lo <= largest + 1e-12, "files out of step: {share:?}");
        }
        assert_eq!(next, [400, 150, 37]);
        assert_eq!(read.to_vec(), sizes);
    }

    /// Writes `entries` positions, white to move, all scored `tag`.
    fn write_binpack(path: &std::path::Path, entries: usize, tag: i16) {
        let rows = [
            (
                "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                6,
                21,
            ),
            (
                "r1bqkbnr/pppppppp/2n5/8/8/5N2/PPPPPPPP/RNBQKB1R w KQkq - 2 2",
                1,
                18,
            ),
        ];
        let rows: Vec<_> = rows
            .iter()
            .map(|&(fen, from, to)| {
                (
                    Position::from_fen(fen).unwrap(),
                    Move::new(
                        Square::new(from),
                        Square::new(to),
                        MoveType::Normal,
                        Piece::NONE,
                    ),
                )
            })
            .collect();
        let mut w = CompressedTrainingDataEntryWriter::new(File::create(path).unwrap()).unwrap();
        for k in 0..entries {
            let (pos, mv) = rows[k % 2];
            w.write_entry(&TrainingDataEntry {
                pos,
                mv,
                score: tag,
                ply: 20,
                result: 0,
            })
            .unwrap();
        }
        w.flush_and_end();
    }

    const COUNTS: [usize; 3] = [600_000, 450_000, 150_000];

    fn test_files(name: &str) -> (std::path::PathBuf, Vec<String>) {
        let dir = std::env::temp_dir().join(format!("coach4-mixed-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths: Vec<String> = (0..3)
            .map(|i| {
                let p = dir.join(format!("m{i}.binpack"));
                write_binpack(&p, COUNTS[i], 100 * (i as i16 + 1));
                p.to_str().unwrap().to_string()
            })
            .collect();
        (dir, paths)
    }

    #[test]
    fn a_pass_reads_each_chunk_once_with_the_files_interleaved() {
        let (dir, paths) = test_files("pass");
        let sizes: Vec<u64> = paths
            .iter()
            .map(|p| std::fs::metadata(p).unwrap().len())
            .collect();
        let mut order = Vec::new();
        let mut entries = [0usize; 3];
        let mut bytes = [0u64; 3];
        assert!(read_pass(&paths, &sizes, |i, chunk| {
            bytes[i] += 8 + chunk.len() as u64;
            let mut r = ChunkReader::default();
            while r.has_next(&chunk) {
                r.next(&chunk);
                entries[i] += 1;
            }
            order.push(i);
            true
        }));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(entries, COUNTS, "every position once");
        assert_eq!(bytes.to_vec(), sizes, "every byte once");
        let n = order.len();
        assert!(n >= 30, "too few chunks ({n}) for the test to mean much");
        // Every quarter of the pass holds chunks of every file.
        for q in order.chunks(n.div_ceil(4)) {
            for f in 0..3 {
                assert!(
                    q.contains(&f),
                    "a quarter of the pass has no chunk of file {f}: {order:?}"
                );
            }
        }
    }

    #[test]
    fn trial_shuffle_is_independent_of_worker_completion_order() {
        let (dir, paths) = test_files("seeded");
        let refs: Vec<_> = paths.iter().map(String::as_str).collect();
        let sample = |threads, seed| {
            let reader = MixedBinpackLoader::with_buffer_positions(
                &refs, 128_000, threads, |_: &TrainingDataEntry| true,
            ).seeded(seed);
            let mut scores = Vec::new();
            reader.read_chunks(0, |batch| {
                scores.extend(batch.iter().map(|b| b.score()));
                scores.len() >= 256_000
            });
            scores
        };
        let expected = sample(1, 20261223);
        assert_eq!(expected, sample(6, 20261223));
        assert_ne!(expected, sample(6, 20261224));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_loader_mixes_the_files_all_through_each_pass() {
        let (dir, paths) = test_files("loader");
        let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
        let total: usize = COUNTS.iter().sum();
        let loader =
            MixedBinpackLoader::with_buffer_positions(&refs, 8_000, 4, |_: &TrainingDataEntry| {
                true
            });
        let mut tags = Vec::with_capacity(2 * total);
        loader.read_chunks(0, |batch| {
            tags.extend(batch.iter().map(|b| b.score() / 100 - 1));
            tags.len() >= 2 * total
        });
        std::fs::remove_dir_all(&dir).unwrap();
        // One chunk is about 1 MB, some 30,000 positions: the mix may run that
        // far ahead or behind, never more.
        let slack = 2 * 31_000;
        for pass in tags[..2 * total].chunks(total) {
            let mut seen = [0usize; 3];
            for (k, &t) in pass.iter().enumerate() {
                seen[t as usize] += 1;
                if k % 10_000 == 0 {
                    for f in 0..3 {
                        let want = (k + 1) * COUNTS[f] / total;
                        assert!(
                            seen[f].abs_diff(want) <= slack,
                            "file {f} at {k}: {} read, {want} expected",
                            seen[f]
                        );
                    }
                }
            }
            assert_eq!(seen, COUNTS, "each pass reads every position once");
        }
    }

    #[test]
    fn interleaving_leela_files_does_not_dilute_three_percent_selfplay() {
        use crate::{mix_reader::MixedReader, training::Rows};
        let (dir, paths) = test_files("quota");
        let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
        let leela =
            MixedBinpackLoader::with_buffer_positions(&refs, 8000, 2, |_: &TrainingDataEntry| true);
        let own = MixedBinpackLoader::with_buffer_positions(
            &refs[..1],
            8000,
            1,
            |_: &TrainingDataEntry| true,
        );
        let loader = MixedReader::new(Rows(leela, false), Rows(own, true), 0.03);
        let (mut total, mut count) = (0, 0);
        let mut sources = [false; 3];
        loader.read_chunks(0, |chunk| {
            for (board, personal) in chunk {
                if *personal {
                    count += 1;
                } else {
                    sources[(board.score() / 100 - 1) as usize] = true;
                }
            }
            total += chunk.len();
            assert_eq!(count, total * 3 / 100);
            total >= 4096 * 100
        });
        assert_eq!(sources, [true; 3]);
        assert_eq!(count, 12288);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Not a check: prints how fast both loaders deliver positions.
    /// cargo test --release mixed::tests::speed -- --ignored --nocapture
    #[test]
    #[ignore]
    fn speed() {
        let (dir, paths) = test_files("speed");
        let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
        let want = 6 * COUNTS.iter().sum::<usize>();
        let run = |name: &str, f: &dyn Fn(&mut dyn FnMut(&[ChessBoard]) -> bool)| {
            let t = std::time::Instant::now();
            let mut n = 0usize;
            f(&mut |b| {
                n += b.len();
                n >= want
            });
            let s = t.elapsed().as_secs_f64();
            println!(
                "{name}: {n} positions in {s:.2} s, {:.1} M/s",
                n as f64 / s / 1e6
            );
        };
        let filter = |e: &TrainingDataEntry| e.ply >= 16;
        let bullet_loader =
            bullet::value::loader::SfBinpackLoader::new_concat_multiple(&refs, 256, 6, filter);
        let mixed_loader = MixedBinpackLoader::new(&refs, 256, 6, filter);
        for _ in 0..2 {
            run("bullet concat", &|g| bullet_loader.read_chunks(0, |b| g(b)));
            run("mixed        ", &|g| mixed_loader.read_chunks(0, |b| g(b)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
