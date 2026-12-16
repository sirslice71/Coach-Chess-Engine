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

#[test]
fn suite_exports_tt_partitions_and_zeroes_them_without_instrumentation() {
    let mut bytes = Vec::new();
    bench::run_suite(2, cfg!(feature = "profile"), &mut bytes).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let mut lines = text.lines();
    let columns: Vec<_> = lines.next().unwrap().split('\t').collect();
    let index = |name| columns.iter().position(|&column| column == name).unwrap();
    let mut total_probes = 0;
    let mut total_source_masks = 0;
    let mut rows = 0;
    for line in lines {
        rows += 1;
        let values: Vec<_> = line.split('\t').collect();
        assert_eq!(values.len(), columns.len());
        let value = |name| values[index(name)].parse::<u64>().unwrap();
        let probes = value("ttp_probes");
        assert!(value("ttord_main_sorts") <= value("order_calls"));
        assert!(value("ttord_main_moves") <= value("order_keys"));
        assert!(value("ttord_tt_first_eligible") <= value("ttord_main_sorts"));
        assert!(value("ttord_tt_first_cutoffs") <= value("ttord_tt_first_eligible"));
        assert!(value("ttord_root_eligible") <= value("ttord_tt_first_eligible"));
        assert!(value("ttord_root_cutoffs") <= value("ttord_tt_first_cutoffs"));
        assert!(value("ttord_null_eligible") <= value("ttord_tt_first_eligible"));
        assert!(value("ttord_null_cutoffs") <= value("ttord_tt_first_cutoffs"));
        assert!(value("ttord_tt_first_tail_keys") >= value("ttord_tt_first_cutoffs"));
        if !cfg!(all(
            feature = "profile",
            not(feature = "reference-ordering")
        )) {
            assert_eq!(
                [
                    "ttord_main_sorts",
                    "ttord_main_moves",
                    "ttord_tt_first_eligible",
                    "ttord_tt_first_cutoffs",
                    "ttord_tt_first_tail_keys",
                    "ttord_root_eligible",
                    "ttord_root_cutoffs",
                    "ttord_root_tail_keys",
                    "ttord_null_eligible",
                    "ttord_null_cutoffs",
                ]
                .into_iter()
                .map(value)
                .sum::<u64>(),
                0
            );
        }
        assert!(value("tt_entries").is_power_of_two());
        assert_eq!(
            value("tt_table_bytes"),
            value("tt_entries") * value("tt_entry_bytes")
        );
        if cfg!(feature = "tt-compact") {
            assert!(value("tt_entry_bytes") < value("tt_reference_entry_bytes"));
        } else {
            assert_eq!(value("tt_entry_bytes"), value("tt_reference_entry_bytes"));
        }
        assert!(value("q_pawn_maps") <= value("q_source_masks"));
        assert!(value("q_pawn_maps") <= value("q_pawn_origins"));
        assert!(value("q_pawn_origins") <= 64 * value("q_pawn_maps"));
        if !cfg!(all(feature = "profile", feature = "q-pawn-source")) {
            assert_eq!(value("q_pawn_maps") + value("q_pawn_origins"), 0);
        }
        let scratch_fields = [
            "scratch_sorts",
            "scratch_small_sorts",
            "scratch_large_sorts",
            "scratch_moves",
            "scratch_small_moves",
            "scratch_large_moves",
            "scratch_logical_scratch_slots",
        ];
        if cfg!(all(
            feature = "packed-ordering",
            feature = "profile",
            not(feature = "reference-ordering")
        )) {
            assert_eq!(
                value("scratch_sorts"),
                value("scratch_small_sorts") + value("scratch_large_sorts")
            );
            assert_eq!(
                value("scratch_moves"),
                value("scratch_small_moves") + value("scratch_large_moves")
            );
            assert_eq!(
                value("scratch_logical_scratch_slots"),
                value("scratch_small_sorts") * 16 + value("scratch_large_sorts") * 256
            );
            assert!(value("scratch_sorts") <= value("order_calls"));
            if !cfg!(feature = "lazy-ordering") {
                assert_eq!(value("scratch_moves"), value("order_keys"));
            }
            if !cfg!(feature = "packed-small-scratch") {
                assert_eq!(value("scratch_small_sorts"), 0);
                assert_eq!(
                    value("scratch_logical_scratch_slots"),
                    value("scratch_sorts") * 256
                );
            }
        } else {
            assert_eq!(scratch_fields.into_iter().map(value).sum::<u64>(), 0);
        }
        let aspiration_fields = [
            "asp_direct_requests",
            "asp_direct_interruptions",
            "asp_narrow_attempts",
            "asp_narrow_interruptions",
            "asp_window_successes",
            "asp_fail_lows",
            "asp_fail_highs",
            "asp_full_researches",
            "asp_research_interruptions",
            "asp_reported_iterations",
        ];
        if cfg!(all(feature = "aspiration", feature = "profile")) {
            assert_eq!(value("asp_reported_iterations"), value("depth"));
            assert_eq!(
                value("asp_direct_requests") - value("asp_direct_interruptions")
                    + value("asp_window_successes")
                    + value("asp_full_researches")
                    - value("asp_research_interruptions"),
                value("asp_reported_iterations")
            );
            assert_eq!(
                value("asp_narrow_attempts"),
                value("asp_narrow_interruptions")
                    + value("asp_window_successes")
                    + value("asp_fail_lows")
                    + value("asp_fail_highs")
            );
            assert_eq!(
                value("asp_full_researches"),
                value("asp_fail_lows") + value("asp_fail_highs")
            );
        } else {
            assert_eq!(aspiration_fields.into_iter().map(value).sum::<u64>(), 0);
        }
        assert_eq!(
            value("eval_computations") + value("eval_cache_hits"),
            value("eval_calls")
        );
        assert_eq!(
            value("eval_cache_bytes") > 0,
            cfg!(feature = "static-eval-cache")
        );
        assert!(value("eval_cache_bytes") <= 1024 * 1024);
        if cfg!(feature = "static-eval-cache") {
            assert_eq!(value("eval_cache_misses"), value("eval_computations"));
        } else {
            assert_eq!(value("eval_cache_hits") + value("eval_cache_misses"), 0);
        }
        total_probes += probes;
        total_source_masks += value("q_source_masks");
        assert!(value("q_source_empty") <= value("q_source_masks"));
        assert_eq!(
            probes,
            [
                "ttp_empty",
                "ttp_collisions",
                "ttp_root_hits",
                "ttp_depth_rejected",
                "ttp_exact_cutoffs",
                "ttp_lower_cutoffs",
                "ttp_upper_cutoffs",
                "ttp_bound_rejected",
            ]
            .into_iter()
            .map(value)
            .sum::<u64>()
        );
        assert_eq!(
            value("ttp_stores"),
            value("ttp_empty_stores")
                + value("ttp_same_key_stores")
                + value("ttp_collision_stores")
        );
    }
    assert_eq!(rows, 20);
    assert_eq!(total_probes > 0, cfg!(feature = "profile"));
    assert_eq!(
        total_source_masks > 0,
        cfg!(all(feature = "profile", feature = "q-source-mask"))
    );
}

