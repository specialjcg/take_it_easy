//! Bridge between the server's board types and the simulation player.

use std::num::NonZeroU32;
use std::sync::LazyLock;

use take_it_easy_core::{Bag, Board, Cell, Heuristic, Search, SplitMix64};

use crate::game::plateau::Plateau;
use crate::game::tile::Tile;

/// Games simulated per free cell. More than 600 brings no measurable gain.
const SIMULATIONS: NonZeroU32 = NonZeroU32::new(600).unwrap();
const EMPTY: Tile = Tile(0, 0, 0);

static SEARCH: LazyLock<Search> = LazyLock::new(|| Search::new(Heuristic::default(), SIMULATIONS));

/// Cell picked for a tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub position: usize,
    pub expected_score: f64,
    pub candidates: usize,
}

/// Best cell for `tile`, without blocking the async runtime.
/// `None` when the board is full or holds an impossible set of tiles.
pub async fn choose_position_async(plateau: &Plateau, tile: &Tile) -> Option<Choice> {
    let (plateau, tile, seed) = (plateau.clone(), *tile, rand::random());
    tokio::task::spawn_blocking(move || choose_position(&plateau, &tile, seed))
        .await
        .unwrap_or_else(|error| {
            log::error!("simulation player failed: {error}");
            None
        })
}

fn choose_position(plateau: &Plateau, tile: &Tile, seed: u64) -> Option<Choice> {
    let (board, bag) = parse_position(plateau)?;
    let tile = parse_tile(tile)?;
    let bag = bag.without(tile)?;
    let estimates = SEARCH.estimates(&board, &bag, tile, &mut SplitMix64::new(seed));
    let best = estimates
        .iter()
        .max_by(|left, right| left.expected_score.total_cmp(&right.expected_score))?;
    Some(Choice {
        position: best.cell.index(),
        expected_score: best.expected_score,
        candidates: estimates.len(),
    })
}

fn parse_position(plateau: &Plateau) -> Option<(Board, Bag)> {
    plateau
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| **tile != EMPTY)
        .try_fold((Board::default(), Bag::default()), |(board, bag), (index, tile)| {
            let tile = parse_tile(tile)?;
            Some((board.place(Cell::new(index)?, tile).ok()?, bag.without(tile)?))
        })
}

fn parse_tile(tile: &Tile) -> Option<take_it_easy_core::Tile> {
    let code = u16::try_from(tile.0 * 100 + tile.1 * 10 + tile.2).ok()?;
    take_it_easy_core::Tile::from_code(code).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::create_deck::create_deck;
    use crate::game::plateau::create_plateau_empty;
    use crate::scoring::scoring::result;

    fn plateau_with(moves: &[(usize, Tile)]) -> Plateau {
        let mut plateau = create_plateau_empty();
        for &(position, tile) in moves {
            plateau.tiles[position] = tile;
        }
        plateau
    }

    #[test]
    fn server_and_core_boards_score_alike() {
        for seed in 0..200 {
            let mut random = SplitMix64::new(seed);
            let mut tiles = create_deck().tiles;
            for index in (1..tiles.len()).rev() {
                tiles.swap(index, random.below(index + 1));
            }
            // Sorting on one value makes completed lines frequent.
            match seed % 4 {
                0 => tiles.sort_by_key(|tile| tile.0),
                1 => tiles.sort_by_key(|tile| tile.1),
                2 => tiles.sort_by_key(|tile| tile.2),
                _ => {}
            }
            let plateau = Plateau { tiles: tiles[..19].to_vec() };

            let (board, _) = parse_position(&plateau).expect("valid plateau");

            assert_eq!(i64::from(board.score()), i64::from(result(&plateau)), "seed {seed}");
        }
    }

    #[test]
    fn endgame_tile_completes_the_column_of_nines() {
        let (nines, others): (Vec<Tile>, Vec<Tile>) =
            create_deck().tiles.into_iter().partition(|tile| tile.0 == 9);
        let mut moves = vec![(0, nines[0]), (1, nines[1])];
        moves.extend((3..18).zip(others));
        let plateau = plateau_with(&moves);

        let choice = choose_position(&plateau, &nines[2], 1).expect("a free cell");

        assert_eq!((choice.position, choice.candidates), (2, 2));
        assert!(choice.expected_score >= f64::from(result(&plateau)) + 27.0);
    }

    #[test]
    fn already_placed_tile_is_refused() {
        let plateau = plateau_with(&[(4, Tile(9, 2, 3))]);

        assert!(choose_position(&plateau, &Tile(9, 2, 3), 1).is_none());
    }

    #[test]
    fn unknown_tile_is_refused() {
        assert!(choose_position(&create_plateau_empty(), &Tile(2, 9, 3), 1).is_none());
    }

    #[test]
    fn full_board_has_no_choice() {
        let deck = create_deck();
        let plateau = Plateau { tiles: deck.tiles[..19].to_vec() };

        assert!(choose_position(&plateau, &deck.tiles[20], 1).is_none());
    }
}
