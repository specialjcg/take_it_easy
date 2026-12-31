//! Tiles not drawn yet.

use crate::{SplitMix64, Tile};

/// The tiles still unseen, with the remaining copies of each value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bag {
    unseen: [bool; 27],
    copies: [u8; 10],
    len: usize,
}

impl Default for Bag {
    fn default() -> Self {
        Self {
            unseen: [true; 27],
            copies: [9; 10],
            len: 27,
        }
    }
}

impl Bag {
    /// The bag once `tile` is drawn, or `None` if it was already drawn.
    #[must_use]
    pub fn without(mut self, tile: Tile) -> Option<Self> {
        if !self.unseen[tile.rank()] {
            return None;
        }
        self.unseen[tile.rank()] = false;
        self.len -= 1;
        for value in tile.values() {
            self.copies[usize::from(value)] -= 1;
        }
        Some(self)
    }

    /// Unseen tiles, in a fixed order.
    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        Tile::all().filter(|tile| self.unseen[tile.rank()])
    }

    /// Unseen tiles in random order.
    #[must_use]
    pub fn shuffled(&self, random: &mut SplitMix64) -> Vec<Tile> {
        let mut tiles: Vec<Tile> = self.tiles().collect();
        for index in (1..tiles.len()).rev() {
            tiles.swap(index, random.below(index + 1));
        }
        tiles
    }

    /// Number of unseen tiles showing `value`.
    #[must_use]
    pub fn copies(&self, value: u8) -> usize {
        usize::from(self.copies[usize::from(value)])
    }

    /// Number of unseen tiles.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether every tile was drawn.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
