//! Isolated port of released Coach2 v2.0.0 search (opt-in `coach2-search`).
//!
//! Not the playing engine: this module reproduces Coach2's fixed-depth
//! search on top of the ported Coach2 evaluation so its behaviour can be
//! checked against the frozen JavaScript reference.
pub mod clock;
#[cfg(feature = "coach3-corrhist")]
pub mod corrhist;
#[cfg(feature = "coach3-king-safety")]
pub mod king_safety;
mod opening;
pub mod ordering;
pub mod pos;
pub mod search;
pub mod see;
pub mod tt;
#[macro_use]
pub mod tune;
pub mod uci;

pub use pos::{JsMove, Pos};
pub use search::{Options, RootMove, Search, SearchResult, Stats, DEFAULT_HASH_MB};

#[cfg(test)]
mod tests;
