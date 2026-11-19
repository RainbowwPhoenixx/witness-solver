//! Implements the logic for bitboard polys

use crate::puzzle::Pos;

use std::fmt::Write as _;

/// Helper for representing an m x n bitboard with a maximum of 64 tiles.
///
/// Example representation for 8x8
/// ```text
/// y7 | 57 58 59 60 61 62 63 64
/// y6 | 49 50 51 52 53 54 55 56
/// y5 | 41 42 43 44 45 46 47 48
/// y4 | 33 34 35 36 37 38 39 40
/// y3 | 25 26 27 28 29 30 31 32
/// y2 | 17 18 19 20 21 22 23 24
/// y1 |  9 10 11 12 13 14 15 16
/// y0 |  1  2  3  4  5  6  7  8
///     ------------------------
pub struct BitmaskHelper {
    /// Width of the area
    width: u8,
    /// Height of the area
    height: u8,

    // Edges of the puzzle
    bottom_row: u64,
    top_row: u64,
    left_column: u64,
    right_column: u64,

    parity_mask: u64,
}

impl BitmaskHelper {
    pub fn new(width: u8, height: u8) -> Self {
        assert!(
            width * height <= 64,
            "Puzzle must fit in a 64 tile rectangle to be solved with bitmasks"
        );

        let full_mask = (1u64 << (width * height)).wrapping_sub(1);

        let bottom_row = (1u64 << width).wrapping_sub(1);
        let top_row = bottom_row << ((height - 1) * width);
        let left_column = (u64::MAX / bottom_row) >> (64 % width);
        let right_column = left_column << (width - 1);

        // Parity mask
        let even_row = (u64::MAX / 3) & bottom_row; // Alternating ones
        let odd_row = !even_row & bottom_row; // Alternating ones
        let mut parity_mask = 0;

        for y in 0..height {
            parity_mask |= if y % 2 == 0 { even_row } else { odd_row } << (y * width);
        }

        Self {
            width,
            height,
            bottom_row: bottom_row & full_mask,
            top_row: top_row & full_mask,
            left_column: left_column & full_mask,
            right_column: right_column & full_mask,
            parity_mask: parity_mask & full_mask,
        }
    }

    pub fn make_checker(&self, area: &[Pos]) -> SmolShaperChecker {
        let mut mask = 0;

        for Pos { x, y } in area {
            let x = u8::try_from(*x).expect("Coords should be positive");
            let y = u8::try_from(*y).expect("Coords should be positive");

            assert!(
                x < self.width && y < self.height,
                "Area should fit inside the puzzle"
            );

            mask |= 1 << (x + y * self.width);
        }

        SmolShaperChecker::new(!mask)
    }

    pub fn make_poly_from_game(&self, value: u32) -> SmolPoly {
        let rotatable = (value & 1 << 20) != 0;

        let mut r0 = 0;

        // translate from the game's coord system to ours
        for x in 0..4 {
            for y in 0..4 {
                if (value & (1 << (x * 4 + 3 - y))) != 0 {
                    r0 |= 1 << (x + y * self.width);
                }
            }
        }

        self.make_poly_from_r0(r0, rotatable)
    }

    pub fn make_poly(&self, minos: &[Pos], rotatable: bool) -> SmolPoly {
        let mut r0 = 0;
        for Pos { x, y } in minos {
            let x = u8::try_from(*x).expect("Poly coords should be positive");
            let y = u8::try_from(*y).expect("Poly coords should be positive");

            assert!(
                x < self.width && y < self.height,
                "Polyominos should fit inside the puzzle"
            );
            r0 |= 1 << (x + y * self.width);
        }

        self.make_poly_from_r0(r0, rotatable)
    }

    fn make_poly_from_r0(&self, r0: u64, rotatable: bool) -> SmolPoly {
        let r0 = self.normalise(r0);
        let mut minos = [0u64; 4];

        minos[0] = r0;

        if !rotatable {
            return SmolPoly { rotations: minos };
        }        

        // TODO: if r90 is oob, do the 180 rotation and put it in minos[1] then return
        // rotate 90 deg
        let r90 = self.normalise(self.rotate90(r0));
        if r90 == minos[0] {
            return SmolPoly { rotations: minos };
        }
        minos[1] = r90;

        // rotate 180
        let r180 = self.normalise(self.rotate180(r0));
        if minos[0] == r180 {
            return SmolPoly { rotations: minos };
        }
        minos[2] = r180;

        // rotate -90
        minos[3] = self.normalise(self.rotate180(r90));

        SmolPoly { rotations: minos }
    }