#[test]
fn king_suite_is_separate_legal_fixed_history_corpus_and_rejects_invalid_depths() {
    assert!(bench::run_king_suite(0, false, &mut Vec::new()).is_err());
    assert!(bench::run_king_suite(7, false, &mut Vec::new()).is_err());
    if !cfg!(feature = "profile") {
        assert!(bench::run_king_suite(1, true, &mut Vec::new()).is_err());
    }
    let mut bytes = Vec::new();
    bench::run_king_suite(1, cfg!(feature = "profile"), &mut bytes).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let mut lines = text.lines();
    let header: Vec<_> = lines.next().unwrap().split('\t').collect();
    let index = |name| header.iter().position(|&field| field == name).unwrap();
    let rows: Vec<_> = lines.collect();
    assert_eq!(rows.len(), 10);
    for (fixture, line) in coach_engine::fixtures::KING_ORDER.iter().zip(rows) {
        let values: Vec<_> = line.split('\t').collect();
        assert_eq!(values.len(), header.len());
        assert_eq!(values[index("id")], fixture.id);
        let position = fixture.position().unwrap();
        let best = coach_engine::position::parse_move(position.board(), values[index("bestmove")])
            .unwrap();
        let mut board = position.board().clone();
        let mut first = true;
        for text in values[index("pv")].split_whitespace() {
            let mv = coach_engine::position::parse_move(&board, text).unwrap();
            if first {
                assert_eq!(mv, best);
                first = false;
            }
            board.play_unchecked(mv);
        }
        assert!(!first);
    }
}
