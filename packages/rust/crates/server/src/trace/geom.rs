pub(super) type V3 = [f64; 3];

pub(super) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn mul(a: V3, k: f64) -> V3 {
    a.map(|x| x * k)
}

pub(super) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(super) fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// A zero vector stays zero.
pub(super) fn unit(a: V3) -> V3 {
    let n = norm(a);
    if n == 0.0 { a } else { mul(a, 1.0 / n) }
}

/// Rows of a 3 × 3 matrix.
pub(super) type M3 = [V3; 3];

pub(super) fn apply(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

pub(super) fn transpose(m: &M3) -> M3 {
    [
        [m[0][0], m[1][0], m[2][0]],
        [m[0][1], m[1][1], m[2][1]],
        [m[0][2], m[1][2], m[2][2]],
    ]
}

/// The rotation of angle `|w|` about `w` (Rodrigues).
pub(super) fn rotation(w: V3) -> M3 {
    let angle = norm(w);
    if angle < 1e-12 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let [x, y, z] = mul(w, 1.0 / angle);
    let (s, c) = angle.sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

/// Solves `a x = b` by Gauss elimination with partial pivoting. A singular
/// system gives `None`.
// Every index is below `N`.
#[allow(clippy::indexing_slicing)]
pub(super) fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for col in 0..N {
        let pivot = (col..N).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-15 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..N {
            let f = a[row][col] / a[col][col];
            for k in col..N {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; N];
    for row in (0..N).rev() {
        let rest: f64 = (row + 1..N).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - rest) / a[row][row];
    }
    Some(x)
}

/// The points of a polyline at the arc fractions `fractions`, each 0 to 1.
#[cfg(test)]
pub(super) fn along<const D: usize>(line: &[[f64; D]], fractions: &[f64]) -> Vec<[f64; D]> {
    let gaps: Vec<f64> = line
        .windows(2)
        .map(|w| match w {
            [a, b] => a
                .iter()
                .zip(b)
                .map(|(x, y)| (y - x) * (y - x))
                .sum::<f64>()
                .sqrt(),
            _ => 0.0,
        })
        .collect();
    let total: f64 = gaps.iter().sum();
    let Some(first) = line.first().copied() else {
        return Vec::new();
    };
    fractions
        .iter()
        .map(|f| {
            let mut s = f.clamp(0.0, 1.0) * total;
            for (k, gap) in gaps.iter().enumerate() {
                if s <= *gap || k + 1 == gaps.len() {
                    let a = line.get(k).copied().unwrap_or(first);
                    let b = line.get(k + 1).copied().unwrap_or(a);
                    let r = if *gap > 0.0 { (s / gap).min(1.0) } else { 0.0 };
                    return std::array::from_fn(|i| {
                        let (x, y) = (
                            a.get(i).copied().unwrap_or(0.0),
                            b.get(i).copied().unwrap_or(0.0),
                        );
                        x + (y - x) * r
                    });
                }
                s -= gap;
            }
            first
        })
        .collect()
}