    /// Convert polys created in other dimensions to this helper's dimensions
    /// 
    /// Uses pdep or pext to efficiently implement
    fn convert_poly(&self, old_width: u8, old_height: u8, poly: SmolPoly) -> SmolPoly {
        match self.width.cmp(&old_width) {
            std::cmp::Ordering::Less => todo!(), // pext
            std::cmp::Ordering::Equal => poly, // no width change, we good. TODO: check that the mino is not taller than the area
            std::cmp::Ordering::Greater => todo!(), // pdep
        }
    }

    /// Computes if the given collection of inputs is even
    fn is_even(&self, nums: &[u64]) -> bool {
        let mut even = true;
        for area in nums {
            let even_count = (area & self.parity_mask).count_zeros();
            let odd_count = (area & !self.parity_mask).count_zeros();
            if (even_count - odd_count) % 2 == 1 {
                even = !even;
            }
        }

        even
    }

    fn normalise(&self, mut mino: u64) -> u64 {
        // Make mino go down while bottom row is empty
        mino >>= (mino.trailing_zeros() / u32::from(self.width)) * u32::from(self.width);

        // Make mino go left while left column is empty
        // Is there a smarter way to do this?
        while mino & self.left_column == 0 {
            mino >>= 1;
        }

        mino
    }

    /// Slow, O(height*width)
    fn rotate90(&self, r0: u64) -> u64 {
        let mut r90 = 0;
        for x in 0..self.width {
            for y in 0..self.height {
                if r0 & 1 << (x + y * self.width) != 0 {
                    let new_x = y;
                    let new_y = self.height - 1 - x;

                    r90 |= 1 << (new_x + new_y * self.width);
                }
            }
        }
        r90
    }

    fn rotate180(&self, r0: u64) -> u64 {
        // reverse bits then realign onto the grid
        r0.reverse_bits() >> (64 % self.width)
    }
}

impl std::fmt::Display for BitmaskHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("({} {})\n", self.width, self.height))?;
        f.write_fmt(format_args!(
            "Bottom: {:0b}\n{}\n",
            self.bottom_row,
            display_mask(self.width, self.height, self.bottom_row)
        ))?;
        f.write_fmt(format_args!(
            "Top: {:0b}\n{}\n",
            self.top_row,
            display_mask(self.width, self.height, self.top_row)
        ))?;
        f.write_fmt(format_args!(
            "Left: {:0b}\n{}\n",
            self.left_column,
            display_mask(self.width, self.height, self.left_column)
        ))?;
        f.write_fmt(format_args!(
            "Right: {:0b}\n{}\n",
            self.right_column,
            display_mask(self.width, self.height, self.right_column)
        ))?;
        f.write_fmt(format_args!(
            "Parity: {:0b}\n{}\n",
            self.parity_mask,
            display_mask(self.width, self.height, self.parity_mask)
        ))?;
        Ok(())
    }
}

/// Polymino implementation using bitmasks
///
/// These polys have a maximum size of 8x8
/// A layout of a poly is this:
///
/// ```text
/// y7 | 57 58 59 60 61 62 63 64
/// y6 | 49 50 51 52 53 54 55 56
/// y5 | 41 42 43 44 45 46 47 48
/// y4 | 33 34 35 36 37 38 39 40
/// y3 | 25 26 27 28 29 30 31 32
/// y2 | 17 18 19 20 21 22 23 24
/// y1 |  9 10 11 12 13 14 15 16
/// y0 |  1  2  3  4  5  6  7  8
///     ------------------------
///      x0 x1 x2 x3 x4 x5 x6 x7
/// ```
#[derive(Clone, Debug)]
pub struct SmolPoly {
    /// List of all the rotations of the mino
    ///
    /// A mino of 0 is used to indicate that there are no more rotations
    /// which can happen in one of three cases:
    /// - The mino cannot rotate, in which case minos[1] will be 0
    /// - The mino can rotate, but has 90° rotational symmetry and
    ///   is therefore the same case as above
    /// - The mino has 180° rotational symmetry, in which case minos[2] will be 0
    ///
    /// This is not a Vec<u64> because a vec with one element in it is
    /// a pointer + size + capacity + the element, which is 4*u64.
    rotations: [u64; 4],
}

impl SmolPoly {
    fn mino_count(&self) -> u32 {
        self.rotations[0].count_ones()
    }

    fn get_rotations(&self) -> &[u64; 4] {
        &self.rotations
    }

    fn display(&self, helper: &BitmaskHelper) -> String {
        let mut res = String::new();
        for rot in self.rotations {
            if rot != 0 {
                res.push_str(&display_mask(helper.width, helper.height, rot));
                res.push('\n');
            } else {
                break;
            }
        }

        res
    }
}

