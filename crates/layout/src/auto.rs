//! Deterministic drafting from geometric evidence. A missing label is reported, never silently forced.
use super::*;
use engineering::{number, Notation, PaperDim};
use recognize::{Analysis, Cylinder};
use serde::Serialize;
use std::collections::BTreeSet;
use vcad_kernel_tessellate::TriangleMesh;
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.004
}
#[derive(Clone, Copy)]
struct Box2(f64, f64, f64, f64);
impl Box2 {
    fn intersects(self, b: Self) -> bool {
        self.0 < b.2 && self.2 > b.0 && self.1 < b.3 && self.3 > b.1
    }
    fn expand(self, d: f64) -> Self {
        Self(self.0 - d, self.1 - d, self.2 + d, self.3 + d)
    }
    fn between(a: P, b: P) -> Self {
        Self(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }
    fn label(t: &RenderedText) -> Self {
        let len = t
            .text
            .chars()
            .map(|c| if c.is_ascii() { 0.62 } else { 1. })
            .sum::<f64>()
            * t.height;
        let (w, h) = if t.rotation.abs() > 1. {
            (t.height, len)
        } else {
            (len, t.height)
        };
        Self(
            t.position.x - w / 2.,
            t.position.y - h / 2.,
            t.position.x + w / 2.,
            t.position.y + h / 2.,
        )
    }
    fn fits(self) -> bool {
        self.0 > 12. && self.1 > 50. && self.2 < 408. && self.3 < 285.
    }
}
#[derive(Clone, Copy)]
enum Side {
    Above,
    Below,
    Left,
    Right,
}
struct Request {
    a: [f64; 2],
    b: [f64; 2],
    edge: f64,
    side: Side,
    prefix: String,
    description: String,
}
struct Planner<'a> {
    rules: &'a Settings,
    scale: f64,
    locked: Vec<Box2>,
    text: Vec<Box2>,
    lines: Vec<Box2>,
    dims: Vec<PaperDim>,
    warnings: Vec<String>,
}
impl Planner<'_> {
    fn add(&mut self, q: Request) {
        let vert = matches!(q.side, Side::Right | Side::Left);
        let dir = if matches!(q.side, Side::Left | Side::Below) {
            -1.
        } else {
            1.
        };
        let style = &self.rules.standard.layout;
        let axis = usize::from(vert);
        let span = (q.b[axis] - q.a[axis]).abs();
        let n = number(span / self.scale, self.rules.precision);
        let length = (q.prefix.chars().count() + n.chars().count()) as f64 * self.rules.text * 0.67;
        let mut trial = DrawingSheet::new(SheetSize::A3);
        for lane in 0..20 {
            let at = q.edge + dir * (style.first_mm + lane as f64 * style.pitch_mm);
            let outside = span / 2. + length / 2. + self.rules.arrow + 2.;
            for shift in [0., -outside, outside] {
                if shift == 0. && span < length + 1.5 {
                    continue;
                }
                let d = PaperDim {
                    a: q.a,
                    b: q.b,
                    at,
                    vertical: vert,
                    scale: self.scale,
                    prefix: q.prefix.clone(),
                    notation: Notation {
                        shift,
                        ..Default::default()
                    },
                };
                trial.lines.clear();
                trial.texts.clear();
                trial.polygons.clear();
                if d.place(&mut trial, self.rules).is_err() {
                    continue;
                }
                let label = Box2::label(&trial.texts[0]).expand(style.gap_mm * 0.5);
                let seg: Vec<_> = trial
                    .lines
                    .iter()
                    .map(|l| Box2::between(l.start, l.end).expand(0.35))
                    .collect();
                let bar = *seg.last().unwrap();
                if !label.fits()
                    || !bar.fits()
                    || self
                        .locked
                        .iter()
                        .any(|b| b.intersects(label) || b.intersects(bar))
                    || self
                        .text
                        .iter()
                        .any(|b| b.intersects(label) || seg.iter().any(|l| b.intersects(*l)))
                    || self.lines.iter().any(|l| {
                        l.intersects(label)
                            || (l.intersects(bar) && ((l.2 - l.0 > 1.) == (bar.2 - bar.0 > 1.)))
                    })
                {
                    continue;
                }
                self.text.push(label);
                self.lines.extend(seg);
                self.dims.push(d);
                return;
            }
        }
        self.warnings
            .push(format!("配置候補不足。手動で追記 {} {}", q.description, n));
    }
}
fn label(s: &mut DrawingSheet, x: f64, y: f64, t: &str, h: f64) {
    s.texts.push(RenderedText::new(P::new(x, y), t, h))
}
fn line(s: &mut DrawingSheet, a: [f64; 2], b: [f64; 2], class: L) {
    s.lines.push(SheetLine {
        start: P::new(a[0], a[1]),
        end: P::new(b[0], b[1]),
        class,
    })
}
fn at(p: &Page, key: &str) -> [f64; 2] {
    [
        p.facts[key][0].as_f64().unwrap(),
        p.facts[key][1].as_f64().unwrap(),
    ]
}
fn centers(a: &Cylinder, b: &Cylinder) -> bool {
    near(a.y, b.y) && near(a.z, b.z)
}
fn on_axis(r: &Cylinder, y: f64, z: f64) -> bool {
    near(r.y, y) && near(r.z, z)
}
#[derive(Serialize)]
struct Hole {
    id: String,
    from: String,
    u: f64,
    v: f64,
    diameter: f64,
    depth: Option<f64>,
    counterbore: Option<[f64; 2]>,
}
fn holes(a: &Analysis, rings: &[&Cylinder], warnings: &mut Vec<String>) -> Vec<Hole> {
    let mut result = vec![];
    let mut used = BTreeSet::new();
    let start = a.origin[0];
    let last = start + a.size[0];
    for r in rings
        .iter()
        .copied()
        .filter(|r| r.bore && r.coverage >= 0.995)
    {
        if used.contains(&r.id) {
            continue;
        }
        let radius = |s: &Cylinder| (r.y - s.y).hypot(r.z - s.z) + r.dia / 2.;
        let mut x = last;
        let mut end = start;
        for s in rings.iter().filter(|s| !s.bore && radius(s) < s.dia / 2.) {
            x = x.min(s.x);
            end = end.max(s.end)
        }
        if x >= end {
            x = start;
            end = last
        }
        if near(r.x, start) {
            x = start
        }
        if near(r.end, last) {
            end = last
        }
        let mut chain: Vec<_> = rings
            .iter()
            .copied()
            .filter(|b| b.bore && b.coverage >= 0.995 && centers(b, r))
            .collect();
        chain.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut low = chain[0];
        let high = chain[chain.len() - 1];
        let mut counter = None;
        let mut right = near(high.end, end);
        if chain.len() > 2
            || chain.len() == 2 && !(near(low.end, high.x) && near(low.x, x) && near(high.end, end))
        {
            warnings.push(format!("{} 多段または両側の穴。断面と深さを確認", r.id));
            used.extend(chain.iter().map(|v| &v.id));
            continue;
        }
        if chain.len() == 2 {
            right = high.dia > low.dia;
            let large = if right { high } else { low };
            if !right {
                low = high
            }
            counter = Some([large.dia, recognize::round(large.end - large.x)])
        }
        let through = near(chain[0].x, x) && near(high.end, end);
        if !through && !right && !near(low.x, x) {
            warnings.push(format!("{} 内部円筒の開口面を確認", r.id));
            continue;
        }
        used.extend(chain.iter().map(|v| &v.id));
        result.push(Hole {
            id: format!("H{}", result.len() + 1),
            from: if through && counter.is_none() {
                "通し"
            } else if right {
                "右"
            } else {
                "左"
            }
            .into(),
            u: recognize::round(low.y - a.origin[1]),
            v: recognize::round(low.z - a.origin[2]),
            diameter: low.dia,
            depth: (!through).then_some(recognize::round(high.end - chain[0].x)),
            counterbore: counter,
        });
    }
    result
}
pub fn draw(m: &TriangleMesh, a: &Analysis, c: &Settings) -> Res<Page> {
    use Side::*;
    let [ox, oy, oz] = a.origin;
    let [w, d, h] = a.size;
    let cy = oy + d / 2.;
    let cz = oz + h / 2.;
    let rings: Vec<_> = a
        .cylinders
        .iter()
        .filter(|x| !c.exclude.contains(&x.id))
        .collect();
    let shaft: Vec<_> = rings
        .iter()
        .copied()
        .filter(|r| !r.bore && on_axis(r, cy, cz))
        .collect();
    let round = shaft
        .iter()
        .any(|r| (r.dia - h).abs() < 0.03 && (h - d).abs() < 0.03 && r.coverage >= 0.995);
    let mut warnings = a.warnings.clone();
    if !round && rings.iter().any(|c| !c.bore) {
        warnings.push("軸心や輪郭に合わない外周候補があります。外形はメッシュの投影寸法です。直径・段差と面取りを確認".into());
    }
    let hs = holes(a, &rings, &mut warnings);
    let axial = round
        && hs.len() == 1
        && hs[0].counterbore.is_none()
        && near(hs[0].u, d / 2.)
        && near(hs[0].v, h / 2.)
        && a.keyways.is_empty()
        && rings
            .iter()
            .all(|r| on_axis(r, cy, cz) && r.coverage >= 0.995)
        && c.exclude.is_empty();
    let mut cfg = c.clone();
    cfg.center_axes = round || c.center_axes;
    cfg.recover_circles = c.recover_circles || !rings.is_empty();

    if cfg.scale == 0. {
        cfg.scale = cfg
            .standard
            .layout
            .scales
            .iter()
            .copied()
            .find(|k| {
                (w + d) * k <= 275.
                    && h * k
                        <= if shaft.len() > 5 {
                            75.
                        } else if hs.is_empty() || axial {
                            141.
                        } else {
                            112.
                        }
            })
            .ok_or("no fitting scale")?
    }
    let mut p = projection::draw(m, &cfg, &rings)?;
    let [x, y] = at(&p, "front_center");
    let [u, v] = at(&p, "right_center");
    let k = p.scale;
    let (left, right, top, bot) = (
        x - w * k / 2.,
        x + w * k / 2.,
        y + h * k / 2.,
        y - h * k / 2.,
    );
    let (l, r, t, b) = (
        u - d * k / 2.,
        u + d * k / 2.,
        v + h * k / 2.,
        v - h * k / 2.,
    );
    let s = &mut p.sheet;
    let count: Vec<usize> = serde_json::from_value(p.facts["before_dimensions"].clone())?;
    s.lines.truncate(count[0]);
    s.texts.truncate(count[1]);
    s.polygons.truncate(count[2]);
    p.dimensions.clear();
    let mut plan = Planner {
        rules: c,
        scale: k,
        locked: vec![
            Box2(left, bot, right, top).expand(3.),
            Box2(l, b, r, t).expand(3.),
        ],
        text: vec![],
        lines: vec![],
        dims: vec![],
        warnings,
    };
    let fmt = |val: f64| number(val, c.precision);
    if axial {
        let section = section::slice(
            m,
            cy,
            [left - k * ox, y - k * cz],
            k,
            c.standard.layout.hatch_pitch_mm,
        )?;
        s.lines.retain(|e| {
            !(matches!(e.class, L::Visible | L::Hidden)
                && e.start.x < right + 0.01
                && e.end.x < right + 0.01)
        });
        s.lines.extend(section);
        p.facts["section"] = json!("axial");
    }
    // Uniform coplanar holes use a single leader and baseline dimensions.
    let uniform = !round
        && !hs.is_empty()
        && hs.len() <= 6
        && hs.iter().all(|a| {
            a.depth.is_none()
                && a.from == hs[0].from
                && a.diameter == hs[0].diameter
                && a.counterbore == hs[0].counterbore
        });
    let mut ordinate = false;
    if uniform {
        let h = hs
            .iter()
            .max_by(|a, b| (a.u - a.v).total_cmp(&(b.u - b.v)))
            .unwrap();
        let rad = h.counterbore.map_or(h.diameter, |cb| cb[0]) * k / 2.;
        let cx = l + k * h.u;
        let cy = b + k * h.v;
        let x = cx + rad / 2f64.sqrt();
        let y = cy - rad / 2f64.sqrt();
        let ex = cx + cy - b + 18.;
        let ey = b - 18.;
        if ex + 42. < 406. && ey > 63. && rad > 1. {
            let tx = ex + 18.;
            let msg = format!(
                "{}⌀{} 通し",
                if hs.len() > 1 {
                    format!("{}×", hs.len())
                } else {
                    String::new()
                },
                fmt(h.diameter)
            );
            line(s, [x, y], [ex, ey], L::Dimension);
            line(s, [ex, ey], [ex + 36., ey], L::Dimension);
            s.polygons.push(SheetPolygon {
                class: L::Dimension,
                points: vec![
                    P::new(x, y),
                    P::new(x + 1.8, y - 2.5),
                    P::new(x + 2.5, y - 1.8),
                ],
            });
            label(s, tx, ey + 3.5, &msg, c.text);
            if let Some([dia, dep]) = h.counterbore {
                label(
                    s,
                    tx,
                    ey - 4.,
                    &format!("{} ⌴⌀{} ↧{}", h.from, fmt(dia), fmt(dep)),
                    c.text,
                )
            }
            plan.locked.push(Box2(ex - 2., ey - 7., ex + 39., ey + 7.));
            ordinate = true;
        }
    }

    let mut records = vec![];
    for hole in &hs {
        let cx = l + k * hole.u;
        let cy = b + k * hole.v;
        let rad = hole.counterbore.map_or(hole.diameter, |cb| cb[0]) * k / 2.;
        if (!round || !near(cx, u) || !near(cy, v))
            && (!cfg.recover_circles
                || !s.lines.iter().any(|e| {
                    e.class == L::Center
                        && (e.start.y - cy).abs() < 0.05
                        && (e.start.x - cx).abs() < rad + 5.
                }))
        {
            line(s, [cx - rad - 2., cy], [cx + rad + 2., cy], L::Center);
            line(s, [cx, cy - rad - 2.], [cx, cy + rad + 2.], L::Center)
        }
        let suffix = if let Some(dep) = hole.depth {
            format!("{} ↧{}（円筒部）", hole.from, fmt(dep))
        } else {
            "通し".to_owned()
        };
        let cb = hole
            .counterbore
            .map(|[di, de]| format!("  {} ⌴⌀{} ↧{}", hole.from, fmt(di), fmt(de)))
            .unwrap_or_default();
        records.push(format!(
            "{}    Y {}   Z {}    ⌀{} {}{}",
            hole.id,
            fmt(hole.u),
            fmt(hole.v),
            fmt(hole.diameter),
            suffix,
            cb
        ));
    }
    for slot in &a.keyways {
        records.push(format!(
            "溝候補  幅 {}   深さ {}   長さ {}   左端から {}",
            fmt(slot.width),
            fmt(slot.depth),
            fmt(slot.end - slot.start),
            fmt(slot.start - ox)
        ))
    }
    if !records.is_empty() && !axial && !ordinate {
        let rows = records.len().min(8).div_ceil(2);
        let y = 55. + 7. * rows as f64;
        if y + 4. < bot.min(b) {
            line(s, [40., y + 4.], [380., y + 4.], L::Dimension);
            label(
                s,
                210.,
                y,
                "穴位置は右側面図の外形左端から Y、下端から Z（mm）。左・右は正面図での加工側。",
                3.,
            );
            for (i, msg) in records.iter().take(8).enumerate() {
                label(
                    s,
                    if i % 2 == 0 { 125. } else { 295. },
                    y - 7. * (i / 2 + 1) as f64,
                    msg,
                    3.25,
                )
            }
            plan.locked.push(Box2(35., 50., 385., y + 5.));
            if records.len() > 8 {
                plan.warnings.push("8件を超える穴・溝を別表で確認".into())
            }
        } else {
            plan.warnings
                .push("穴表の配置領域不足。縮尺を変更してください".into())
        }
    }
    let mut req = |a, b, edge, side, prefix: &str, name: &str| {
        plan.add(Request {
            a,
            b,
            edge,
            side,
            prefix: prefix.into(),
            description: name.into(),
        })
    };
    let px = |x: f64| left + (x - ox) * k;
    if ordinate {
        let mut xs = hs.iter().map(|p| p.u).collect::<Vec<_>>();
        let mut zs = hs.iter().map(|p| p.v).collect::<Vec<_>>();
        for v in [&mut xs, &mut zs] {
            v.sort_by(f64::total_cmp);
            v.dedup_by(|a, b| near(*a, *b))
        }
        for x in xs {
            let z = hs
                .iter()
                .filter(|q| near(q.u, x))
                .map(|q| q.v)
                .fold(0., f64::max);
            req([l, t], [l + x * k, b + z * k], t, Above, "", "穴の横位置");
        }
        for z in zs {
            let x = hs
                .iter()
                .filter(|q| near(q.v, z))
                .map(|q| q.u)
                .fold(0., f64::max);
            req([r, b], [l + x * k, b + z * k], r, Right, "", "穴の縦位置");
        }
    }
    if !round {
        req([l, t], [r, t], t, Above, "", "奥行き")
    }
    if axial {
        let radius = k * hs[0].diameter / 2.;
        let open_left = hs[0].from == "左";
        let opening = if open_left { left } else { right };
        req(
            [opening, y - radius],
            [opening, y + radius],
            opening,
            if open_left { Left } else { Right },
            "⌀",
            "内径",
        );
        if let Some(depth) = hs[0].depth {
            let bottom = opening + if open_left { depth * k } else { -depth * k };
            req(
                [opening, y - radius],
                [bottom, y - radius],
                bot,
                Below,
                "",
                "円筒部深さ",
            );
        }
    }
    let mut positions = vec![];
    if round {
        for seg in &shaft {
            for end in [seg.x, seg.end] {
                if end > ox + 0.005
                    && end < ox + w - 0.005
                    && !positions.iter().any(|(q, _)| near(*q, end))
                {
                    positions.push((end, seg.dia))
                }
            }
        }
        positions.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    }
    let at_left = shaft
        .iter()
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .map_or(h * k / 2., |s| s.dia * k / 2.);
    let at_right = shaft
        .iter()
        .max_by(|a, b| a.end.total_cmp(&b.end))
        .map_or(h * k / 2., |s| s.dia * k / 2.);
    let mut high = top;
    let cut = positions.len().min(6);
    for (end, dia) in positions.iter().take(cut) {
        req(
            [left, y + at_left],
            [px(*end), y + k * dia / 2.],
            top,
            Above,
            "",
            "段位置",
        );
        high += c.standard.layout.pitch_mm
    }
    if high + c.standard.layout.first_mm + 6. < 284. {
        req(
            [left, y + at_left],
            [right, y + at_right],
            high,
            Above,
            "",
            "全長",
        )
    } else {
        req(
            [left, y - at_left],
            [right, y - at_right],
            bot,
            Below,
            "",
            "全長",
        )
    };
    for (end, dia) in positions.iter().skip(cut).take(4) {
        req(
            [left, y - at_left],
            [px(*end), y - k * dia / 2.],
            bot,
            Below,
            "",
            "段位置",
        )
    }
    if round {
        let mut diameters = vec![];
        let mut sorted = shaft.clone();
        sorted.sort_by(|a, b| a.dia.total_cmp(&b.dia));
        for seg in sorted.iter().take(20) {
            if diameters.iter().any(|&di| near(di, seg.dia)) {
                continue;
            }
            let n = shaft.iter().filter(|s| near(s.dia, seg.dia)).count();
            let prefix = if n > 1 {
                format!("{n}×⌀")
            } else {
                "⌀".to_string()
            };
            let use_left = (seg.x + seg.end) * 0.5 <= ox + w * 0.5
                || shaft.len() > 5 && diameters.len() % 2 == 1;
            let z = k * seg.dia / 2.;
            let xx = px(if use_left { seg.x } else { seg.end });
            if (seg.dia - h).abs() < 0.03 {
                req([u, v - z], [u, v + z], r, Right, &prefix, "最大外径");
            } else {
                req(
                    [xx, y - z],
                    [xx, y + z],
                    if use_left { left } else { right },
                    if use_left { Left } else { Right },
                    &prefix,
                    "外径",
                );
            }
            diameters.push(seg.dia);
        }
        if shaft.len() > 20 || positions.len() > 10 {
            plan.warnings.push("段数上限。形状表を確認".into())
        }
    } else {
        req([left, bot], [left, top], left, Left, "", "高さ");
    }
    if !c.exclude.is_empty() {
        plan.warnings
            .push(format!("手動で除外した円筒候補 {:?}", c.exclude))
    }
    if !a.keyways.is_empty() {
        plan.warnings
            .push("溝候補は幅と深さの測定値。端部形状と用途を確認".into())
    }
    if !hs.is_empty() {
        plan.warnings
            .push("穴寸法は円筒面の推定値。ねじ、穴底、ざぐりを確認".into())
    }
    if !round && hs.is_empty() {
        plan.warnings
            .push("外形3寸法のみ。各部形状と加工寸法を確認".into())
    }
    plan.warnings.push(format!(
        "投影軸 {}。公差・材質・ねじは自動決定していません",
        a.axis
    ));
    p.facts["checks"] = json!(plan.warnings);
    p.facts["recognition"] = json!(a);
    p.facts["holes"] = json!(hs);
    p.facts["hole_style"] = json!(if axial {
        "section"
    } else if ordinate {
        "leader"
    } else {
        "table"
    });
    p.facts["layout"] = json!({"auto":true,"accepted":plan.dims.len(),"manual":false});
    cfg.paper_dims = plan.dims;
    dimensions(&mut p, &cfg)?;
    Ok(p)
}
