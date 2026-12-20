use std::{env, fs};
fn main() {
    let bytes = fs::read(env::args().nth(1).expect("binpack prefix")).expect("read prefix");
    assert_eq!(&bytes[..4], b"BINP");
    let mut reader = sfbinpack::ChunkReader::default();
    let chunk = &bytes[8..];
    println!("fen\tstm_score\tply\tstm_result");
    for _ in 0..64 {
        assert!(reader.has_next(chunk));
        let entry = reader.next(chunk);
        println!(
            "{}\t{}\t{}\t{}",
            entry.pos.fen().expect("FEN"),
            entry.score,
            entry.ply,
            entry.result
        );
    }
}
