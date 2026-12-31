//! Tiles: one value per direction.

use thiserror::Error;

/// Values printed along each direction, in line-direction order.
pub(crate) const AXIS_VALUES: [[u8; 3]; 3] = [[1, 5, 9], [2, 6, 7], [3, 4, 8]];

/// The code does not describe a tile of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("{0} is not a tile code")]
pub struct InvalidTile(pub u16);

/// One of the 27 tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tile {
    values: [u8; 3],
    rank: u8,
}

impl Tile {
    /// Parses a three-digit code such as `923`: vertical value first.
    ///
    /// # Errors
    ///
    /// [`InvalidTile`] when a digit is not printed along its direction.
    pub fn from_code(code: u16) -> Result<Self, InvalidTile> {
        Self::all()
            .find(|tile| tile.code() == code)
            .ok_or(InvalidTile(code))
    }

    /// Values along the three directions.
    #[must_use]
    pub fn values(self) -> [u8; 3] {
        self.values
    }

    pub(crate) fn all() -> impl Iterator<Item = Self> {
        (0..27_u8).map(|rank| Self {
            values: [
                AXIS_VALUES[0][usize::from(rank / 9)],
                AXIS_VALUES[1][usize::from(rank / 3 % 3)],
                AXIS_VALUES[2][usize::from(rank % 3)],
            ],
            rank,
        })
    }

    /// Position of the tile in [`Tile::all`].
    pub(crate) fn rank(self) -> usize {
        usize::from(self.rank)
    }

    fn code(self) -> u16 {
        self.values
            .iter()
            .fold(0, |code, &value| code * 10 + u16::from(value))
    }
}
