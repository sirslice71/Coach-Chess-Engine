use coach_engine::bench;

#[test]
fn benchmark_emits_separate_perft_and_search_rows() {
    let mut bytes = Vec::new();
    bench::run(1, &mut bytes).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 13);
    assert_eq!(lines[0], "kind\tid\tdepth\tnodes\tms\tnps\tbestmove\tscore");
    for line in &lines[1..] {
        let columns: Vec<_> = line.split('\t').collect();
        assert_eq!(columns.len(), 8);
        assert!(matches!(columns[0], "perft" | "search"));
        assert!(columns[3].parse::<u64>().unwrap() > 0);
        assert!(columns[4].parse::<f64>().unwrap() >= 0.0);
        if columns[0] == "search" {
            assert_ne!(columns[6], "0000");
        }
    }
}

#[test]
fn benchmark_rejects_unbounded_or_invalid_depths() {
    assert!(bench::run(0, &mut Vec::new()).is_err());
    assert!(bench::run(11, &mut Vec::new()).is_err());
}
