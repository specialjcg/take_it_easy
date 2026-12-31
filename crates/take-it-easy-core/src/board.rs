//! The 19-cell board and its 15 scoring lines.

use thiserror::Error;

use crate::Tile;

const CELL_COUNT: usize = 19;
pub(crate) const LINE_COUNT: usize = 15;

/// For each cell, its line in each of the three directions.
/// Lines `0..5` are the columns, `5..10` and `10..15` the two diagonals.
const CELL_LINES: [[usize; 3]; CELL_COUNT] = [
    [0, 5, 12],
    [0, 6, 11],
    [0, 7, 10],
    [1, 5, 13],
    [1, 6, 12],
    [1, 7, 11],
    [1, 8, 10],
    [2, 5, 14],
    [2, 6, 13],
    [2, 7, 12],
    [2, 8, 11],
    [2, 9, 10],
    [3, 6, 14],
    [3, 7, 13],
    [3, 8, 12],
    [3, 9, 11],
    [4, 7, 14],
    [4, 8, 13],
    [4, 9, 12],
];

/// The tile cannot go there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PlaceError {
    /// Another tile already covers the cell.
    #[error("cell is already occupied")]
    Occupied,
}

/// A board cell, numbered `0..19` column by column, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cell(usize);

impl Cell {
    /// The cell at `index`, if it exists.
    #[must_use]
    pub fn new(index: usize) -> Option<Self> {
        (index < CELL_COUNT).then_some(Self(index))
    }

    /// Position of the cell in `0..19`.
    #[must_use]
    pub fn index(self) -> usize {
        self.0
    }

    pub(crate) fn lines(self) -> [usize; 3] {
        CELL_LINES[self.0]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    Empty,
    Held { value: u8, missing: u8 },
    Broken,
}

impl Line {
    pub(crate) fn with(self, added: u8, length: u8) -> Self {
        match self {
            Self::Empty => Self::Held {
                value: added,
                missing: length - 1,
            },
            Self::Held { value, missing } if value == added => Self::Held {
                value,
                missing: missing - 1,
            },
            Self::Held { .. } | Self::Broken => Self::Broken,
        }
    }
}

/// Cells per line, for a line index in `0..15`.
pub(crate) fn line_length(line: usize) -> u8 {
    [3, 4, 5, 4, 3][line % 5]
}

/// Tiles placed so far, reduced to what scoring needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Board {
    occupied: [bool; CELL_COUNT],
    lines: [Line; LINE_COUNT],
    empty_count: usize,
    score: u32,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            occupied: [false; CELL_COUNT],
            lines: [Line::Empty; LINE_COUNT],
            empty_count: CELL_COUNT,
            score: 0,
        }
    }
}

impl Board {
    /// The board once `tile` covers `cell`.
    ///
    /// # Errors
    ///
    /// [`PlaceError::Occupied`] when the cell is already covered.
    pub fn place(&self, cell: Cell, tile: Tile) -> Result<Self, PlaceError> {
        if self.occupied[cell.index()] {
            return Err(PlaceError::Occupied);
        }
        Ok(self.covered(cell, tile))
    }

    /// Points of the completed lines.
    #[must_use]
    pub fn score(&self) -> u32 {
        self.score
    }

    /// Number of free cells.
    #[must_use]
    pub fn empty_count(&self) -> usize {
        self.empty_count
    }

    /// Free cells, in index order.
    pub fn empty_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        (0..CELL_COUNT)
            .filter(|&index| !self.occupied[index])
            .map(Cell)
    }

    /// Same as [`Board::place`] for a cell known to be free.
    pub(crate) fn covered(&self, cell: Cell, tile: Tile) -> Self {
        let mut next = *self;
        next.occupied[cell.index()] = true;
        next.empty_count -= 1;
        for (line, value) in cell.lines().into_iter().zip(tile.values()) {
            let length = line_length(line);
            next.lines[line] = self.lines[line].with(value, length);
            if let Line::Held { value, missing: 0 } = next.lines[line] {
                next.score += u32::from(value) * u32::from(length);
            }
        }
        next
    }

    pub(crate) fn lines(&self) -> &[Line; LINE_COUNT] {
        &self.lines
    }
}
