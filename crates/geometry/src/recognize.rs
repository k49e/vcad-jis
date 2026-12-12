//! Cylindrical strips: two projected vertices per facet and shared axial boundaries.
//! Each connected strip must fit one circle, cover enough azimuths and have consistent winding.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use vcad_jis_model::{Res, Settings};
use vcad_kernel_tessellate::TriangleMesh;
type V = [f64; 3];
type Key = [i64; 2];
type Segment = (Key, Key, f64, usize);
#[derive(Debug, Clone, Serialize)]
pub struct Cylinder {
    pub id: String,
    pub x: f64,
    pub end: f64,
    pub y: f64,
    pub z: f64,
    pub dia: f64,
    pub bore: bool,
    pub coverage: f64,
    pub residual: f64,
    pub facets: usize,
    pub first_face: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct Keyway {
    pub start: f64,
    pub end: f64,
    pub width: f64,
    pub depth: f64,
    pub bottom: f64,
    pub side: i32,
    pub rounded: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub axis: String,
    pub origin: V,
    pub size: V,
    pub cylinders: Vec<Cylinder>,
    pub keyways: Vec<Keyway>,
    pub excluded: Vec<String>,
    pub watertight: bool,
    pub warnings: Vec<String>,
}
pub fn round(n: f64) -> f64 {
    (n * 100000.).round() / 100000.
}
fn point(m: &TriangleMesh, i: u32) -> V {
    let j = 3 * i as usize;
    [
        m.vertices[j] as f64,
        m.vertices[j + 1] as f64,
        m.vertices[j + 2] as f64,
    ]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn rotate(p: V, i: usize) -> V {
    [p[i], p[(i + 1) % 3], p[(i + 2) % 3]]
}
fn key(y: f64, z: f64) -> Key {
    [(y * 1000.).round() as i64, (z * 1000.).round() as i64]
}
fn xy(k: Key) -> (f64, f64) {
    (k[0] as f64 / 1000., k[1] as f64 / 1000.)
}
fn fit(edges: &[Segment], lo: f64, hi: f64, sign: f64) -> Option<Cylinder> {
    let points: BTreeSet<_> = edges.iter().flat_map(|(a, b, ..)| [*a, *b]).collect();
    if points.len() < 16 || edges.len() < points.len() {
        return None;
    }
    let n = points.len() as f64;
    let (cy, cz) = points
        .iter()
        .map(|&p| xy(p))
        .fold((0., 0.), |(a, b), (y, z)| (a + y / n, b + z / n));
    let (mut yy, mut yz, mut zz, mut ry, mut rz) = (0., 0., 0., 0., 0.);
    for &p in &points {
        let (y, z) = xy(p);
        let (u, v) = (y - cy, z - cz);
        let w = (u * u + v * v) / 2.;
        yy += u * u;
        yz += u * v;
        zz += v * v;
        ry += u * w;
        rz += v * w;
    }
    let det = yy * zz - yz * yz;
    if det < 1e-9 {
        return None;
    }
    let y = cy + (zz * ry - yz * rz) / det;
    let z = cz + (yy * rz - yz * ry) / det;
    let radii: Vec<_> = points
        .iter()
        .map(|&p| {
            let (a, b) = xy(p);
            (a - y).hypot(b - z)
        })
        .collect();
    let radius = radii.iter().sum::<f64>() / n;
    let residual = radii.iter().map(|r| (r - radius).abs()).fold(0., f64::max);
    if radius < 0.05 || residual > 0.003 {
        return None;
    }
    let mut bins = [false; 180];
    let mut facing = 0i32;
    for &(a, b, orientation, _) in edges {
        let (ay, az) = xy(a);
        let (by, bz) = xy(b);
        let start = (az - z).atan2(ay - y);
        let delta = ((bz - z).atan2(by - y) - start + TAU * 1.5).rem_euclid(TAU) - TAU / 2.;
        if delta.abs() > 0.45 {
            return None;
        }
        for j in 0..=18 {
            let t = start + delta * (j as f64) / 18.;
            bins[((t.rem_euclid(TAU) * 180. / TAU) as usize) % 180] = true
        }
        facing += (orientation * delta * sign).signum() as i32;
    }
    let coverage = bins.iter().filter(|b| **b).count() as f64 / 180.;
    if coverage < 0.72 || facing.unsigned_abs() as usize != edges.len() {
        return None;
    }
    Some(Cylinder {
        id: String::new(),
        x: lo,
        end: hi,
        y: round(y),
        z: round(z),
        dia: (radius * 2000.).round() / 1000.,
        bore: facing < 0,
        coverage: round(coverage),
        residual: round(residual),
        facets: edges.len(),
        first_face: edges.iter().map(|e| e.3).min()?,
    })
}
fn strips(m: &TriangleMesh, axis: usize, sign: f64) -> Vec<Cylinder> {
    let mut strips = Vec::new();
    for (i, t) in m.indices.chunks_exact(3).enumerate() {
        let v = [t[0], t[1], t[2]].map(|idx| rotate(point(m, idx), axis));
        let [a, b, c] = v;
        let normal = cross(sub(b, a), sub(c, a));
        if normal[0].abs() > normal[1].hypot(normal[2]) * 0.0003 {
            continue;
        }
        let lo = a[0].min(b[0]).min(c[0]);
        let hi = a[0].max(b[0]).max(c[0]);
        if hi - lo < 0.001 {
            continue;
        }
        let keys = v.map(|p| key(p[1], p[2]));
        let Some(&other) = keys.iter().find(|&&x| x != keys[0]) else {
            continue;
        };
        if keys.iter().any(|&k| k != keys[0] && k != other) {
            continue;
        }
        let (y, z) = xy(keys[0]);
        let (u, w) = xy(other);
        let orient = normal[1] * (w - z) - normal[2] * (u - y);
        strips.push((lo, hi, (keys[0], other, orient, i)));
    }
    let mut results = vec![];
    // Bin by proximity to the first member, avoiding rounding across a fixed boundary.
    strips.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut i = 0;
    while i < strips.len() {
        let start = i;
        let lo = strips[i].0;
        while i < strips.len() && strips[i].0 - lo < 0.0005 {
            i += 1
        }
        strips[start..i]
            .sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2 .3.cmp(&b.2 .3)));
        let mut j = start;
        while j < i {
            let first = j;
            let hi = strips[j].1;
            while j < i && strips[j].1 - hi < 0.0005 {
                j += 1
            }
            if j - first < 16 {
                continue;
            }
            let edges: Vec<_> = strips[first..j].iter().map(|a| a.2).collect();

            let mut graph = BTreeMap::<Key, Vec<usize>>::new();
            for (i, e) in edges.iter().enumerate() {
                graph.entry(e.0).or_default().push(i);
                graph.entry(e.1).or_default().push(i)
            }
            let mut used = vec![false; edges.len()];
            while let Some((&start, _)) = graph.first_key_value() {
                let mut stack = vec![start];
                let mut part = vec![];
                while let Some(k) = stack.pop() {
                    if let Some(found) = graph.remove(&k) {
                        for i in found {
                            if !used[i] {
                                used[i] = true;
                                let edge = edges[i];
                                stack.push(edge.0);
                                stack.push(edge.1);
                                part.push(edge)
                            }
                        }
                    }
                }
                if let Some(item) = fit(&part, round(lo), round(hi), sign) {
                    results.push(item)
                }
            }
        }
    }
    results.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then_with(|| a.y.total_cmp(&b.y))
            .then_with(|| a.z.total_cmp(&b.z))
            .then_with(|| a.dia.total_cmp(&b.dia))
    });
    results
}
fn slots(m: &TriangleMesh, cylinders: &[Cylinder]) -> Vec<Keyway> {
    let mut planes = BTreeMap::<i64, Vec<V>>::new();
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|id| point(m, id));
        if (a[1] - b[1]).abs().max((a[1] - c[1]).abs()) < 1e-5 {
            planes
                .entry((a[1] * 10000.).round() as i64)
                .or_default()
                .extend([a, b, c]);
        }
    }
    let mut slots = vec![];
    for (_, p) in planes {
        let (lo, hi) = bounds(p.iter().copied());
        let width = hi[2] - lo[2];
        if width < 0.2 || hi[0] - lo[0] < width {
            continue;
        }
        for c in cylinders.iter().filter(|s| !s.bore && s.coverage < 0.995) {
            let side = (lo[1] - c.y).signum();
            let depth = c.dia / 2. - (lo[1] - c.y).abs();
            if depth <= 0.01
                || depth > c.dia * 0.4
                || width > c.dia * 0.7
                || ((lo[2] + hi[2]) / 2. - c.z).abs() > 0.003
                || lo[0] > c.end
                || hi[0] < c.x
            {
                continue;
            }
            let walls = [lo[2], hi[2]].iter().all(|z| {
                m.vertices.chunks_exact(3).any(|q| {
                    let (x, y, h) = (q[0] as f64, q[1] as f64, q[2] as f64);
                    (h - z).abs() < 0.003
                        && (y - lo[1]) * side > 0.005
                        && x >= lo[0] - 0.001
                        && x <= hi[0] + 0.001
                        && ((h - c.z).hypot(y - c.y) - c.dia / 2.).abs() < 0.01
                })
            });
            if !walls {
                continue;
            }
            let rounded = p
                .iter()
                .filter(|v| {
                    v[0] > hi[0] - width * 0.48
                        && ((v[0] - hi[0] + width / 2.).hypot(v[2] - c.z) - width / 2.).abs() < 0.01
                })
                .count()
                > 6;
            slots.push(Keyway {
                start: round(lo[0]),
                end: round(hi[0]),
                width: round(width),
                depth: round(depth),
                bottom: round(lo[1]),
                side: side as i32,
                rounded,
            });
            break;
        }
    }
    slots
}
fn bounds(v: impl Iterator<Item = V>) -> (V, V) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in v {
        for j in 0..3 {
            lo[j] = lo[j].min(p[j]);
            hi[j] = hi[j].max(p[j]);
        }
    }
    (lo, hi)
}
pub fn analyze(m: &mut TriangleMesh, c: &Settings) -> Res<Analysis> {
    let mut edges = std::collections::HashMap::new();
    let mut volume = 0.;
    for t in m.indices.chunks_exact(3) {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let e = edges.entry((a.min(b), a.max(b))).or_insert((0, 0));
            e.0 += 1;
            e.1 += if a < b { 1 } else { -1 }
        }
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| point(m, i));
        volume += dot(a, cross(b, c)) / 6.;
    }
    let watertight = volume.abs() > 1e-9 && edges.values().all(|q| *q == (2, 0));
    drop(edges);
    let (lo, hi) = bounds(
        m.vertices
            .chunks_exact(3)
            .map(|v| [v[0] as f64, v[1] as f64, v[2] as f64]),
    );
    let axes = ["x", "y", "z"];
    let mut best = None;
    for (i, name) in axes.iter().enumerate() {
        if c.axis.as_ref().is_some_and(|a| a != name) {
            continue;
        }
        let rings = strips(m, i, volume.signum());
        let score = rings
            .iter()
            .map(|r| r.coverage * r.dia * (r.end - r.x))
            .sum::<f64>();
        if best.as_ref().is_none_or(|(s, _, _)| score > *s) {
            best = Some((score, i, rings))
        }
    }
    let (_, axis, mut cylinders) = best.ok_or("axis must be x, y or z")?;
    if axis != 0 {
        for p in m.vertices.chunks_exact_mut(3) {
            p.rotate_left(axis)
        }
    }
    interrupted(m, &mut cylinders, volume.signum());
    cylinders.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then_with(|| a.y.total_cmp(&b.y))
            .then_with(|| a.z.total_cmp(&b.z))
    });
    for (i, ring) in cylinders.iter_mut().enumerate() {
        ring.id = format!("C{}", i + 1)
    }
    let mut warnings = vec![];
    if cylinders.iter().any(|r| r.facets < 48) {
        warnings.push("分割数の少ない円筒候補。正多角形との区別を確認".into())
    }
    if !c
        .exclude
        .iter()
        .all(|id| cylinders.iter().any(|r| r.id == *id))
    {
        return Err("除外する面IDを確認".into());
    }
    if !watertight {
        warnings.push("閉じた単一方向の面を確認できません。形状寸法は保留".into());
        cylinders.clear()
    }
    if cylinders.len() > 256 {
        warnings.push("円筒が多いため自動記入は先頭256件を検討".into());
        cylinders.truncate(256)
    }
    let keyways = if c.exclude.is_empty() {
        slots(m, &cylinders)
    } else {
        slots(
            m,
            &cylinders
                .iter()
                .filter(|s| !c.exclude.contains(&s.id))
                .cloned()
                .collect::<Vec<_>>(),
        )
    };
    let size = rotate(sub(hi, lo), axis);
    Ok(Analysis {
        axis: axes[axis].into(),
        size,
        origin: rotate(lo, axis),
        cylinders,
        keyways,
        excluded: c.exclude.clone(),
        watertight,
        warnings,
    })
}

