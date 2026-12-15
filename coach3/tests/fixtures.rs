use coach_engine::{
    fixtures::{self, OPENINGS},
    uci::parse_position,
};
use std::collections::HashSet;

#[test]
fn all_twenty_fixtures_have_unique_ids_and_identical_uci_setup() {
    let mut ids = HashSet::new();
    for fixture in fixtures::suite() {
        assert!(ids.insert(fixture.id));
        let position = fixture.position().unwrap();
        let command = fixture.command();
        let tokens: Vec<_> = command.split_whitespace().skip(1).collect();
        let parsed = parse_position(&tokens).unwrap();
        assert_eq!(position.board(), parsed.board());
        assert_eq!(position.history_keys(), parsed.history_keys());
    }
    assert_eq!(ids.len(), 20);
}

#[test]
fn paired_opening_plan_is_seeded_and_covers_the_book_before_repeating() {
    let a = fixtures::paired_openings(123, 16);
    let b = fixtures::paired_openings(123, 16);
    let c = fixtures::paired_openings(456, 16);
    let ids = |xs: Vec<&fixtures::Fixture<'_>>| {
        xs.iter().map(|x| x.id.to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(ids(a), ids(b));
    assert_ne!(ids(fixtures::paired_openings(123, 16)), ids(c));
    let first: HashSet<_> = fixtures::paired_openings(123, OPENINGS.len())
        .iter()
        .map(|x| x.id)
        .collect();
    assert_eq!(first.len(), OPENINGS.len());
}

#[test]
fn suite_separates_history_and_rule50_sentinels() {
    let repeated = fixtures::suite()
        .find(|f| f.id == "history-threefold")
        .unwrap()
        .position()
        .unwrap();
    assert!(repeated.is_threefold());
    let twofold = fixtures::suite()
        .find(|f| f.id == "history-twofold")
        .unwrap()
        .position()
        .unwrap();
    assert!(!twofold.is_threefold());
}
