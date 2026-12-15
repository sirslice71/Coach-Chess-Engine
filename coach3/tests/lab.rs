use coach_engine::{
    fixtures,
    lab::{parse_info, Client},
};
use std::{path::Path, process::Command};

#[test]
fn parser_uses_exact_completed_scores_and_rejects_bound_rows() {
    assert_eq!(
        parse_info("info depth 3 score cp -45 nodes 123 time 1 pv e2e4 e7e5"),
        Some((3, 123, "cp -45".into(), "e2e4 e7e5".into()))
    );
    assert_eq!(
        parse_info("info depth 4 score mate 2 nodes 30 pv g6g7")
            .unwrap()
            .2,
        "mate 2"
    );
    assert!(parse_info("info depth 3 score cp 0 upperbound nodes 123").is_none());
    assert!(parse_info("info string depth 2").is_none());
    assert!(parse_info("info depth bad score cp 0 nodes 5").is_none());
}

#[test]
fn client_repeats_a_cold_search_and_handles_history_fixtures() {
    let mut client = Client::open(Path::new(env!("CARGO_BIN_EXE_coach")), 1).unwrap();
    let fixture = &fixtures::OPENINGS[0];
    let a = client.search(fixture, 2).unwrap().0;
    let b = client.search(fixture, 2).unwrap().0;
    assert_eq!(a, b);
    let repeated = fixtures::suite()
        .find(|f| f.id == "history-threefold")
        .unwrap();
    assert_eq!(client.search(repeated, 1).unwrap().0.score, "cp 0");
}

#[test]
fn reference_client_can_independently_verify_a_single_legal_root_move() {
    let mut client = Client::open(Path::new(env!("CARGO_BIN_EXE_coach")), 1).unwrap();
    let start = fixtures::suite().find(|f| f.id == "startpos").unwrap();
    assert_eq!(
        client
            .search_restricted(start, 2, "h2h3")
            .unwrap()
            .0
            .best_move,
        "h2h3"
    );
    assert!(client.search_restricted(start, 2, "e2e5").is_err());
    assert_eq!(client.search(start, 2).unwrap().0.depth, 2);
}

#[test]
fn opening_export_is_seeded_valid_epd_and_never_launches_matches() {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_coach-lab"))
            .args(["openings", "--seed", "123", "--pairs", "10"])
            .output()
            .unwrap()
    };
    let a = run();
    let b = run();
    assert!(a.status.success());
    assert_eq!(a.stdout, b.stdout);
    let text = String::from_utf8(a.stdout).unwrap();
    assert_eq!(text.lines().count(), 10);
    for line in text.lines() {
        let fields: Vec<_> = line.split_whitespace().take(4).collect();
        assert_eq!(fields.len(), 4);
        format!("{} 0 1", fields.join(" "))
            .parse::<cozy_chess::Board>()
            .unwrap();
        assert!(line.contains(" id \""));
    }
}