/// Struct for maintaining state during tilability checking for polys + ylops
///
/// This struct may also be used for precomputed bitmasks for performance
///
/// NOTE: Poly tiling is pcf. poly + ylop tiling is pcf in 3d, with 2d pieces
/// TODO:
/// - Variabilize width and height for dims other than 8x8
/// - performance check against an implenentation with a 2d array of ints (aka same as darkid's impl)
pub struct SmolShaperChecker {
    /// List of masks for how full each cell is. For a successful tiling,
    /// all elements of the vec must be `u64::MAX`.
    ///
    /// This vec is best visualised as a stack of grids in which ylops dig a hole,
    /// and polys fill the hole.
    ///
    /// Therefore a bit cannot be 0 if the corresponding bit in the above cell is 1
    areas: Vec<u64>,
}

impl SmolShaperChecker {
    /// Init a checker with the given area
    fn new(area: u64) -> Self {
        Self { areas: vec![area] }
    }

    /// TODO:
    /// - parity checks. they could be extended to the recursions this time and include all layers
    /// - Test an area-first approach: pick a free tile and try to fill it with one of the minos
    ///   pros: more efficient?
    ///   cons: needs allocation of polys to possibly remove one in the middle, and maybe more cost per iter
    pub fn check(mut self, polys: &[SmolPoly], ylops: &[SmolPoly], helper: &BitmaskHelper) -> bool {
        if polys.is_empty() && ylops.is_empty() {
            return true;
        }

        let poly_count = polys.iter().fold(0, |acc, p| acc + p.mino_count());
        let ylop_count = ylops.iter().fold(0, |acc, p| acc + p.mino_count());
        let total_tiles = poly_count - ylop_count;

        // Check that the total mino count matches the area, or cancels out
        if total_tiles != 0 && total_tiles != self.areas[0].count_zeros() {
            return false;
        }

        // Sort polys by mino count
        // We don't need to sort the ylops because we will brute force every position for them
        let mut sorted_polys = polys.to_vec();
        sorted_polys.sort_by_key(|p| std::cmp::Reverse(p.mino_count()));

        // Prepare the depth for areas, with one layer that will always be full
        // +1 for the area that is already there
        // +1 for our buffer layer
        self.areas.resize(ylops.len() + 2, u64::MAX);

        if total_tiles == 0 {
            // In the cancelling case, we want to place the ylops on an already filled grid,
            // and obtain the same as an output
            self.areas[0] = u64::MAX;
        }

        self.place_ylops(&sorted_polys, ylops, helper)
    }

    fn place_ylops(
        &mut self,
        polys: &[SmolPoly],
        ylops: &[SmolPoly],
        helper: &BitmaskHelper,
    ) -> bool {
        // TODO: move exit condition to recursive call
        if ylops.is_empty() {
            return self.place_polys(polys, helper);
        }

        for &rot in ylops[0].get_rotations() {
            if rot == 0 {
                break;
            }

            let mut curr_line = rot;
            let mut curr = rot;
            loop {
                // TODO: prevent placing ylops deeper than the poly count, since the
                // remaining polys will never be able to fill the gap
                self.place_ylop(curr);

                if self.place_ylops(polys, &ylops[1..], helper) {
                    return true;
                }
                // Didn't work, undo placement
                self.place_poly(curr);

                curr = if curr & helper.right_column != 0 {
                    if curr & helper.top_row != 0 {
                        // We have exhausted all positions for this rotation of the mino, exit
                        break;
                    }
                    // We are at the end of the row, reset to next row
                    curr_line <<= helper.width;
                    curr_line
                } else {
                    // Move to the right
                    curr << 1
                }
            }
        }

        false
    }

    fn place_polys(&mut self, polys: &[SmolPoly], helper: &BitmaskHelper) -> bool {
        // TODO: prevent placing ylops shallower than the layer count, since the
        // remaining polys must fill the gap
        if self.areas[0] == u64::MAX {
            return true;
        }

        for &rot in polys[0].get_rotations() {
            if rot == 0 {
                break;
            }

            let mut curr_line = rot;
            let mut curr = rot;
            loop {
                // If the mino does not overlap already placed minos and all the rest successfully tiles, we are done
                if self.place_poly(curr) {
                    if self.place_polys(&polys[1..], helper) {
                        return true;
                    }
                    self.place_ylop(curr);
                }

                curr = if curr & helper.left_column != 0 {
                    if curr & helper.top_row != 0 {
                        // We have exhausted all positions for this rotation of the mino, exit
                        break;
                    }
                    // We are at the end of the row, reset to next row
                    curr_line <<= helper.width;
                    curr_line
                } else {
                    // Move to the right
                    curr << 1
                }
            }
        }

        false
    }

