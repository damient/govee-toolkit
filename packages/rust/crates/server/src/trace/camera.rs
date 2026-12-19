//! The camera of the photo in the room: where it stands, where it looks, and
//! the pose that the points the user placed on the photo give.

use serde::{Deserialize, Serialize};

use super::geom::{M3, V3, add, apply, cross, dot, norm, rotation, solve, sub, transpose, unit};

/// The diagonal of a 36 × 24 mm frame, which a 35 mm equivalent focal length
/// refers to.
const FRAME_DIAGONAL_MM: f64 = 43.266_615;
/// The rounds of the fit of the pose.
const ROUNDS: usize = 60;
/// The step of the numeric derivative, in radians and in metres.
const STEP: f64 = 1e-6;
/// The pull of the camera block on the fit, in pixels per metre of the eye
/// and per unit of the turn matrix, at 4 anchors. Anchors that all sit on one
/// plane leave the pose free along a curve: this pull keeps it near the block.
/// It falls as `4 / n` with `n` anchors.
const PULL_M: f64 = 20.0;
const PULL_TURN: f64 = 60.0;
/// From this many anchors, the fit also finds the focal length. Below it,
/// `HOLD_FOCAL` keeps the focal length of the photo.
const FREE_FOCAL: usize = 6;
/// The pull on the focal length, in pixels per unit of its logarithm.
const HOLD_FOCAL: f64 = 1e5;
const LET_FOCAL: f64 = 5.0;
/// The parameters of the fit: the turn, the eye and the log of the focal
/// length.
const PARAMS: usize = 7;

/// Where the photo was taken from, in room metres: a camera block of the room.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Eye {
    pub(crate) eye: V3,
    pub(crate) forward: V3,
}

/// A point of the room and its place on the photo, in pixels.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Anchor {
    pub(crate) room: V3,
    pub(crate) px: [f64; 2],
}

/// The pose that Studio draws the room with on the photo.
#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Seen {
    pub(crate) eye: V3,
    /// The axes of the photo in the room: right, down and forward.
    pub(crate) right: V3,
    pub(crate) down: V3,
    pub(crate) forward: V3,
    /// Pixels.
    pub(crate) focal: f64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Camera {
    eye: V3,
    /// From the room to the frame of the photo: `x` right, `y` down, `z`
    /// forward.
    turn: M3,
    focal: f64,
    center: [f64; 2],
}

/// The axes of a camera that looks along `forward` and holds the photo level.
fn axes(forward: V3) -> M3 {
    let z = unit(forward);
    let right = cross(z, [0.0, 0.0, 1.0]);
    let x = if norm(right) < 1e-6 {
        [1.0, 0.0, 0.0]
    } else {
        unit(right)
    };
    [x, cross(z, x), z]
}

impl Camera {
    pub(crate) fn new(eye: &Eye, size: [f64; 2], focal_35mm: f64) -> Self {
        let [w, h] = size;
        Self {
            eye: eye.eye,
            turn: axes(eye.forward),
            focal: focal_35mm / FRAME_DIAGONAL_MM * w.hypot(h),
            center: [w / 2.0, h / 2.0],
        }
    }

    /// The pixel of a room point. `None` behind the camera.
    pub(crate) fn project(&self, p: V3) -> Option<[f64; 2]> {
        let x = apply(&self.turn, sub(p, self.eye));
        (x[2] > 1e-9).then(|| {
            [
                self.center[0] + self.focal * x[0] / x[2],
                self.center[1] + self.focal * x[1] / x[2],
            ]
        })
    }

    /// The unit ray in the room through a pixel.
    pub(crate) fn ray(&self, px: [f64; 2]) -> V3 {
        let local = [
            (px[0] - self.center[0]) / self.focal,
            (px[1] - self.center[1]) / self.focal,
            1.0,
        ];
        unit(apply(&transpose(&self.turn), local))
    }

    pub(crate) fn eye(&self) -> V3 {
        self.eye
    }

    /// The focal length as a 35 mm equivalent.
    pub(crate) fn focal_35mm(&self) -> f64 {
        self.focal * FRAME_DIAGONAL_MM / (2.0 * self.center[0]).hypot(2.0 * self.center[1])
    }

    pub(crate) fn seen(&self) -> Seen {
        let [right, down, forward] = self.turn;
        Seen {
            eye: self.eye,
            right,
            down,
            forward,
            focal: self.focal,
        }
    }

