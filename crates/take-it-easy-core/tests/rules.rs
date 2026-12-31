//! Rules checked through the public API.

use proptest::prelude::*;
use take_it_easy_core::{Bag, Board, Cell, PlaceError, SplitMix64, Tile};

const RECORDED_TILES: [u16; 19] = [
    124, 523, 163, 973, 573, 924, 578, 974, 524, 563, 164, 168, 963, 174, 928, 178, 123, 964, 978,
];
const RECORDED_AI_CELLS: [usize; 19] = [
    9, 5, 10, 1, 4, 2, 3, 0, 6, 15, 11, 13, 18, 7, 17, 8, 14, 16, 12,
];
const RECORDED_HUMAN_CELLS: [usize; 19] = [
    15, 11, 6, 2, 7, 1, 9, 16, 8, 10, 3, 14, 17, 13, 18, 5, 12, 0, 4,
];

fn tile(code: u16) -> Tile {
    Tile::from_code(code).expect("valid tile code")
}

fn cell(index: usize) -> Cell {
    Cell::new(index).expect("valid cell index")
}

fn fill(moves: impl IntoIterator<Item = (usize, u16)>) -> Board {
    moves
        .into_iter()
        .fold(Board::default(), |board, (index, code)| {
            board.place(cell(index), tile(code)).expect("free cell")
        })
}

#[test]
fn recorded_ai_round_scores_202() {
    let board = fill(RECORDED_AI_CELLS.into_iter().zip(RECORDED_TILES));

    assert_eq!(board.score(), 202);
}

#[test]
fn recorded_human_round_scores_157() {
    let board = fill(RECORDED_HUMAN_CELLS.into_iter().zip(RECORDED_TILES));

    assert_eq!(board.score(), 157);
}

#[test]
fn completed_outer_column_scores_value_times_length() {
    let board = fill([(0, 923), (1, 964), (2, 978)]);

    assert_eq!(board.score(), 27);
}

#[test]
fn incomplete_line_scores_nothing() {
    assert_eq!(fill([(0, 923), (1, 964)]).score(), 0);
}

#[test]
fn mixed_line_scores_nothing() {
    assert_eq!(fill([(0, 923), (1, 564), (2, 978)]).score(), 0);
    assert_eq!(fill([(0, 923), (1, 964), (2, 578)]).score(), 0);
}

#[test]
fn occupied_cell_is_refused() {
    let board = fill([(4, 923)]);

    assert_eq!(board.place(cell(4), tile(964)), Err(PlaceError::Occupied));
}

#[test]
fn cells_outside_the_board_do_not_exist() {
    assert!(Cell::new(18).is_some());
    assert!(Cell::new(19).is_none());
    assert_eq!(cell(7).index(), 7);
}

#[test]
fn tile_codes_with_values_on_the_wrong_axis_are_refused() {
    for code in [0, 223, 953, 927, 1923, 92] {
        assert!(Tile::from_code(code).is_err(), "{code} should be refused");
    }
    assert_eq!(tile(923).values(), [9, 2, 3]);
}

#[test]
fn full_bag_holds_27_distinct_tiles_and_nine_copies_of_each_value() {
    let bag = Bag::default();
    let mut codes: Vec<[u8; 3]> = bag.tiles().map(Tile::values).collect();
    codes.sort_unstable();
    codes.dedup();

    assert_eq!((codes.len(), bag.len()), (27, 27));
    assert!((1..=9).all(|value| bag.copies(value) == 9));
}

#[test]
fn drawing_removes_the_tile_and_its_values() {
    let bag = Bag::default().without(tile(923)).expect("tile in bag");

    assert_eq!(bag.len(), 26);
    assert_eq!([9, 2, 3, 1].map(|value| bag.copies(value)), [8, 8, 8, 9]);
    assert!(bag.tiles().all(|left| left != tile(923)));
    assert!(bag.without(tile(923)).is_none());
}

#[test]
fn random_generator_matches_reference_splitmix64_vector() {
    let mut random = SplitMix64::new(1234567);

    assert_eq!(random.next_u64(), 6457827717110365317);
    assert_eq!(random.next_u64(), 3203168211198807973);
}

#[test]
fn bounded_draws_cover_exactly_the_range() {
    let mut random = SplitMix64::new(3);
    let mut seen = [0_u32; 5];
    (0..5000).for_each(|_| seen[random.below(5)] += 1);

    assert!(
        seen.iter().all(|&count| (850..1150).contains(&count)),
        "{seen:?}"
    );
}

proptest! {
    #[test]
    fn score_does_not_depend_on_placement_order(seed: u64) {
        let deck = Bag::default().shuffled(&mut SplitMix64::new(seed));
        let place = |board: Board, index: usize| board.place(cell(index), deck[index]).expect("free cell");

        prop_assert_eq!(
            (0..19).fold(Board::default(), place).score(),
            (0..19).rev().fold(Board::default(), place).score()
        );
    }

    #[test]
    fn placing_uses_one_cell_and_never_lowers_the_score(seed: u64) {
        let deck = Bag::default().shuffled(&mut SplitMix64::new(seed));
        (0..19).fold(Board::default(), |board, index| {
            let next = board.place(cell(index), deck[index]).expect("free cell");
            assert_eq!(next.empty_count(), board.empty_count() - 1);
            assert_eq!(next.empty_cells().count(), next.empty_count());
            assert!(next.empty_cells().all(|free| free != cell(index)));
            assert!(next.score() >= board.score());
            next
        });
    }

    #[test]
    fn shuffling_keeps_every_tile(seed: u64) {
        let mut codes: Vec<_> = Bag::default().shuffled(&mut SplitMix64::new(seed)).into_iter().map(Tile::values).collect();
        codes.sort_unstable();
        codes.dedup();
        prop_assert_eq!(codes.len(), 27);
    }
}
