//! UCI glue for the Coach 4.0 NNUE (`coach4-nnue` feature): the `EvalFile`
//! option and an `eval` debug command.
use std::sync::Arc;

use crate::coach2_search::Search;
use crate::nnue::Network;

/// `EvalFile` values that mean "no net: use the hand-written evaluation".
const NONE_NAMES: [&str; 3] = ["", "<empty>", "none"];
/// `EvalFile` value for the net built into the executable.
pub const EMBEDDED_NAME: &str = "<embedded>";

#[cfg(feature = "coach4-nnue-embed")]
static EMBEDDED: &[u8] = include_bytes!(env!("COACH4_EVALFILE"));

/// The `EvalFile` default shown by `uci`.
pub fn default_name() -> &'static str {
    if cfg!(feature = "coach4-nnue-embed") {
        EMBEDDED_NAME
    } else {
        "<empty>"
    }
}

/// The net a new session starts with.
pub fn default_network() -> Option<Arc<Network>> {
    #[cfg(feature = "coach4-nnue-embed")]
    {
        let net = Network::from_bytes(EMBEDDED, EMBEDDED_NAME).expect("embedded net is valid");
        Some(Arc::new(net))
    }
    #[cfg(not(feature = "coach4-nnue-embed"))]
    {
        None
    }
}

/// `setoption name EvalFile value <path>`.
pub fn set_eval_file(search: &mut Search, value: &str) -> Vec<String> {
    let value = value.trim().trim_matches('"');
    if NONE_NAMES.iter().any(|n| value.eq_ignore_ascii_case(n)) {
        search.set_network(None);
        search.forget_evaluation();
        return vec!["info string EvalFile off: hand-written evaluation".to_string()];
    }
    let loaded = if value == EMBEDDED_NAME {
        default_network().ok_or_else(|| "no net is built into this executable".to_string())
    } else {
        Network::load(value).map(Arc::new).map_err(|e| e.0)
    };
    match loaded {
        Ok(net) => {
            // Scripts read "(768 -> H)x2 -> 1, QB n"; a bucket net adds its count after.
            let buckets = if net.buckets() > 1 {
                format!(", {} output buckets", net.buckets())
            } else {
                String::new()
            };
            let line = format!(
                "info string EvalFile {} loaded: (768 -> {})x2 -> 1, QB {}{buckets}",
                net.label,
                net.hidden(),
                net.qb()
            );
            search.set_network(Some(net));
            search.forget_evaluation();
            vec![line]
        }
        Err(error) => vec![format!(
            "info string EvalFile rejected ({error}); keeping the previous evaluation"
        )],
    }
}

/// `eval`: the current position's NNUE score (side to move, incremental and
/// from scratch) and the hand-written score, for checking a net.
pub fn eval_lines(search: &Search) -> Vec<String> {
    let pos = &search.pos;
    let board = pos.board();
    // The hand-written score as search uses it, king safety included.
    #[allow(unused_mut)]
    let mut classical = crate::coach2_eval::evaluate(board).total;
    #[cfg(feature = "coach3-king-safety")]
    if search.king_safety() {
        classical += crate::coach2_search::king_safety::white_relative(board);
    }
    let classical_stm = if pos.white_to_move() {
        classical
    } else {
        -classical
    };
    match (search.network(), pos.nnue_eval()) {
        (Some(net), Some(incremental)) => {
            let scratch = net.evaluate_board(board);
            vec![format!(
                "info string eval nnue {incremental} scratch {scratch} classical {classical_stm} (side to move, cp) net {} fen {board}",
                net.label
            )]
        }
        _ => vec![format!(
            "info string eval nnue none classical {classical_stm} (side to move, cp) fen {board}"
        )],
    }
}
