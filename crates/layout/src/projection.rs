use super::*;
use std::f64::consts::{PI, TAU};
use vcad_kernel_tessellate::TriangleMesh;
fn pt(x: f64, y: f64) -> P {
    P::new(x, y)
}
fn line(s: &mut DrawingSheet, l: L, a: P, b: P) {
    s.lines.push(SheetLine {
        class: l,
        start: a,
        end: b,
    })
}
fn txt(s: &mut DrawingSheet, x: f64, y: f64, h: f64, t: &str) {
    s.texts.push(RenderedText::new(pt(x, y), t, h))
}
fn arrow(s: &mut DrawingSheet, p: P, dx: f64, dy: f64, len: f64) {
    let side = |a: f64| pt(p.x + len * (dx + a * dy), p.y + len * (dy - a * dx));
    s.polygons.push(SheetPolygon {
        class: L::Dimension,
        points: vec![p, side(0.16), side(-0.16)],
    })
}
fn number(v: f64, n: usize) -> String {
    let s = format!("{v:.n$}");
    if n == 0 {
        s
    } else {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
fn dim(s: &mut DrawingSheet, d: &Dim, o: P, k: f64, c: &Settings) -> Res<Placed> {
    let pos = |[x, y]: [f64; 2]| pt(o.x + x * k, o.y + y * k);
    let swap = |p: P| if d.vertical { pt(p.y, p.x) } else { p };
    let (mut a, mut b) = (swap(pos(d.a)), swap(pos(d.b)));
    if b.x < a.x {
        std::mem::swap(&mut a, &mut b)
    }
    if b.x - a.x < 0.001 || d.offset.abs() < 5. {
        return Err("dimension span zero or offset < 5 mm".into());
    }
    let dir = d.offset.signum();
    let y = (if dir < 0. { a.y.min(b.y) } else { a.y.max(b.y) }) + d.offset;
    let pair = |p: P| [swap(p).x, swap(p).y];
    engineering::PaperDim {
        a: pair(a),
        b: pair(b),
        at: y,
        vertical: d.vertical,
        prefix: d.prefix.clone(),
        scale: k,
        notation: d.notation.clone(),
    }
    .place(s, c)
}
// Closed curves are only recovered on request. Verify the radial residual and coverage
// before replacing a polygon. Leave partial and mixed-visibility arcs untouched.
fn circles(
    s: &mut DrawingSheet,
    v: &mut ProjectedView,
    center: P,
    k: f64,
    rings: &[&recognize::Cylinder],
) -> Vec<Value> {
    let mut facts = vec![];
    let mid = v.bounds.center();
    let mut marks = vec![];
    // Re-use measured 3D surfaces. Only promote closed, consistently visible
    // projected edges to circles, leaving partial arcs as tessellated lines.
    for ring in rings {
        let axis = pt(ring.y, ring.z);
        let radius = ring.dia / 2.0;
        let hit = |p: P| (p.distance(&axis) - radius).abs() < 0.002;
        let mut matches = vec![];
        for (i, e) in v.edges.iter().enumerate() {
            if hit(e.start) && hit(e.end) {
                matches.push(i)
            }
        }
        let mut found = None;
        for vis in [Visibility::Visible, Visibility::Hidden] {
            let mut bins = [false; 180];
            let mut count = 0;
            for &i in &matches {
                let e = &v.edges[i];
                if e.visibility != vis {
                    continue;
                }
                let angle = |p: P| (p.y - axis.y).atan2(p.x - axis.x);
                let start = angle(e.start);
                let delta = (angle(e.end) - start + PI).rem_euclid(TAU) - PI;
                if delta.abs() > 0.35 {
                    continue;
                }
                count += 1;
                for j in 0..=20 {
                    bins[((start + delta * j as f64 / 20.).rem_euclid(TAU) * 180. / TAU) as usize
                        % 180] = true
                }
            }
            if count >= 20 && bins.iter().all(|x| *x) {
                found = Some(vis);
                break;
            }
        }
        let Some(vis) = found else { continue };
        let p = pt(
            center.x + (axis.x - mid.x) * k,
            center.y + (axis.y - mid.y) * k,
        );
        let l = if vis == Visibility::Visible {
            L::Visible
        } else {
            L::Hidden
        };
        s.arcs.push(SheetArc {
            class: l,
            arc: RenderedArc::new(p, radius * k, 0., TAU),
        });
        v.edges
            .retain(|e| !(hit(e.start) && hit(e.end) && e.start.distance(&e.end) < 0.35 * radius));
        if vis == Visibility::Visible && axis.distance(&mid) > 0.01 {
            marks.push((p, radius * k))
        }
        facts.push(json!({"diameter_mm":ring.dia,"center_mm":[axis.x,axis.y],"visibility":vis}));
    }
    marks.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, (p, r)) in marks.iter().enumerate() {
        if marks[..i].iter().any(|(q, _)| p.distance(q) < 0.03) {
            continue;
        }
        let u = r + 2.;
        line(s, L::Center, pt(p.x - u, p.y), pt(p.x + u, p.y));
        if (p.x - center.x).abs() > 0.01 {
            line(s, L::Center, pt(p.x, p.y - u), pt(p.x, p.y + u))
        }
    }
    facts
}
fn frame(s: &mut DrawingSheet, c: &Settings, k: f64) {
    let m = s.margin;
    for (x1, y1, x2, y2) in [
        (m, 48., 420. - m, 48.),
        (224., m, 224., 48.),
        (224., 26., 420. - m, 26.),
        (304., m, 304., 26.),
        (359., m, 359., 26.),
    ] {
        line(s, L::Dimension, pt(x1, y1), pt(x2, y2))
    }
    txt(
        s,
        117.,
        41.,
        3.5,
        "投影確認用    /    寸法・指示事項は要照合",
    );
    for (i, t) in c.notes.iter().enumerate() {
        txt(s, 117., 33. - 7.5 * i as f64, 3.4, t)
    }
    for (x1, y1, x2, y2) in [
        (224., 37., 420. - m, 37.),
        (304., 26., 304., 37.),
        (359., 26., 359., 37.),
    ] {
        line(s, L::Dimension, pt(x1, y1), pt(x2, y2))
    }
    txt(s, 317., 42.5, 5., &c.title);
    for (key, val, x) in [
        ("所属", &c.organization, 264.),
        ("作成日", &c.date, 331.5),
        ("署名", &c.author, 384.5),
    ] {
        txt(s, x, 31.5, 3.2, &format!("{key}   {val}"));
    }
    txt(s, 264., 18., 4., &c.number);
    let scale = if k >= 1. {
        format!("{} : 1", number(k, 4))
    } else {
        format!("1 : {}", number(1. / k, 4))
    };
    txt(s, 331.5, 18., 3.6, &format!("尺度  {scale}"));
    txt(s, 371., 18., 3.2, "第三角法");
    // B 0001:2019 §8.3 Fig. 14. Small end faces the circular view.
    let center = pt(387., 18.);
    for radius in [2.25, 4.5] {
        s.arcs.push(SheetArc {
            class: L::Border,
            arc: RenderedArc::new(center, radius, 0., TAU),
        })
    }
    for (a, b) in [
        (pt(394., 15.75), pt(405., 13.5)),
        (pt(405., 13.5), pt(405., 22.5)),
        (pt(405., 22.5), pt(394., 20.25)),
        (pt(394., 20.25), pt(394., 15.75)),
    ] {
        line(s, L::Border, a, b)
    }
    line(s, L::Center, pt(381., 18.), pt(407., 18.));
    line(s, L::Center, pt(387., 12.), pt(387., 24.));
}
// The kernel emits edges in hash-map order, and two facets can share the
// same silhouette. Use a stable direction and collapse identical fragments.
// Work only on view edges: title fields and dimension order are significant.
fn normalize_edges(edges: &mut Vec<SheetLine>) {
    let cmp = |a: P, b: P| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y));
    for e in edges.iter_mut() {
        if cmp(e.start, e.end).is_gt() {
            std::mem::swap(&mut e.start, &mut e.end)
        }
    }
    edges.sort_unstable_by(|a, b| {
        (a.class as u8)
            .cmp(&(b.class as u8))
            .then_with(|| cmp(a.start, b.start))
            .then_with(|| cmp(a.end, b.end))
    });
    edges.dedup_by(|a, b| a.class == b.class && a.start == b.start && a.end == b.end);
}

