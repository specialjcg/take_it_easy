//! Measures the players, on fresh random decks or on recorded ones.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use clap::Parser;
use take_it_easy_core::{Bag, Board, Heuristic, Search, SplitMix64, Tile};

const TURNS: usize = 19;

#[derive(Parser)]
#[command(about = "Paired comparison of Take It Easy players on the same decks")]
struct Options {
    /// Simulations per cell to compare; the fast heuristic is always the baseline.
    #[arg(long, value_delimiter = ',', default_value = "50,150,600")]
    simulations: Vec<NonZeroU32>,
    /// Number of random decks, or cap on the recorded ones.
    #[arg(long, default_value_t = 1000)]
    decks: usize,
    /// First random seed.
    #[arg(long, default_value_t = 1_000_000)]
    seed: u64,
    /// File of recorded decks: reference score, then 19 tile codes per line.
    #[arg(long)]
    recorded: Option<PathBuf>,
    #[arg(long, default_value_t = 6)]
    threads: usize,
}

struct Deck {
    tiles: Vec<Tile>,
    reference: Option<u32>,
}

fn parse_recorded(line: &str) -> Result<Deck> {
    let (reference, codes) = line.split_once(' ').context("missing tiles")?;
    let tiles = codes
        .split(' ')
        .map(|code| Ok(Tile::from_code(code.parse()?)?))
        .collect::<Result<Vec<_>>>()?;
    ensure!(tiles.len() == TURNS, "expected {TURNS} tiles");
    Ok(Deck {
        tiles,
        reference: Some(reference.parse()?),
    })
}

fn load_decks(options: &Options) -> Result<Vec<Deck>> {
    let Some(path) = &options.recorded else {
        return Ok((options.seed..)
            .take(options.decks)
            .map(|seed| Deck {
                tiles: Bag::default().shuffled(&mut SplitMix64::new(seed))[..TURNS].to_vec(),
                reference: None,
            })
            .collect());
    };
    std::fs::read_to_string(path)
        .with_context(|| format!("cannot read {}", path.display()))?
        .lines()
        .take(options.decks)
        .map(parse_recorded)
        .collect()
}

enum Player {
    Fast(Heuristic),
    Strong(Search),
}

fn play(player: &Player, deck: &Deck, seed: u64) -> Result<u32> {
    let mut random = SplitMix64::new(seed);
    let (board, _) =
        deck.tiles
            .iter()
            .try_fold((Board::default(), Bag::default()), |(board, bag), &tile| {
                let bag = bag.without(tile).context("tile drawn twice")?;
                let cell = match player {
                    Player::Fast(heuristic) => heuristic.choose(&board, &bag, tile),
                    Player::Strong(search) => search.choose(&board, &bag, tile, &mut random),
                }
                .context("board already full")?;
                anyhow::Ok((board.place(cell, tile)?, bag))
            })?;
    Ok(board.score())
}

/// Scores in deck order, with the total computing time.
fn play_all(player: &Player, decks: &[Deck], threads: usize) -> Result<(Vec<u32>, Duration)> {
    let next = AtomicUsize::new(0);
    let worker = || {
        let started = Instant::now();
        let played = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed))
            .take_while(|&index| index < decks.len())
            .map(|index| Ok((index, play(player, &decks[index], !(index as u64))?)))
            .collect::<Result<Vec<_>>>();
        played.map(|scores| (scores, started.elapsed()))
    };
    let results = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads.max(1)).map(|_| scope.spawn(worker)).collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("worker does not panic"))
            .collect::<Result<Vec<_>>>()
    })?;
    let busy = results.iter().map(|(_, elapsed)| *elapsed).sum();
    let mut scores: Vec<(usize, u32)> = results.into_iter().flat_map(|(part, _)| part).collect();
    scores.sort_unstable();
    Ok((scores.into_iter().map(|(_, score)| score).collect(), busy))
}

/// Mean and its standard error.
fn mean(values: &[f64]) -> (f64, f64) {
    let count = values.len() as f64;
    let mean = values.iter().sum::<f64>() / count;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / (count - 1.0);
    (mean, (variance / count).sqrt())
}

fn report(name: &str, scores: &[u32], baseline: &[u32], per_move: Option<Duration>) {
    let (average, error) = mean(
        &scores
            .iter()
            .map(|&score| f64::from(score))
            .collect::<Vec<_>>(),
    );
    let gaps: Vec<f64> = scores
        .iter()
        .zip(baseline)
        .map(|(&score, &base)| f64::from(score) - f64::from(base))
        .collect();
    let (gap, gap_error) = mean(&gaps);
    let time = per_move.map_or_else(String::new, |time| {
        format!("{:.2} ms/move", time.as_secs_f64() * 1e3)
    });
    println!("{name:>12}  {average:6.1} ±{error:.1}  gap {gap:+5.1} ±{gap_error:.1}  {time}");
}

fn main() -> Result<()> {
    let options = Options::parse();
    let decks = load_decks(&options)?;
    ensure!(decks.len() > 1, "at least two decks are needed");
    let recorded: Option<Vec<u32>> = decks.iter().map(|deck| deck.reference).collect();
    let moves = u32::try_from(decks.len() * TURNS)?;
    let (fast, fast_time) = play_all(&Player::Fast(Heuristic::default()), &decks, options.threads)?;
    let baseline = recorded.as_ref().unwrap_or(&fast);
    println!(
        "{} decks, gap against {}",
        decks.len(),
        if recorded.is_some() {
            "recorded"
        } else {
            "heuristic"
        }
    );
    if let Some(scores) = &recorded {
        report("recorded", scores, baseline, None);
    }
    report("heuristic", &fast, baseline, Some(fast_time / moves));
    for &simulations in &options.simulations {
        let player = Player::Strong(Search::new(Heuristic::default(), simulations));
        let (scores, time) = play_all(&player, &decks, options.threads)?;
        report(
            &format!("search {simulations}"),
            &scores,
            baseline,
            Some(time / moves),
        );
    }
    Ok(())
}