    /// This camera turned by the rotation vector of `step[0..3]`, moved by
    /// `step[3..6]`, and its focal length scaled by `exp(step[6])`.
    fn moved(&self, step: [f64; PARAMS]) -> Self {
        let [wx, wy, wz, dx, dy, dz, ds] = step;
        Self {
            eye: add(self.eye, [dx, dy, dz]),
            turn: mul_m(&self.turn, &rotation([wx, wy, wz])),
            focal: self.focal * ds.exp(),
            ..*self
        }
    }

    /// The pixel offsets of the anchors, two numbers each.
    fn residuals(&self, anchors: &[Anchor]) -> Vec<f64> {
        anchors
            .iter()
            .flat_map(|a| match self.project(a.room) {
                Some(p) => [p[0] - a.px[0], p[1] - a.px[1]],
                None => [1e4, 1e4],
            })
            .collect()
    }

    /// The anchor offsets, then the distance from `start` scaled by the pull.
    fn terms(&self, anchors: &[Anchor], start: &Self) -> Vec<f64> {
        let mut r = self.residuals(anchors);
        let fall = 4.0 / (anchors.len().max(4) as f64);
        r.extend(sub(self.eye, start.eye).map(|d| d * PULL_M * fall));
        for (row, base) in self.turn.iter().zip(&start.turn) {
            r.extend(sub(*row, *base).map(|d| d * PULL_TURN * fall));
        }
        let hold = if anchors.len() < FREE_FOCAL {
            HOLD_FOCAL
        } else {
            LET_FOCAL
        };
        r.push((self.focal / start.focal).ln() * hold);
        r
    }

    /// The root mean square distance between the anchors and their room points,
    /// in pixels.
    pub(crate) fn error(&self, anchors: &[Anchor]) -> f64 {
        if anchors.is_empty() {
            return 0.0;
        }
        let r = self.residuals(anchors);
        (dot_n(&r, &r) / anchors.len() as f64).sqrt()
    }

    /// The pose that puts the anchors on their pixels, from this one
    /// (Levenberg-Marquardt). Fewer than 4 anchors keep this pose. From 6
    /// anchors, the focal length moves too.
    pub(crate) fn fit(self, anchors: &[Anchor]) -> Self {
        if anchors.len() < 4 {
            return self;
        }
        let start = self;
        let mut now = self;
        let first = now.terms(anchors, &start);
        let mut cost = dot_n(&first, &first);
        let mut lambda = 1e-3;
        for _ in 0..ROUNDS {
            let r = now.terms(anchors, &start);
            let columns: Vec<Vec<f64>> = (0..PARAMS)
                .map(|k| {
                    let mut step = [0.0; PARAMS];
                    if let Some(s) = step.get_mut(k) {
                        *s = STEP;
                    }
                    let moved = now.moved(step).terms(anchors, &start);
                    moved.iter().zip(&r).map(|(m, x)| (m - x) / STEP).collect()
                })
                .collect();
            let mut a = [[0.0; PARAMS]; PARAMS];
            let mut g = [0.0; PARAMS];
            for (i, ci) in columns.iter().enumerate() {
                if let Some(gi) = g.get_mut(i) {
                    *gi = -dot_n(ci, &r);
                }
                for (j, cj) in columns.iter().enumerate() {
                    if let Some(cell) = a.get_mut(i).and_then(|row| row.get_mut(j)) {
                        *cell = dot_n(ci, cj);
                    }
                }
            }
            for (i, row) in a.iter_mut().enumerate() {
                if let Some(d) = row.get_mut(i) {
                    *d *= 1.0 + lambda;
                }
            }
            let Some(step) = solve(a, g) else { break };
            let next = now.moved(step);
            let terms = next.terms(anchors, &start);
            let next_cost = dot_n(&terms, &terms);
            if next_cost < cost {
                let gain = cost - next_cost;
                now = next;
                cost = next_cost;
                lambda = (lambda / 3.0).max(1e-9);
                if gain < 1e-10 {
                    break;
                }
            } else {
                lambda *= 4.0;
                if lambda > 1e8 {
                    break;
                }
            }
        }
        now
    }
}

fn dot_n(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// `a b`.
fn mul_m(a: &M3, b: &M3) -> M3 {
    let bt = transpose(b);
    a.map(|row| bt.map(|col| dot(row, col)))
}
