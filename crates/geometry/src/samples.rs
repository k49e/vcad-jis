//! Mesh fixtures use only the standard library. X is axial, YZ is the right view.
use std::f64::consts::TAU;
type V = [f64; 3];
type Faces = Vec<[V; 3]>;
fn quad(v: &mut Faces, a: V, b: V, c: V, d: V) {
    for tri in [[a, b, c], [a, c, d]] {
        if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
            v.push(tri)
        }
    }
}
pub fn revolve(points: &[(f64, f64)], n: usize) -> Faces {
    let mut faces = Vec::new();
    for j in 0..n {
        let p = |(x, r): (f64, f64), i: usize| {
            let phi = TAU * (i % n) as f64 / n as f64;
            [x, r * phi.cos(), r * phi.sin()]
        };
        for s in points.windows(2) {
            quad(
                &mut faces,
                p(s[0], j),
                p(s[0], j + 1),
                p(s[1], j + 1),
                p(s[1], j),
            )
        }
    }
    faces
}
pub fn shaft(n: usize) -> Faces {
    revolve(
        &[
            (0., 0.),
            (0., 8.),
            (20., 8.),
            (20., 12.),
            (45., 12.),
            (45., 16.),
            (60., 16.),
            (60., 10.),
            (90., 10.),
            (90., 0.),
        ],
        n,
    )
}
pub fn blind() -> Faces {
    revolve(
        &[
            (0., 0.),
            (0., 12.),
            (32., 12.),
            (32., 4.),
            (20., 4.),
            (20., 0.),
        ],
        96,
    )
}
pub fn sleeve() -> Faces {
    revolve(
        &[
            (0., 8.),
            (0., 14.),
            (25., 14.),
            (25., 20.),
            (32., 20.),
            (32., 8.),
            (0., 8.),
        ],
        96,
    )
}
pub fn plate() -> Faces {
    let mut faces = Vec::new();
    let n = 64;
    for col in 0..2 {
        for row in 0..2 {
            let y = 22. + 44. * col as f64;
            let z = 14. + 28. * row as f64;
            let p = |x: f64, r: f64, i: usize| {
                let phi = TAU * (i % n) as f64 / n as f64;
                let (a, b) = (phi.cos(), phi.sin());
                let m = a.abs().max(b.abs());
                if r == 0. {
                    [x, y + 22. * a / m, z + 14. * b / m]
                } else {
                    [x, y + r * a, z + r * b]
                }
            };
            for j in 0..n {
                for (x, r) in [(0., 3.), (12., 5.)] {
                    let mut vs = [p(x, r, j), p(x, 0., j), p(x, 0., j + 1), p(x, r, j + 1)];
                    if x == 0. {
                        vs.reverse()
                    }
                    quad(&mut faces, vs[0], vs[1], vs[2], vs[3]);
                }
                for ((x, r), (xx, rr)) in [
                    ((12., 5.), (9., 5.)),
                    ((9., 5.), (9., 3.)),
                    ((9., 3.), (0., 3.)),
                ] {
                    quad(
                        &mut faces,
                        p(x, r, j),
                        p(x, r, j + 1),
                        p(xx, rr, j + 1),
                        p(xx, rr, j),
                    )
                }
                let (a, b) = (p(0., 0., j), p(0., 0., j + 1));
                if [(1, 0.), (1, 88.), (2, 0.), (2, 56.)]
                    .iter()
                    .any(|&(d, s)| (a[d] - s).abs() < 1e-6 && (b[d] - s).abs() < 1e-6)
                {
                    quad(&mut faces, a, b, p(12., 0., j + 1), p(12., 0., j))
                }
            }
        }
    }
    faces
}
pub fn block() -> Faces {
    let corners = [[0., 0., 0.], [0., 38., 0.], [0., 38., 22.], [0., 0., 22.]];
    let end = corners.map(|[_, y, z]| [64., y, z]);
    let mut v = vec![];
    quad(&mut v, corners[3], corners[2], corners[1], corners[0]);
    quad(&mut v, end[0], end[1], end[2], end[3]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(&mut v, corners[i], corners[j], end[j], end[i])
    }
    v
}
pub fn bytes(faces: Faces) -> Vec<u8> {
    let mut buf = vec![0; 80];
    buf.extend((faces.len() as u32).to_le_bytes());
    for vertices in faces {
        buf.extend([0; 12]);
        for x in vertices.into_iter().flatten() {
            buf.extend((x as f32).to_le_bytes())
        }
        buf.extend([0; 2])
    }
    buf
}