// Interrupted outer lands (a slot can split both end rings into uneven tessellations).
fn interrupted(m: &TriangleMesh, rings: &mut Vec<Cylinder>, sign: f64) {
    let Some(base) = rings
        .iter()
        .filter(|c| !c.bore)
        .max_by(|a, b| a.dia.total_cmp(&b.dia))
    else {
        return;
    };
    let (y, z) = (base.y, base.z);
    let mut groups = BTreeMap::<i64, Vec<(f64, f64, Segment)>>::new();
    for (i, t) in m.indices.chunks_exact(3).enumerate() {
        let v = [t[0], t[1], t[2]].map(|idx| point(m, idx));
        let r = v.map(|p| (p[1] - y).hypot(p[2] - z));
        if r.iter().any(|a| (a - r[0]).abs() > 0.002) {
            continue;
        }
        let [a, b, c] = v;
        let n = cross(sub(b, a), sub(c, a));
        if (n[1] * (a[1] - y) + n[2] * (a[2] - z)) * sign <= 0. {
            continue;
        }
        let lo = a[0].min(b[0]).min(c[0]);
        let hi = a[0].max(b[0]).max(c[0]);
        if hi - lo < 0.001 {
            continue;
        }
        let j = if (a[1] - b[1]).hypot(a[2] - b[2]) > (a[1] - c[1]).hypot(a[2] - c[2]) {
            b
        } else {
            c
        };
        let orient = n[1] * (j[2] - a[2]) - n[2] * (j[1] - a[1]);
        groups
            .entry((r[0] * 1000.).round() as i64)
            .or_default()
            .push((lo, hi, (key(a[1], a[2]), key(j[1], j[2]), orient, i)));
    }
    for (_, mut v) in groups {
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut i = 0;
        while i < v.len() {
            let start = i;
            let lo = v[i].0;
            let mut hi = v[i].1;
            while i < v.len() && v[i].0 <= hi + 0.0001 {
                hi = hi.max(v[i].1);
                i += 1
            }
            let edges: Vec<_> = v[start..i].iter().map(|v| v.2).collect();
            if let Some(r) = fit(&edges, round(lo), round(hi), sign) {
                if !r.bore
                    && !rings.iter().any(|s| {
                        (s.x - r.x).abs() < 0.003
                            && (s.dia - r.dia).abs() < 0.003
                            && (s.end - r.end).abs() < 0.003
                    })
                {
                    rings.push(r)
                }
            }
        }
    }
}
