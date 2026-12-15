#![forbid(unsafe_code)]

pub mod bench;
pub mod fixtures;
#[cfg(any(feature = "quiet-history", test))]
mod history;
pub mod lab;
pub mod position;
pub mod search;
pub mod uci;

pub const ENGINE_NAME: &str = concat!("Coach ", env!("CARGO_PKG_VERSION"));
pub const ENGINE_AUTHOR: &str = "Sir Slice";
