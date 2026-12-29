//! Points, corners and the view of a flat sheet from an angle.

/// A place on a picture. Whole numbers are the middle of a point, so the first one reaches from
/// -0.5 to 0.5.
pub type P = [f64; 2];

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

pub fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub fn mix(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

pub fn area(points: &[P]) -> f64 {
    let n = points.len();
    (0..n).map(|i| cross(points[i], points[(i + 1) % n])).sum::<f64>() * 0.5
}

/// Where two lines cross, each given by two points.
pub fn meet(a: [P; 2], b: [P; 2]) -> Option<P> {
    let (u, v) = (sub(a[1], a[0]), sub(b[1], b[0]));
    let d = cross(u, v);
    if d.abs() < 1e-9 * dist(a[0], a[1]) * dist(b[0], b[1]) {
        return None;
    }
    let t = cross(sub(b[0], a[0]), v) / d;
    Some(mix(a[0], a[1], t))
}

/// The outline around all points, clockwise on the screen.
pub fn hull(mut points: Vec<P>) -> Vec<P> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let half = |all: &mut dyn Iterator<Item = &P>| {
        let mut out: Vec<P> = Vec::new();
        for &p in all {
            while out.len() > 1 && cross(sub(out[out.len() - 1], out[out.len() - 2]), sub(p, out[out.len() - 1])) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut points.iter());
    out.extend(half(&mut points.iter().rev()));
    out
}

/// The four corners that enclose an outline with little more room than it needs.
pub fn four(mut outline: Vec<P>) -> Option<[P; 4]> {
    while outline.len() > 4 {
        let n = outline.len();
        // Takes away the side whose neighbours reach each other with the least new area.
        let best = (0..n)
            .filter_map(|i| {
                let (before, a, b, after) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n], outline[(i + 2) % n]);
                let p = meet([before, a], [after, b])?;
                // The neighbours have to meet outside of the side, not behind it.
                let outside = cross(sub(a, before), sub(p, a)).abs() < 1e-6 * (1.0 + dist(a, p)) * (1.0 + dist(before, a))
                    && (p[0] - a[0]) * (a[0] - before[0]) + (p[1] - a[1]) * (a[1] - before[1]) >= 0.0
                    && (p[0] - b[0]) * (b[0] - after[0]) + (p[1] - b[1]) * (b[1] - after[1]) >= 0.0;
                outside.then(|| (area(&[a, p, b]).abs(), i, p))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))?;
        let (_, i, p) = best;
        outline[i] = p;
        outline.remove((i + 1) % n);
    }
    outline.try_into().ok()
}

/// Puts corners into the order top left, top right, bottom right, bottom left.
pub fn ordered(mut q: [P; 4]) -> [P; 4] {
    if area(&q) < 0.0 {
        q.reverse();
    }
    // The first side is the one that lies most like the upper side of an upright page.
    let turn = |k: usize| {
        let (a, b) = (q[k], q[(k + 1) % 4]);
        (b[0] - a[0]) / dist(a, b).max(1e-9)
    };
    let first = (0..4).max_by(|a, b| turn(*a).total_cmp(&turn(*b))).unwrap_or(0);
    q.rotate_left(first);
    q
}

pub fn convex(q: &[P; 4]) -> bool {
    let turns = (0..4).map(|i| cross(sub(q[(i + 1) % 4], q[i]), sub(q[(i + 2) % 4], q[(i + 1) % 4])));
    let all: Vec<f64> = turns.collect();
    all.iter().all(|t| *t > 1e-6) || all.iter().all(|t| *t < -1e-6)
}

/// A view of a flat thing: nine numbers that carry a place on one plane to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View(pub [f64; 9]);

impl View {
    pub fn at(&self, p: P) -> P {
        let m = &self.0;
        let w = m[6] * p[0] + m[7] * p[1] + m[8];
        [(m[0] * p[0] + m[1] * p[1] + m[2]) / w, (m[3] * p[0] + m[4] * p[1] + m[5]) / w]
    }

