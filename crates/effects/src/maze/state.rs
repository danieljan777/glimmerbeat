//! The route and the runner. No GPU here.

use crate::stardust::Rng;
use glimmerbeat_analysis::AudioFeatures;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Cells to a side of the grid, which wraps around.
pub const GRID: usize = 64;

const AHEAD: usize = 24;
const BEHIND: usize = 8;
/// Cells a second without a tempo, and at a stroll in silence.
const TROT: f32 = 1.2;
const STROLL: f32 = 0.5;
const EASE: f32 = 0.7;
const SURGE_SECONDS: f32 = 3.0;
const SURGE_REST: f32 = 8.0;
/// Most the speed is bent to bring cell borders onto the beat.
const BEND: f32 = 0.25;

type Cell = [i32; 2];

/// East, north, west, south.
fn step(dir: i32) -> Cell {
    [[1, 0], [0, 1], [-1, 0], [0, -1]][dir.rem_euclid(4) as usize]
}

fn moved(cell: Cell, dir: i32) -> Cell {
    let by = step(dir);
    let wrap = |v: i32| v.rem_euclid(GRID as i32);
    [wrap(cell[0] + by[0]), wrap(cell[1] + by[1])]
}

/// One cell of the route.
struct Stretch {
    cell: Cell,
    /// Heading on the way in.
    dir: i32,
    /// 1 turns left, -1 right, 0 goes straight.
    turn: i32,
    /// Side passages opened along with it.
    sides: Vec<Cell>,
}

pub struct MazeState {
    rng: Rng,
    /// How many route cells and side passages keep each cell open.
    uses: [u8; GRID * GRID],
    route: VecDeque<Stretch>,
    /// Where the runner is in `route`.
    at: usize,
    /// How far through that cell, 0..1.
    along: f32,
    /// Cells entered since the start; turns fall on even ones.
    entered: u64,
    /// Cells of route laid since the start.
    laid: u64,
    speed: f32,
    boost: f32,
    rest: f32,
    /// Where the next cell goes, and how many cells until the next turn.
    next: (Cell, i32),
    until_turn: u32,
}

impl MazeState {
    pub fn new(seed: u64) -> Self {
        let mut state = Self {
            rng: Rng::new(seed),
            uses: [0; GRID * GRID],
            route: VecDeque::new(),
            at: 0,
            along: 0.0,
            entered: 0,
            laid: 0,
            speed: TROT,
            boost: 0.0,
            rest: 0.0,
            next: ([GRID as i32 / 2; 2], 1),
            until_turn: 4,
        };
        state.build();
        state
    }

    pub fn open(&self, x: i32, y: i32) -> bool {
        let wrap = |v: i32| v.rem_euclid(GRID as i32) as usize;
        self.uses[wrap(y) * GRID + wrap(x)] > 0
    }

    fn mark(&mut self, cell: Cell, by: i8) {
        let uses = &mut self.uses[cell[1] as usize * GRID + cell[0] as usize];
        *uses = uses.saturating_add_signed(by);
    }

    /// Open cells around a candidate stretch of the route: fewer is tidier.
    fn crowding(&self, mut cell: Cell, dir: i32, cells: u32) -> usize {
        let mut around = 0;
        for _ in 0..cells {
            cell = moved(cell, dir);
            for way in [dir + 1, dir - 1] {
                let side = moved(cell, way);
                around += usize::from(self.open(side[0], side[1]));
            }
            around += 2 * usize::from(self.open(cell[0], cell[1]));
        }
        around
    }

