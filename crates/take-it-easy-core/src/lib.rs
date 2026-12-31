//! Pure rules and players for Take It Easy: no I/O, randomness injected.

mod bag;
mod board;
mod heuristic;
mod random;
mod search;
mod tile;

pub use bag::Bag;
pub use board::{Board, Cell, PlaceError};
pub use heuristic::{Heuristic, completion_odds};
pub use random::SplitMix64;
pub use search::{Estimate, Search, expected_final_gain};
pub use tile::{InvalidTile, Tile};
