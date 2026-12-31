//! Players checked through the public API.

use std::num::NonZeroU32;

use proptest::prelude::*;
use take_it_easy_core::{
    Bag, Board, Cell, Heuristic, Search, SplitMix64, Tile, completion_odds, expected_final_gain,
};

fn tile(code: u16) -> Tile {
    Tile::from_code(code).expect("valid tile code")
}

fn cell(index: usize) -> Cell {
    Cell::new(index).expect("valid cell index")
}

fn position(moves: &[(usize, u16)]) -> (Board, Bag) {
    moves.iter().fold(
        (Board::default(), Bag::default()),
        |(board, bag), &(index, code)| {
            (
                board.place(cell(index), tile(code)).expect("free cell"),
                bag.without(tile(code)).expect("tile in bag"),
            )
        },
    )
}

fn search(simulations: u32) -> Search {
    Search::new(
        Heuristic::default(),
        NonZeroU32::new(simulations).expect("positive"),
    )
}

fn play(deck: &[Tile], mut choose: impl FnMut(&Board, &Bag, Tile) -> Option<Cell>) -> u32 {
    deck[..19]
        .iter()
        .fold(
            (Board::default(), Bag::default()),
            |(board, bag), &drawn| {
                let bag = bag.without(drawn).expect("tile in bag");
                let chosen = choose(&board, &bag, drawn).expect("a free cell");
                (board.place(chosen, drawn).expect("free cell"), bag)
            },
        )
        .0
        .score()
}

fn mean_score(games: u64, mut score: impl FnMut(u64, &[Tile]) -> u32) -> f64 {
    let total: u32 = (0..games)
        .map(|seed| score(seed, &Bag::default().shuffled(&mut SplitMix64::new(seed))))
        .sum();
    f64::from(total) / games as f64
}

/// Every cell but the last `free` ones, filled with distinct tiles.
fn endgame(seed: u64, free: usize) -> (Board, Bag, Tile) {
    let deck = Bag::default().shuffled(&mut SplitMix64::new(seed));
    let (board, bag) =
        (0..19 - free).fold((Board::default(), Bag::default()), |(board, bag), index| {
            (
                board.place(cell(index), deck[index]).expect("free cell"),
                bag.without(deck[index]).expect("tile in bag"),
            )
        });
    (board, bag.without(deck[18]).expect("tile in bag"), deck[18])
}

#[test]
fn odds_match_hand_computed_hypergeometric_values() {
    assert!((completion_odds(27, 19, 9, 6) - 0.7747).abs() < 1e-3);
    assert!((completion_odds(27, 19, 9, 8) - 0.1487).abs() < 1e-3);
    assert!((completion_odds(4, 1, 1, 1) - 0.25).abs() < 1e-12);
    assert_eq!(completion_odds(10, 5, 2, 3), 0.0);
    assert_eq!(completion_odds(10, 5, 0, 0), 1.0);
}

#[test]
fn heuristic_finishes_a_column_of_nines() {
    let (board, bag) = position(&[(0, 923), (1, 964)]);
    let bag = bag.without(tile(978)).expect("tile in bag");

    assert_eq!(
        Heuristic::default().choose(&board, &bag, tile(978)),
        Some(cell(2))
    );
}

#[test]
fn no_cell_is_chosen_on_a_full_board() {
    let (board, bag, last) = endgame(1, 1);
    let full = board.place(cell(18), last).expect("free cell");
    let spare = bag.tiles().next().expect("tiles left");

    assert_eq!(Heuristic::default().choose(&full, &bag, spare), None);
    assert_eq!(
        search(2).choose(&full, &bag, spare, &mut SplitMix64::new(1)),
        None
    );
}

#[test]
fn expected_gain_is_zero_when_the_board_is_full() {
    let (board, bag, last) = endgame(2, 1);

    assert_eq!(
        expected_final_gain(&board.place(cell(18), last).expect("free cell"), &bag),
        0.0
    );
}

