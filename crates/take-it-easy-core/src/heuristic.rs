//! Fast player: each line is worth its points times its odds of completion.

use std::array;

use crate::board::{LINE_COUNT, Line, line_length};
use crate::tile::AXIS_VALUES;
use crate::{Bag, Board, Cell, Tile};

const MAX_UNSEEN: usize = 27;
const MAX_DRAWS: usize = 19;
const MAX_COPIES: usize = 9;
const MAX_NEEDED: usize = 5;

/// Discount per missing tile: a line also competes with the others for cells.
const PATIENCE: f64 = 0.6;

fn binomial(total: usize, chosen: usize) -> f64 {
    if chosen > total {
        return 0.0;
    }
    (0..chosen).fold(1.0, |ways, index| {
        ways * (total - index) as f64 / (index + 1) as f64
    })
}

/// Odds of drawing at least `needed` of the `copies` wanted tiles, in `draws`
/// draws from `unseen` tiles.
#[must_use]
pub fn completion_odds(unseen: usize, draws: usize, copies: usize, needed: usize) -> f64 {
    if needed == 0 {
        return 1.0;
    }
    let favourable: f64 = (needed..=copies.min(draws))
        .map(|hits| binomial(copies, hits) * binomial(unseen - copies, draws - hits))
        .sum();
    favourable / binomial(unseen, draws)
}

fn table_index(unseen: usize, draws: usize, copies: usize, needed: usize) -> usize {
    ((unseen * (MAX_DRAWS + 1) + draws) * (MAX_COPIES + 1) + copies) * (MAX_NEEDED + 1) + needed
}

/// Player choosing the cell with the best immediate change in line worth.
#[derive(Debug, Clone)]
pub struct Heuristic {
    discounted_odds: Box<[f32]>,
}

impl Default for Heuristic {
    fn default() -> Self {
        let discounted_odds = (0..=MAX_UNSEEN)
            .flat_map(|unseen| (0..=MAX_DRAWS).map(move |draws| (unseen, draws)))
            .flat_map(|(unseen, draws)| (0..=MAX_COPIES).map(move |copies| (unseen, draws, copies)))
            .flat_map(|(unseen, draws, copies)| {
                (0..=MAX_NEEDED).map(move |needed| {
                    if draws > unseen || copies > unseen {
                        return 0.0;
                    }
                    let odds = completion_odds(unseen, draws, copies, needed);
                    (odds * PATIENCE.powf(needed as f64)) as f32
                })
            })
            .collect();
        Self { discounted_odds }
    }
}

impl Heuristic {
    /// Best cell for `tile`, already removed from `bag`; `None` on a full board.
    #[must_use]
    pub fn choose(&self, board: &Board, bag: &Bag, tile: Tile) -> Option<Cell> {
        let draws = board.empty_count().checked_sub(1)?;
        let values = tile.values();
        let empty_worths: [[f32; 3]; 3] = array::from_fn(|axis| {
            array::from_fn(|extra| self.empty_line_worth(axis, extra as u8 + 3, bag, draws))
        });
        let changes: [f32; LINE_COUNT] = array::from_fn(|index| {
            let (axis, length) = (index / 5, line_length(index));
            let worth = |line: Line| match line {
                Line::Empty => empty_worths[axis][usize::from(length) - 3],
                Line::Held { value, missing } => self.worth(value, missing, length, bag, draws),
                Line::Broken => 0.0,
            };
            match board.lines()[index] {
                Line::Broken | Line::Held { missing: 0, .. } => 0.0,
                line => worth(line.with(values[axis], length)) - worth(line),
            }
        });
        board
            .empty_cells()
            .map(|cell| (cell, cell.lines().iter().map(|&line| changes[line]).sum()))
            .reduce(|best: (Cell, f32), other| if other.1 > best.1 { other } else { best })
            .map(|(cell, _)| cell)
    }

    fn empty_line_worth(&self, axis: usize, length: u8, bag: &Bag, draws: usize) -> f32 {
        AXIS_VALUES[axis]
            .iter()
            .map(|&value| self.worth(value, length, length, bag, draws))
            .fold(0.0, f32::max)
    }

    fn worth(&self, value: u8, missing: u8, length: u8, bag: &Bag, draws: usize) -> f32 {
        let odds = self.discounted_odds
            [table_index(bag.len(), draws, bag.copies(value), usize::from(missing))];
        f32::from(value) * f32::from(length) * odds
    }
}