    /// Lays route until there is enough ahead.
    fn build(&mut self) {
        while self.route.len() < self.at + 1 + AHEAD {
            let (cell, dir) = self.next;
            self.laid += 1;
            let mut turn = 0;
            if self.until_turn == 0 {
                // Even numbers of cells from turn to turn keep turns on the beat.
                let cells = 2 * (1 + (self.rng.next() * 3.0) as u32);
                let first = if self.rng.next() < 0.5 { 1 } else { -1 };
                turn = first;
                if self.crowding(cell, dir - first, cells) < self.crowding(cell, dir + first, cells) {
                    turn = -first;
                }
                self.until_turn = cells;
            }
            self.until_turn -= 1;
            let mut sides = Vec::new();
            if turn == 0 && self.laid % 3 == 2 && self.rng.next() < 0.7 {
                let way = dir + if self.rng.next() < 0.5 { 1 } else { -1 };
                let mut side = cell;
                for _ in 0..1 + (self.rng.next() * 2.0) as u32 {
                    side = moved(side, way);
                    sides.push(side);
                }
            }
            self.mark(cell, 1);
            for &side in &sides {
                self.mark(side, 1);
            }
            self.route.push_back(Stretch { cell, dir, turn, sides });
            let out = dir + turn;
            self.next = (moved(cell, out), out.rem_euclid(4));
        }
    }

    pub fn update(&mut self, f: &AudioFeatures, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.rest = (self.rest - dt).max(0.0);
        self.boost = (self.boost - dt).max(0.0);
        if f.surge > 0.0 && self.rest == 0.0 && !f.silent {
            self.boost = SURGE_SECONDS;
            self.rest = SURGE_REST;
        }
        let beat = f.tempo > 0.0 && !f.silent;
        let cells_per_beat = if self.boost > 0.0 { 2.0 } else { 1.0 };
        let target = if f.silent {
            STROLL
        } else {
            cells_per_beat * if beat { f.tempo / 60.0 } else { TROT }
        };
        self.speed += (target - self.speed) * (1.0 - (-dt / EASE).exp());
        let mut bend = 0.0;
        if beat {
            // How far, in cells, the runner is behind where the beat puts it.
            let here = (self.entered % 2) as f32 + self.along;
            let span = cells_per_beat;
            let behind = (f.beat_phase * cells_per_beat - here + span / 2.0).rem_euclid(span) - span / 2.0;
            bend = (2.0 * behind).clamp(-BEND, BEND);
        }
        self.along += self.speed * (1.0 + bend) * dt;
        while self.along >= 1.0 {
            self.along -= 1.0;
            self.entered += 1;
            self.at += 1;
            if self.at > BEHIND {
                let gone = self.route.pop_front().expect("the route is long");
                self.at -= 1;
                self.mark(gone.cell, -1);
                for side in gone.sides {
                    self.mark(side, -1);
                }
            }
            self.build();
        }
    }

    /// In cells of the grid, 0..GRID.
    pub fn position(&self) -> [f32; 2] {
        let s = &self.route[self.at];
        let centre = [s.cell[0] as f32 + 0.5, s.cell[1] as f32 + 0.5];
        let way = step(s.dir);
        let half = [way[0] as f32 / 2.0, way[1] as f32 / 2.0];
        let place = |i: usize| {
            let v = if s.turn == 0 {
                centre[i] - half[i] + 2.0 * half[i] * self.along
            } else {
                // A quarter circle about the inner corner.
                let out = step(s.dir + s.turn);
                let out = out[i] as f32 / 2.0;
                let (sin, cos) = (self.along * FRAC_PI_2).sin_cos();
                centre[i] - half[i] + out - out * cos + half[i] * sin
            };
            v.rem_euclid(GRID as f32)
        };
        [place(0), place(1)]
    }

    /// Radians, 0 along x.
    pub fn heading(&self) -> f32 {
        let s = &self.route[self.at];
        (s.dir as f32 * FRAC_PI_2 + s.turn as f32 * self.along * FRAC_PI_2).rem_euclid(TAU)
    }

    /// Cells run since the start.
    pub fn distance(&self) -> f64 {
        self.entered as f64 + f64::from(self.along)
    }

    pub fn turning(&self) -> bool {
        self.route[self.at].turn != 0
    }

    /// Cells a second.
    pub fn speed(&self) -> f32 {
        self.speed
    }
}
