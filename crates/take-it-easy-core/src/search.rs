//! Strong player: tries every cell and plays the rest of the game many times.

use std::num::NonZeroU32;

use crate::{Bag, Board, Cell, Heuristic, SplitMix64, Tile};

/// With this many free cells or fewer, the exact value replaces simulations.
const EXACT_FREE_CELLS: usize = 4;

/// Expected final score when the drawn tile goes to `cell`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// Cell receiving the tile.
    pub cell: Cell,
    /// Mean final score from there.
    pub expected_score: f64,
}

/// Player simulating the rest of the game with a [`Heuristic`].
#[derive(Debug, Clone)]
pub struct Search {
    heuristic: Heuristic,
    simulations: NonZeroU32,
}

impl Search {
    /// Search running `simulations` games per candidate cell.
    #[must_use]
    pub fn new(heuristic: Heuristic, simulations: NonZeroU32) -> Self {
        Self {
            heuristic,
            simulations,
        }
    }

    /// Best cell for `tile`, already removed from `bag`; `None` on a full board.
    pub fn choose(
        &self,
        board: &Board,
        bag: &Bag,
        tile: Tile,
        random: &mut SplitMix64,
    ) -> Option<Cell> {
        self.estimates(board, bag, tile, random)
            .into_iter()
            .max_by(|left, right| left.expected_score.total_cmp(&right.expected_score))
            .map(|best| best.cell)
    }

    /// Expected final score of every free cell for `tile`, already removed from `bag`.
    ///
    /// All cells face the same simulated draws, so their differences are
    /// more precise than the scores themselves.
    pub fn estimates(
        &self,
        board: &Board,
        bag: &Bag,
        tile: Tile,
        random: &mut SplitMix64,
    ) -> Vec<Estimate> {
        let candidates: Vec<(Cell, Board)> = board
            .empty_cells()
            .map(|cell| (cell, board.covered(cell, tile)))
            .collect();
        if candidates.len() <= EXACT_FREE_CELLS {
            return candidates
                .into_iter()
                .map(|(cell, placed)| Estimate {
                    cell,
                    expected_score: f64::from(placed.score()) + expected_final_gain(&placed, bag),
                })
                .collect();
        }
        let mut totals = vec![0_u32; candidates.len()];
        for _ in 0..self.simulations.get() {
            let draws = bag.shuffled(random);
            for (total, (_, placed)) in totals.iter_mut().zip(&candidates) {
                *total += self.simulated_score(*placed, *bag, &draws);
            }
        }
        candidates
            .into_iter()
            .zip(totals)
            .map(|((cell, _), total)| Estimate {
                cell,
                expected_score: f64::from(total) / f64::from(self.simulations.get()),
            })
            .collect()
    }

    fn simulated_score(&self, board: Board, bag: Bag, draws: &[Tile]) -> u32 {
        draws
            .iter()
            .try_fold((board, bag), |(board, bag), &tile| {
                let bag = bag.without(tile).ok_or(board)?;
                let cell = self.heuristic.choose(&board, &bag, tile).ok_or(board)?;
                Ok((board.covered(cell, tile), bag))
            })
            .map_or_else(|full: Board| full.score(), |(board, _)| board.score())
    }
}

/// Mean extra points under perfect play, before the next draw.
///
/// The cost grows factorially with the free cells: keep it for endgames.
#[must_use]
pub fn expected_final_gain(board: &Board, bag: &Bag) -> f64 {
    if board.empty_count() == 0 || bag.is_empty() {
        return 0.0;
    }
    let total: f64 = bag
        .tiles()
        .filter_map(|tile| Some((tile, bag.without(tile)?)))
        .map(|(tile, left)| {
            board
                .empty_cells()
                .map(|cell| {
                    let placed = board.covered(cell, tile);
                    f64::from(placed.score() - board.score()) + expected_final_gain(&placed, &left)
                })
                .fold(0.0, f64::max)
        })
        .sum();
    total / bag.len() as f64
}