#[test]
fn nothing_can_be_gained_from_an_empty_bag() {
    let empty = Bag::default().tiles().fold(Bag::default(), |bag, drawn| {
        bag.without(drawn).expect("tile in bag")
    });

    assert!(empty.is_empty());
    assert!(!Bag::default().is_empty());
    assert_eq!(expected_final_gain(&Board::default(), &empty), 0.0);
}

#[test]
fn equally_good_cells_resolve_to_the_first_one() {
    let (board, bag) = (
        Board::default(),
        Bag::default().without(tile(923)).expect("tile in bag"),
    );

    let chosen = Heuristic::default().choose(&board, &bag, tile(923));

    assert!(
        chosen.is_some_and(|chosen| chosen.index() < 3),
        "{chosen:?}"
    );
}

#[test]
fn heuristic_averages_above_150() {
    let heuristic = Heuristic::default();
    let mean = mean_score(2000, |_, deck| {
        play(deck, |board, bag, drawn| {
            heuristic.choose(board, bag, drawn)
        })
    });

    assert!((151.5..156.0).contains(&mean), "mean {mean}");
}

#[test]
fn search_beats_the_heuristic_on_the_same_decks() {
    let (heuristic, search) = (Heuristic::default(), search(40));
    let gain = mean_score(40, |seed, deck| {
        let mut random = SplitMix64::new(seed);
        play(deck, |board, bag, drawn| {
            search.choose(board, bag, drawn, &mut random)
        })
    }) - mean_score(40, |_, deck| {
        play(deck, |board, bag, drawn| {
            heuristic.choose(board, bag, drawn)
        })
    });

    assert!(gain > 4.0, "gain {gain}");
}

#[test]
fn simulated_estimates_approach_the_exact_value() {
    let (board, bag, drawn) = endgame(11, 5);
    let estimates = search(4000).estimates(&board, &bag, drawn, &mut SplitMix64::new(5));

    assert_eq!(estimates.len(), 5);
    for estimate in estimates {
        let placed = board.place(estimate.cell, drawn).expect("free cell");
        let exact = f64::from(placed.score()) + expected_final_gain(&placed, &bag);
        assert!(
            estimate.expected_score <= exact + 1.0,
            "{estimate:?} above exact {exact}"
        );
        assert!(
            estimate.expected_score > exact - 6.0,
            "{estimate:?} far below exact {exact}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn odds_are_probabilities_and_drop_as_more_copies_are_needed(
        unseen in 1_usize..=27, draws in 0_usize..=19, copies in 0_usize..=9, needed in 0_usize..5,
    ) {
        prop_assume!(draws <= unseen && copies <= unseen);
        let odds = completion_odds(unseen, draws, copies, needed);
        prop_assert!((0.0..=1.0 + 1e-9).contains(&odds));
        prop_assert!(completion_odds(unseen, draws, copies, needed + 1) <= odds + 1e-9);
    }

    #[test]
    fn expected_gain_with_one_cell_left_is_the_mean_over_unseen_tiles(seed: u64) {
        let (board, bag, drawn) = endgame(seed, 2);
        let board = board.place(cell(17), drawn).expect("free cell");
        let total: u32 = bag.tiles().map(|last| board.place(cell(18), last).expect("free cell").score() - board.score()).sum();
        prop_assert!((expected_final_gain(&board, &bag) - f64::from(total) / bag.len() as f64).abs() < 1e-9);
    }

    #[test]
    fn endgame_choice_has_the_best_exact_value(seed: u64, free in 1_usize..=3) {
        let (board, bag, drawn) = endgame(seed, free);
        let exact = |target: Cell| {
            let placed = board.place(target, drawn).expect("free cell");
            f64::from(placed.score()) + expected_final_gain(&placed, &bag)
        };
        let chosen = search(1).choose(&board, &bag, drawn, &mut SplitMix64::new(seed)).expect("a free cell");
        prop_assert!(board.empty_cells().all(|other| exact(other) <= exact(chosen) + 1e-9));
    }

    #[test]
    fn same_seed_gives_the_same_choice(seed: u64) {
        let (board, bag, drawn) = endgame(seed, 9);
        let choose = || search(20).choose(&board, &bag, drawn, &mut SplitMix64::new(seed));
        prop_assert_eq!(choose(), choose());
    }
}
