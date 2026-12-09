//! Client log tailing and event parsing for Ghoul.
//!
//! Parsing is a pure function so it can be tested without a running client.
#![forbid(unsafe_code)]

mod event;
mod tail;

pub use event::{ActivityEvent, JobId, PlaceId, parse_line};
pub use tail::{LogTail, TailError, TailHandle};
