//! Full axial section for verified hollow solids of revolution.
//! Slice the actual triangles. Reject open or ambiguous sections instead of filling voids.
use vcad_jis_model::Res;
use vcad_kernel_drafting::{LineClass as L, Point2D as P, SheetLine};
use vcad_kernel_tessellate::TriangleMesh;
pub fn slice(
    m: &TriangleMesh,
    plane: f64,
    origin: [f64; 2],
    k: f64,
    pitch: f64,
) -> Res<Vec<SheetLine>> {
    let [ox, oz] = origin;
    let mut edges = Vec::new();
    let cut = plane + 1.37e-7;
    for t in m.indices.chunks_exact(3) {
        let mut ends = [P::new(0., 0.); 2];
        let mut n = 0;
        for i in 0..3 {
            let a = &m.vertices[(t[i] * 3) as usize..];
            let b = &m.vertices[(t[(i + 1) % 3] * 3) as usize..];
            if (a[1] as f64 > cut) != (b[1] as f64 > cut) {
                let f = (cut - a[1] as f64) / (b[1] as f64 - a[1] as f64);
                let coordinate = |j: usize| (a[j] as f64 + (b[j] as f64 - a[j] as f64) * f) * k;
                ends[n] = P::new(ox + coordinate(0), oz + coordinate(2));
                n += 1;
            }
        }
        if n == 2 {
            edges.push(SheetLine {
                start: ends[0],
                end: ends[1],
                class: L::Section,
            })
        }
    }
    if edges.len() < 4 {
        return Err("断面の閉領域が不足".into());
    }
    let mut fill = vec![];
    // Offset is measured in x−y. Perpendicular spacing is smaller by √2.
    let mut at = -296.827;
    while at < 420. {
        let mut points = vec![];
        for e in &edges {
            let (a, b) = (e.start, e.end);
            let (l, r) = (a.x - a.y, b.x - b.y);
            if l.min(r) <= at && at < l.max(r) {
                points.push(a.x + (b.x - a.x) * (at - l) / (r - l))
            }
        }
        points.sort_by(f64::total_cmp);
        if points.len() % 2 != 0 {
            return Err("断面が開いています".into());
        }
        for pair in points.chunks_exact(2) {
            fill.push(SheetLine {
                start: P::new(pair[0], pair[0] - at),
                end: P::new(pair[1], pair[1] - at),
                class: L::Hatch,
            })
        }
        at += pitch * std::f64::consts::SQRT_2;
    }
    edges.extend(fill);
    Ok(edges)
}