pub fn draw(m: &TriangleMesh, c: &Settings, rings: &[&recognize::Cylinder]) -> Res<Page> {
    let f = project_mesh(m, ViewDirection::Front);
    let mut r = project_mesh(m, ViewDirection::Right);
    let b = f.bounds;
    let rb = r.bounds;
    let (w, h, depth) = (b.width(), b.height(), rb.width());
    if !b.is_valid() || !rb.is_valid() || w.min(h).min(depth) < 0.001 {
        return Err("projection has no extent".into());
    }
    let fits = |k: f64| (w + depth) * k <= 298. && h.max(rb.height()) * k <= 154.;
    let k = if c.scale == 0. {
        c.standard
            .layout
            .scales
            .iter()
            .copied()
            .find(|x| fits(*x))
            .ok_or("no fitting scale")?
    } else {
        c.scale
    };
    if !fits(k) {
        return Err("requested scale will not fit A3 layout".into());
    }
    let mut s = DrawingSheet::new(SheetSize::A3);
    let margin = c.standard.a3_margin_mm;
    if (margin - 10.).abs() > 1e-8 {
        let delta = margin - 10.;
        s.margin = margin;
        for e in &mut s.lines {
            for p in [&mut e.start, &mut e.end] {
                p.x += if p.x < 210. { delta } else { -delta };
                p.y += if p.y < 148. { delta } else { -delta };
            }
        }
    }
    let (fc, rc) = (
        pt(210. - depth * k / 2. - 31., 166.),
        pt(
            210. + w * k / 2. + 31.,
            166. + (rb.center().y - b.center().y) * k,
        ),
    );
    let o = pt(fc.x - k * b.center().x, fc.y - k * b.center().y);
    let circ = if c.recover_circles {
        circles(&mut s, &mut r, rc, k, rings)
    } else {
        vec![]
    };
    let mut edges = DrawingSheet::new(SheetSize::A3);
    edges.lines.clear();
    edges.add_projected_view(&f, fc, k);
    edges.add_projected_view(&r, rc, k);
    normalize_edges(&mut edges.lines);
    s.lines.append(&mut edges.lines);
    s.arcs.append(&mut edges.arcs);
    s.polygons.append(&mut edges.polygons);
    s.texts.append(&mut edges.texts);
    if !c.hidden_right {
        s.lines
            .retain(|l| l.class != L::Hidden || l.start.x < rc.x - depth * k / 2. - 1.);
        s.arcs.retain(|a| a.class != L::Hidden)
    }
    if c.center_axes {
        for (p, d) in [(fc, w), (rc, depth)] {
            let a = d * k / 2. + 4.;
            line(&mut s, L::Center, pt(p.x - a, p.y), pt(p.x + a, p.y))
        }
        let a = rb.height() * k / 2. + 4.;
        line(&mut s, L::Center, pt(rc.x, rc.y - a), pt(rc.x, rc.y + a));
    }
    // Only accept a coaxial annular blank whose inner edge represents the tip.
    // This adds the two convention lines in the axial view, not any real teeth.
    if let Some(g) = &c.internal_gear {
        let mut ds = s
            .arcs
            .iter()
            .filter(|a| a.class == L::Visible && a.arc.center.distance(&rc) < 0.02)
            .map(|a| 2. * a.arc.radius / k)
            .collect::<Vec<_>>();
        ds.sort_by(f64::total_cmp);
        if ds.len() != 2
            || (ds[0] - g.tip).abs() > 0.01
            || !(0. < g.tip && g.tip < g.pitch && g.pitch < g.root && g.root < ds[1])
        {
            return Err(
                "internal gear needs a matching concentric tip and tip < pitch < root < OD".into(),
            );
        }
        for (d, class) in [(g.pitch, L::Center), (g.root, L::Dimension)] {
            s.arcs.push(SheetArc {
                class,
                arc: RenderedArc::new(rc, d * k / 2., 0., TAU),
            });
        }
    }
    for z in &c.leaders {
        let a = &s
            .arcs
            .iter()
            .find(|a| {
                a.class == L::Visible
                    && (2. * a.arc.radius / k - z.diameter).abs() < 0.008
                    && (a.arc.center.x - rc.x - k * (z.center[0] - rb.center().x)).abs() < 0.015
                    && (a.arc.center.y - rc.y - k * (z.center[1] - rb.center().y)).abs() < 0.015
            })
            .ok_or("leader target moved or missing: check hole location and diameter")?
            .arc;
        let pcd = z.center[0].hypot(z.center[1]);
        let group = |dia: f64| {
            s.arcs
                .iter()
                .filter(|q| {
                    q.class == L::Visible
                        && (2. * q.arc.radius / k - dia).abs() < 0.008
                        && (q.arc.center.distance(&rc) / k - pcd).abs() < 0.015
                })
                .count()
        };
        if let Some(n) = z.count {
            if n == 0 || group(z.diameter) != n || !z.text.starts_with(&format!("{n}×")) {
                return Err("count or prefix differs from detected holes on pitch circle".into());
            }
            if let Some(bore) = z.bore {
                if group(bore) != n
                    || !s.arcs.iter().any(|q| {
                        q.class == L::Visible
                            && (q.arc.radius * 2. / k - bore).abs() < 0.008
                            && q.arc.center.distance(&a.center) < 0.015
                    })
                {
                    return Err("missing concentric bore".into());
                }
            }
        }
        let elbow = pt(rc.x + z.elbow[0], rc.y + z.elbow[1]);
        let dist = a.center.distance(&elbow);
        if dist <= a.radius + 3. || z.length.abs() < 5. {
            return Err("invalid callout position".into());
        }
        let u = (elbow.x - a.center.x) / dist;
        let v = (elbow.y - a.center.y) / dist;
        let tip = pt(a.center.x + a.radius * u, a.center.y + a.radius * v);
        arrow(&mut s, tip, u, v, c.arrow);
        line(&mut s, L::Dimension, tip, elbow);
        line(&mut s, L::Dimension, elbow, pt(elbow.x + z.length, elbow.y));
        let x = elbow.x + z.length / 2.;
        txt(&mut s, x, elbow.y + 3.7, c.text, &z.text);
        if !z.note.is_empty() {
            txt(&mut s, x, elbow.y - 4., c.text * 0.92, &z.note)
        }
    }
    frame(&mut s, c, k);
    let counts = [s.lines.len(), s.texts.len(), s.polygons.len()];
    let mut dimensions = vec![];
    let auto = [
        Dim {
            a: [b.min_x, b.min_y],
            b: [b.max_x, b.min_y],
            offset: -19.,
            vertical: false,
            prefix: String::new(),
            notation: Default::default(),
        },
        Dim {
            a: [b.max_x, b.min_y],
            b: [b.max_x, b.max_y],
            offset: 19.,
            vertical: true,
            prefix: String::new(),
            notation: Default::default(),
        },
    ];
    let ds = if c.dims.is_empty() {
        &auto[..]
    } else {
        &c.dims[..]
    };
    let mut checks = vec![];
    if c.internal_gear.is_some() {
        checks.push(
            "B0003 §4.2.1 軸方向から見た円の図示だけを追加。歯形・要目表・ケースは未検証".into(),
        )
    }
    for d in ds {
        for [x, y] in [d.a, d.b] {
            if x < b.min_x - 0.01 || x > b.max_x + 0.01 || y < b.min_y - 0.01 || y > b.max_y + 0.01
            {
                return Err("dimension outside front projection".into());
            }
            if !f.edges.iter().any(|e| {
                [e.start, e.end]
                    .iter()
                    .any(|p| p.distance(&pt(x, y)) < 0.02)
            }) {
                checks.push(format!("投影頂点との対応を確認 ({x}, {y})"))
            }
        }
        dimensions.push(dim(&mut s, d, o, k, c)?)
    }
    for q in &circ {
        let dia = q["diameter_mm"].as_f64().unwrap();
        let diff = (dia - depth).abs();
        if diff > 0.0001 && diff < 0.05 {
            checks.push(format!(
                "右側の投影幅 {depth:.5} mm と復元径 {dia:.5} mm に差があります"
            ))
        }
    }
    let facts = json!({"gear":c.internal_gear,"front_mm":[w,h],"right_mm":[depth,rb.height()],"front_center":[fc.x,fc.y],"right_center":[rc.x,rc.y],"before_dimensions":counts,"circles":circ,"checks":checks,"triangles":m.indices.len()/3,"right_hidden":c.hidden_right});
    Ok(Page {
        sheet: s,
        scale: k,
        dimensions,
        facts,
    })
}