    /// A ylop placement can never fail
    ///
    /// Assumes self.areas is deep enough to support the placement
    fn place_ylop(&mut self, mut ylop: u64) {
        let mut layer = 0;

        while ylop != 0 {
            let intersection = self.areas[layer] & ylop;

            self.areas[layer] -= intersection;
            ylop -= intersection;

            layer += 1;
        }
    }

    /// Return true if the poly can be placed there
    fn place_poly(&mut self, poly: u64) -> bool {
        let mut layer = 0;

        let mut curr = poly;
        while curr != 0 {
            // If curr intersects with the current layer, it can't place,
            // as that same bit must be filled on all lower layers
            if self.areas[layer] & curr != 0 {
                // Undo placement and return
                self.place_ylop(poly - curr);
                return false;
            }

            // The part that intersects with the lower layer is the one
            // That will stay on the top layer and be subtracted from the poly
            let lower_intersect = self.areas[layer + 1] & curr;

            self.areas[layer] += lower_intersect;
            curr -= lower_intersect;

            layer += 1;
        }

        // All tiles in the poly have been placed, it's done!
        true
    }

    fn is_even(&self, helper: &BitmaskHelper) -> bool {
        helper.is_even(&self.areas)
    }

    fn display(&self, helper: &BitmaskHelper) -> String {
        let mut res = String::new();
        for (i, area) in self.areas.iter().enumerate() {
            let _ = writeln!(res, "layer {i}");
            let _ = write!(res, "{}", display_mask(helper.width, helper.height, *area));
        }

        res
    }
}

// Display the given mask with the given dimensions
fn display_mask(width: u8, height: u8, mask: u64) -> String {
    let mut res = String::new();
    for y in (0..height).rev() {
        for x in 0..width {
            res.push(if mask & (1 << (x + y * width)) == 0 {
                '0'
            } else {
                '1'
            });
        }
        res.push('\n');
    }
    res
}

#[cfg(test)]
mod tests {
    use crate::{puzzle::Pos, smolpoly::BitmaskHelper};

    // TODO: more thorough tests with varied cases
    #[test]
    fn test_tiling() {
        let area_helper = BitmaskHelper::new(3, 3);

        let t_poly = area_helper.make_poly(
            &[
                Pos::new(0, 0),
                Pos::new(1, 0),
                Pos::new(2, 0),
                Pos::new(1, 1),
            ],
            true,
        );
        let u_poly = area_helper.make_poly(
            &[
                Pos::new(0, 0),
                Pos::new(1, 0),
                Pos::new(2, 0),
                Pos::new(0, 1),
                Pos::new(2, 1),
            ],
            true,
        );
        let area = area_helper.make_checker(&[
            Pos::new(0, 0),
            Pos::new(0, 1),
            Pos::new(0, 2),
            Pos::new(1, 0),
            Pos::new(1, 1),
            Pos::new(1, 2),
            Pos::new(2, 0),
            Pos::new(2, 1),
            Pos::new(2, 2),
        ]);

        assert!(area.check(&[t_poly.clone(), u_poly.clone()], &[], &area_helper));

        let ylop = area_helper.make_poly(&[Pos::new(0, 0)], false);
        let ylop_area = area_helper.make_checker(&[
            Pos::new(0, 0),
            Pos::new(0, 1),
            Pos::new(0, 2),
            Pos::new(1, 0),
            Pos::new(1, 1),
            Pos::new(1, 2),
            Pos::new(2, 0),
            Pos::new(2, 1),
        ]);
        assert!(ylop_area.check(&[t_poly, u_poly], &[ylop], &area_helper));
    }

    #[test]
    fn test_perfect_cancelling() {
        let area_helper = BitmaskHelper::new(3, 3);

        let u_poly = area_helper.make_poly(
            &[
                Pos::new(0, 0),
                Pos::new(1, 0),
                Pos::new(2, 0),
                Pos::new(0, 1),
                Pos::new(2, 1),
            ],
            false,
        );
        let i_ylop = area_helper.make_poly(&[Pos::new(0, 0), Pos::new(1, 0)], true);
        let l_ylop = area_helper.make_poly(&[Pos::new(0, 0), Pos::new(1, 0), Pos::new(1, 1)], true);

        let area = area_helper.make_checker(&[]);

        assert!(area.check(&[u_poly], &[i_ylop, l_ylop], &area_helper));
    }
}