    /// The view that brings four places to four others.
    pub fn between(from: &[P; 4], to: &[P; 4]) -> Option<Self> {
        let mut a = [[0.0f64; 9]; 8];
        for i in 0..4 {
            let ([x, y], [u, v]) = (from[i], to[i]);
            a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        for c in 0..8 {
            let best = (c..8).max_by(|i, j| a[*i][c].abs().total_cmp(&a[*j][c].abs()))?;
            if a[best][c].abs() < 1e-12 {
                return None;
            }
            a.swap(c, best);
            let row = a[c];
            for (r, other) in a.iter_mut().enumerate() {
                if r != c {
                    let f = other[c] / row[c];
                    (c..9).for_each(|k| other[k] -= f * row[k]);
                }
            }
        }
        let mut m = [1.0; 9];
        (0..8).for_each(|i| m[i] = a[i][8] / a[i][i]);
        m.iter().all(|v| v.is_finite()).then_some(Self(m))
    }
}

/// Width divided by height of the sheet whose corners were photographed, from how the camera must
/// have stood. After Zhang and He, "Whiteboard scanning and image enhancement" (2007). Assumes that
/// the photo was not cropped, so that the lens looks at its middle.
pub fn proportion(q: &[P; 4], size: [usize; 2]) -> f64 {
    let sides = |a: usize, b: usize| dist(q[a], q[b]);
    let plain = (sides(0, 1) + sides(3, 2)) / (sides(0, 3) + sides(1, 2)).max(1e-9);
    let long = size[0].max(size[1]) as f64;
    let c = [(size[0] as f64 - 1.0) * 0.5, (size[1] as f64 - 1.0) * 0.5];
    let unit = |p: P| [(p[0] - c[0]) / long, (p[1] - c[1]) / long, 1.0];
    // Named as in the paper: 1 top left, 2 top right, 3 bottom left, 4 bottom right
    let [m1, m2, m4, m3] = q.map(unit);
    let cr = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let k2 = dot(cr(m1, m4), m3) / dot(cr(m2, m4), m3);
    let k3 = dot(cr(m1, m4), m2) / dot(cr(m3, m4), m2);
    let n = |k: f64, m: [f64; 3]| [k * m[0] - m1[0], k * m[1] - m1[1], k * m[2] - m1[2]];
    let (n2, n3) = (n(k2, m2), n(k3, m3));
    // The length of the lens, squared. From nearly straight above it cannot be told.
    let lens = -(n2[0] * n3[0] + n2[1] * n3[1]) / (n2[2] * n3[2]);
    let found = if n2[2].abs() > 0.02 && n3[2].abs() > 0.02 && (0.2..6.0).contains(&lens) {
        lens
    } else {
        // What the main camera of most phones has
        0.75 * 0.75
    };
    let length = |n: [f64; 3]| (n[0] * n[0] + n[1] * n[1]) / found + n[2] * n[2];
    let r = (length(n2) / length(n3)).sqrt();
    if r.is_finite() && (0.7..1.43).contains(&(r / plain)) { r } else { plain }
}

/// Paper comes in few shapes. Close to one of them, the exact shape is the better guess.
pub fn known_paper(r: f64) -> f64 {
    let a4 = std::f64::consts::SQRT_2;
    let all = [a4, 11.0 / 8.5, 1.0];
    let near = all.iter().flat_map(|k| [*k, 1.0 / k]).min_by(|a, b| (a / r).ln().abs().total_cmp(&(b / r).ln().abs()));
    near.filter(|k| (k / r).ln().abs() < 0.035).unwrap_or(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    const Q: [P; 4] = [[10.0, 20.0], [200.0, 35.0], [220.0, 300.0], [5.0, 260.0]];

    #[test]
    fn a_view_goes_there_and_back() {
        let flat = [[0.0, 0.0], [100.0, 0.0], [100.0, 140.0], [0.0, 140.0]];
        let v = View::between(&flat, &Q).unwrap();
        let back = View::between(&Q, &flat).unwrap();
        for p in [[0.0, 0.0], [50.0, 70.0], [99.0, 3.0]] {
            assert!(dist(back.at(v.at(p)), p) < 1e-9);
        }
        for i in 0..4 {
            assert!(dist(v.at(flat[i]), Q[i]) < 1e-9);
        }
        assert!(View::between(&[[0.0, 0.0]; 4], &Q).is_none());
    }

    #[test]
    fn four_corners_from_an_outline_with_a_folded_corner() {
        let cut = vec![[10.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0], [0.0, 8.0]];
        let q = ordered(four(hull(cut)).unwrap());
        for (a, b) in q.iter().zip([[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]]) {
            assert!(dist(*a, b) < 1e-6, "{q:?}");
        }
    }

    #[test]
    fn corners_start_at_the_top_left() {
        for k in 0..4 {
            let mut q = Q;
            q.rotate_left(k);
            assert_eq!(ordered(q), Q);
            q.reverse();
            assert_eq!(ordered(q), Q);
        }
    }

    #[test]
    fn the_shape_of_the_sheet_survives_a_steep_view() {
        // A sheet of 210 x 297, seen by a lens of 0.75 long sides from an angle
        let (size, f) = ([3000usize, 4000usize], 0.75 * 4000.0);
        for (tilt, pan) in [(0.45f64, 0.0f64), (0.35, 0.3), (0.0, 0.0), (0.1, -0.4)] {
            let see = |x: f64, y: f64| {
                let (y1, z1) = (y * tilt.cos(), y * tilt.sin());
                let (x2, z2) = (x * pan.cos() - z1 * pan.sin(), x * pan.sin() + z1 * pan.cos());
                let z = z2 + 420.0;
                [f * x2 / z + 1499.5, f * y1 / z + 1999.5]
            };
            let q = [see(-105.0, -148.5), see(105.0, -148.5), see(105.0, 148.5), see(-105.0, 148.5)];
            let r = proportion(&q, size);
            assert!((r / (210.0 / 297.0) - 1.0).abs() < 0.01, "{tilt} {pan}: {r}");
            assert_eq!(known_paper(r), 1.0 / std::f64::consts::SQRT_2);
        }
        assert_eq!(known_paper(0.5), 0.5);
    }
}
