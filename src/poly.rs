//! Implements the logic for polys and tiling checking

use crate::puzzle::Pos;

/// Represents a polyomino of any size
///
/// TODO: Store width/height?
#[derive(Clone)]
pub struct Poly {
    rotations: Vec<Vec<Pos>>,
}

impl From<u32> for Poly {
    fn from(value: u32) -> Self {
        let rotatable = (value & 1 << 20) != 0;

        let mut minos = vec![];

        // translate from the game's coord system to ours
        for x in 0..4 {
            for y in 0..4 {
                if (value & (1 << (x * 4 + 3 - y))) != 0 {
                    minos.push(Pos::new(x, y));
                }
            }
        }

        Poly::from_coords(minos, rotatable)
    }
}

impl Poly {
    /// Make a mino from the given coordinates.
    fn from_coords(coords: Vec<Pos>, rotatable: bool) -> Self {
        let mut res = Self {
            rotations: vec![coords],
        };

        if rotatable {
            // 90 deg
            let r90 = rotate_clockwise(res.rotations[0].clone());
            if identical(&res.rotations[0], &r90) {
                return res;
            }
            res.rotations.push(r90);

            // 180 deg
            let r180 = rotate_clockwise(res.rotations[1].clone());
            if identical(&res.rotations[0], &r180) {
                return res;
            }
            res.rotations.push(r180);

            // last rotation
            res.rotations
                .push(rotate_clockwise(res.rotations[1].clone()));
        }

        for rotation in &mut res.rotations {
            normalize(rotation);
        }

        res
    }

    pub fn mino_count(&self) -> u32 {
        self.rotations[0].len() as u32
    }

    pub fn rotatable(&self) -> bool {
        self.rotations.len() > 1
    }

    pub fn minos(&self) -> &[Pos] {
        &self.rotations[0]
    }
}

/// Normalize minos to have all positive coords
///
/// Computationally expensive
pub(crate) fn normalize(minos: &mut [Pos]) -> &mut [Pos] {
    let mut xmin = minos[0].x;
    let mut ymin = minos[0].y;

    for block in &minos[1..] {
        xmin = xmin.min(block.x);
        ymin = ymin.min(block.y);
    }

    for block in &mut *minos {
        block.x -= xmin;
        block.y -= ymin;
    }

    minos
}

/// Rotate the list of minos around the first element in the list
///
/// The result is not normalized
fn rotate_clockwise(mut minos: Vec<Pos>) -> Vec<Pos> {
    let center = minos[0];
    for block in &mut minos[1..] {
        let new_pos = Pos {
            x: center.x - (block.y - center.y),
            y: center.y + (block.x - center.x),
        };
        *block = new_pos;
    }

    minos
}

/// Checks that two mino lists contain the same coordinates, not necessarily in the same order
fn identical(minos: &[Pos], other_minos: &[Pos]) -> bool {
    if minos.len() != other_minos.len() {
        return false;
    }

    // If any of the minos is not contained in the other list, failure
    if minos.iter().any(|m| !other_minos.contains(m)) {
        return false;
    }

    true
}

struct ShaperChecker {
    width: i8,
    height: i8,
    grid: Vec<i32>,
}

impl std::ops::Index<Pos> for ShaperChecker {
    type Output = i32;

    fn index(&self, index: Pos) -> &Self::Output {
        &self.grid[(index.y as i32 * self.width as i32 + index.x as i32) as usize]
    }
}

impl std::ops::IndexMut<Pos> for ShaperChecker {
    fn index_mut(&mut self, index: Pos) -> &mut Self::Output {
        &mut self.grid[(index.y as i32 * self.width as i32 + index.x as i32) as usize]
    }
}

// TODO: fusionner new et check pour plus d'efficacité de certains calculs
// en particulier pour la vérification de la somme des polys et pour l'init de la
// grille pour le cas neutre
impl ShaperChecker {
    fn new(width: i8, height: i8, area: &[Pos]) -> Self {
        let mut res = Self {
            width,
            height,
            grid: vec![0; width as usize * height as usize],
        };

        for &pos in area {
            res[pos] -= 1;
        }

        res
    }

    /// TODO:
    /// - switch to bitmask impl if:
    ///     - the grid is less than 8x8
    ///     - the remaining grid is less than 8x8, and no ylops remain
    ///       aka; the area falls below 8x8 during the `place_polys` phase
    fn check(mut self, polys: &[Poly], ylops: &[Poly]) -> bool {
        if polys.is_empty() == ylops.is_empty() {
            return true;
        }

        let poly_count = polys.iter().fold(0, |acc, p| acc + p.mino_count());
        let ylop_count = ylops.iter().fold(0, |acc, p| acc + p.mino_count());
        let total_tiles = poly_count - ylop_count;

        let area = self.grid.iter().sum::<i32>();
        if total_tiles != 0 && total_tiles as i32 != area {
            return false;
        }

        if self.height <= 8 && self.width <= 8 {
            // Switch to bitmap impl
        }

        // Sort polys by mino count
        // We don't need to sort the ylops because we will brute force every position for them
        let mut sorted_polys = polys.to_vec();
        sorted_polys.sort_by_key(|p| std::cmp::Reverse(p.mino_count()));

        if total_tiles == 0 {
            // In the cancelling case, we want to place the ylops on an already filled grid,
            // and obtain the same as an output
            self.grid.fill(0);
        }

        self.place_ylops(&sorted_polys, ylops)
    }

    fn place_ylops(&mut self, polys: &[Poly], ylops: &[Poly]) -> bool {
        if ylops.is_empty() {
            return self.place_polys(polys);
        }

        false
    }

    fn place_polys(&mut self, polys: &[Poly]) -> bool {
        false
    }

    fn place_ylop(&mut self, mut ylop: u64) {}
    fn place_poly(&mut self, mut poly: u64) {}
}
