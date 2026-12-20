use sfbinpack::chess::{r#move::MoveType, piecetype::PieceType};
use sfbinpack::{ChunkReader, TrainingDataEntry};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
};
fn chunks(file: &mut File) -> io::Result<Vec<u64>> {
    let size = file.metadata()?.len();
    let mut offsets = Vec::new();
    let mut offset = 0u64;
    while offset < size {
        file.seek(SeekFrom::Start(offset))?;
        let mut header = [0u8; 8];
        file.read_exact(&mut header)?;
        if &header[..4] != b"BINP" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad BINP header",
            ));
        }
        let len = u32::from_le_bytes(header[4..].try_into().unwrap()) as u64;
        let next = offset
            .checked_add(8 + len)
            .filter(|&n| n <= size && n > offset + 8)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "truncated/empty BINP chunk")
            })?;
        offsets.push(offset);
        offset = next;
    }
    Ok(offsets)
}
fn quiet(e: &TrainingDataEntry) -> bool {
    if !(e.ply >= 16
        && e.score.unsigned_abs() <= 10000
        && !e.pos.is_checked(e.pos.side_to_move())
        && e.mv.mtype() == MoveType::Normal
        && e.pos.piece_at(e.mv.to()).piece_type() == PieceType::None)
    {
        return false;
    }
    if e.pos.piece_at(e.mv.from()).piece_type() == PieceType::Pawn {
        let uci = e.mv.as_uci();
        if uci.as_bytes()[0] != uci.as_bytes()[2] {
            return false;
        }
    }
    true
}
fn random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut x = *state;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn spread(path: &str, count: usize) -> io::Result<()> {
    if count == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "positions must be positive",
        ));
    }
    let mut file = File::open(path)?;
    let offsets = chunks(&mut file)?;
    if offsets.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "no chunks"));
    }
    let segments = count.div_ceil(32).clamp(1, 128).min(offsets.len());
    let mut state = 0x436f616368u64;
    let mut total = 0;
    println!("fen\tstm_score\tply\tstm_result\tchunk_index\tchunk_offset\tentry_index");
    for segment in 0..segments {
        let index = if segments == 1 {
            offsets.len() / 2
        } else {
            segment * (offsets.len() - 1) / (segments - 1)
        };
        let quota = count / segments + usize::from(segment < count % segments);
        file.seek(SeekFrom::Start(offsets[index]))?;
        let mut chunk = Vec::new();
        sfbinpack::read_chunk_into(&mut file, &mut chunk).map_err(io::Error::other)?;
        let mut reader = ChunkReader::default();
        let mut kept: Vec<(TrainingDataEntry, u64)> = Vec::new();
        let mut eligible = 0u64;
        let mut entry_index = 0u64;
        while reader.has_next(&chunk) {
            let e = reader.next(&chunk);
            entry_index += 1;
            if !quiet(&e) {
                continue;
            }
            eligible += 1;
            if kept.len() < quota {
                kept.push((e, entry_index));
            } else {
                let chosen = (random(&mut state) % eligible) as usize;
                if chosen < quota {
                    kept[chosen] = (e, entry_index);
                }
            }
        }
        kept.sort_by_key(|(_, i)| *i);
        for (e, i) in kept {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                e.pos.fen().expect("FEN"),
                e.score,
                e.ply,
                e.result,
                index,
                offsets[index],
                i
            );
            total += 1;
        }
        eprintln!(
            "sampled segment {}/{}; positions={total}",
            segment + 1,
            segments
        );
    }
    if total < count {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "insufficient quiet positions in selected chunks",
        ));
    }
    eprintln!(
        "SPREAD_DONE positions={total} total_chunks={} selected_chunks={segments}",
        offsets.len()
    );
    Ok(())
}
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.get(1).is_some_and(|a| a == "--spread") {
        spread(
            &args[0],
            args.get(2)
                .expect("positions")
                .parse()
                .expect("positive positions"),
        )
        .expect("spread sample");
        return;
    }
    let bytes = fs::read(args.first().expect("binpack prefix")).expect("read prefix");
    assert_eq!(&bytes[..4], b"BINP");
    let mut reader = ChunkReader::default();
    let chunk = &bytes[8..];
    println!("fen\tstm_score\tply\tstm_result\tquiet");
    for _ in 0..64 {
        assert!(reader.has_next(chunk));
        let e = reader.next(chunk);
        println!(
            "{}\t{}\t{}\t{}\t{}",
            e.pos.fen().expect("FEN"),
            e.score,
            e.ply,
            e.result,
            quiet(&e)
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexes_all_chunk_headers_and_refuses_truncated_payload() {
        let mut bytes = Vec::new();
        for n in [3u32, 7, 2] {
            bytes.extend(b"BINP");
            bytes.extend(n.to_le_bytes());
            bytes.extend(vec![0; n as usize]);
        }
        let dir = env::temp_dir().join(format!("coach-chunk-index-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("chunks.bin");
        fs::write(&path, &bytes).unwrap();
        assert_eq!(
            chunks(&mut File::open(&path).unwrap()).unwrap(),
            vec![0, 11, 26]
        );
        bytes.pop();
        fs::write(&path, bytes).unwrap();
        assert!(chunks(&mut File::open(&path).unwrap()).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
