#![forbid(unsafe_code)]

pub mod bench;
#[cfg(feature = "coach2-eval")]
pub mod coach2_eval;
#[cfg(feature = "coach2-search")]
pub mod coach2_search;
#[cfg(any(feature = "static-eval-cache", test))]
mod eval_cache;
pub mod fixtures;
#[cfg(any(feature = "quiet-history", test))]
mod history;
pub mod lab;
#[cfg(feature = "coach4-nnue")]
pub mod nnue;
#[cfg(feature = "coach4-nnue")]
pub mod nnue_uci;
#[cfg(any(feature = "lazy-ordering", test))]
mod picker;
pub mod position;
pub mod search;
pub mod uci;

pub const ENGINE_NAME: &str = concat!("Coach ", env!("CARGO_PKG_VERSION"));
pub const ENGINE_AUTHOR: &str = "Sir Slice";

#[cfg(feature = "coach4-datagen")]
pub mod datagen;
