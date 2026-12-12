//! Paper-space primitives, in mm measured from the upper left of a local frame.
use super::*;
use engineering::{Notation, PaperDim};
pub type Pt = (f64, f64);
pub struct Pen {
    pub sheet: DrawingSheet,
    pub origin: Pt,
    pub dims: Vec<PaperDim>,
}
impl Pen {
    pub fn xy(&self, (x, y): Pt) -> [f64; 2] {
        [self.origin.0 + x, self.origin.1 - y]
    }
    fn p(&self, a: Pt) -> P {
        let [x, y] = self.xy(a);
        P::new(x, y)
    }
    pub fn line(&mut self, a: Pt, b: Pt, l: L) {
        if (a.0 - b.0).hypot(a.1 - b.1) > 1e-7 {
            self.sheet.lines.push(SheetLine {
                class: l,
                start: self.p(a),
                end: self.p(b),
            })
        }
    }
    pub fn path(&mut self, v: &[Pt], l: L) {
        for p in v.windows(2) {
            self.line(p[0], p[1], l)
        }
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.path(
            &[(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
            L::Dimension,
        )
    }
    pub fn arc(&mut self, o: Pt, r: f64, a: f64, b: f64, l: L) {
        self.sheet.arcs.push(SheetArc {
            class: l,
            arc: RenderedArc::new(self.p(o), r, (-b).to_radians(), (-a).to_radians()),
        })
    }
    pub fn text(&mut self, o: Pt, msg: impl AsRef<str>, size: f64) {
        self.sheet
            .texts
            .push(RenderedText::new(self.p(o), msg.as_ref(), size))
    }
    pub fn left(&mut self, o: Pt, msg: impl AsRef<str>, size: f64) {
        self.text(o, msg, size);
        self.sheet.texts.last_mut().unwrap().alignment = TextAlignment::MiddleLeft
    }
    fn triangle(&mut self, p: [Pt; 3]) {
        self.sheet.polygons.push(SheetPolygon {
            class: L::Dimension,
            points: p.map(|v| self.p(v)).to_vec(),
        })
    }
    pub fn arrow(&mut self, (x, y): Pt, (dx, dy): Pt, len: f64) {
        let n = dx.hypot(dy);
        let (u, v) = (dx * len / n, dy * len / n);
        self.triangle([
            (x, y),
            (x + u + 0.15 * v, y + v - 0.15 * u),
            (x + u - 0.15 * v, y + v + 0.15 * u),
        ])
    }
    pub fn call(&mut self, a: Pt, b: Pt, x: f64, msg: impl AsRef<str>, h: f64) {
        self.path(&[a, b, (x, b.1)], L::Dimension);
        self.arrow(a, (b.0 - a.0, b.1 - a.1), 3.);
        if !msg.as_ref().is_empty() {
            self.text(((x + b.0) / 2., b.1 - 3.2), msg, h)
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn dim(
        &mut self,
        a: Pt,
        b: Pt,
        at: f64,
        k: f64,
        vert: bool,
        prefix: &str,
        notation: Notation,
    ) {
        self.dims.push(PaperDim {
            a: self.xy(a),
            b: self.xy(b),
            at: if vert {
                self.origin.0 + at
            } else {
                self.origin.1 - at
            },
            scale: k,
            vertical: vert,
            prefix: prefix.into(),
            notation,
        })
    }
    pub fn hatch(&mut self, p: &[Pt], step: f64) -> Res<()> {
        let mut k = ((p.iter().map(|&(x, y)| x + y).fold(f64::INFINITY, f64::min) / step).floor()
            + 1.)
            * step;
        let high = p
            .iter()
            .map(|&(x, y)| x + y)
            .fold(f64::NEG_INFINITY, f64::max);
        if !(0.1..=100.).contains(&step) || high - k > 1500. {
            return Err("invalid section".into());
        }
        while k < high {
            let mut xs = vec![];
            for (&(x, y), &(u, v)) in p.iter().zip(p.iter().cycle().skip(1)) {
                let (a, b) = (x + y, u + v);
                if a.min(b) <= k && k < a.max(b) {
                    xs.push(x + (u - x) * (k - a) / (b - a))
                }
            }
            xs.sort_by(f64::total_cmp);
            if xs.len() % 2 != 0 {
                return Err("断面の閉領域を確認".into());
            }
            for pair in xs.chunks_exact(2) {
                self.line((pair[0], k - pair[0]), (pair[1], k - pair[1]), L::Hatch)
            }
            k += step
        }
        Ok(())
    }
    pub fn surface(&mut self, x: f64, y: f64, ra: f64, exception: bool) {
        let d = L::Dimension;
        self.path(
            &[
                (x - 2., y - 3.464),
                (x, y),
                (x + 5.774, y - 10.),
                (x + 24., y - 10.),
            ],
            d,
        );
        self.line((x - 2., y - 3.464), (x + 2., y - 3.464), d);
        self.left((x + 6.8, y - 6.5), format!("Ra {ra}"), 3.);
        if exception {
            self.text((x + 27., y - 4.), "(", 4.);
            self.path(
                &[(x + 29., y - 3.464), (x + 31., y), (x + 35., y - 6.928)],
                d,
            );
            self.text((x + 37., y - 4.), ")", 4.)
        }
    }
    pub fn thread(&mut self, o: Pt, nom: f64, bore: f64, k: f64) -> Res<()> {
        let major = nom * k / 2.;
        let minor = (bore * k / 2.).min(major - 1.05);
        if bore >= nom || minor < 0.5 {
            return Err("めねじ端面の径または尺度を確認".into());
        }
        self.arc(o, minor, 0., 360., L::Visible);
        self.arc(o, major, 0., 270., L::Dimension);
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Symbol {
    Surface {
        x: f64,
        y: f64,
        ra: f64,
        #[serde(default)]
        exceptions: bool,
    },
    ThreadEnd {
        x: f64,
        y: f64,
        nominal: f64,
        bore: f64,
        scale: f64,
    },
    Datum {
        x: f64,
        y: f64,
        letter: String,
        side: Option<String>,
    },
    Control {
        x: f64,
        y: f64,
        kind: String,
        value: f64,
        datums: Vec<String>,
        target: Pt,
        #[serde(default)]
        diameter: bool,
    },
}
pub fn apply(page: &mut Page, items: &[Value]) -> Res<()> {
    let mut q = Pen {
        sheet: DrawingSheet::new(SheetSize::A3),
        origin: (0., 297.),
        dims: vec![],
    };
    q.sheet.lines.clear();
    let mut refs = std::collections::BTreeSet::new();
    let d = L::Dimension;
    for item in items {
        match serde_json::from_value(item.clone())? {
            Symbol::Surface {
                x,
                y,
                ra,
                exceptions,
            } => {
                if ra <= 0. {
                    return Err("invalid Ra".into());
                }
                q.surface(x, y, ra, exceptions)
            }
            Symbol::ThreadEnd {
                x,
                y,
                nominal,
                bore,
                scale,
            } => q.thread((x, y), nominal, bore, scale)?,
            Symbol::Datum { x, y, letter, side } => {
                if letter.len() != 1
                    || !letter.as_bytes()[0].is_ascii_uppercase()
                    || !refs.insert(letter.clone())
                {
                    return Err("invalid or duplicate datum".into());
                }
                let (u, v) = match side.as_deref().unwrap_or("up") {
                    "up" => (0., -1.),
                    "down" => (0., 1.),
                    "left" => (-1., 0.),
                    "right" => (1., 0.),
                    _ => return Err("datum side".into()),
                };
                let p = |h: f64, w: f64| (x + h * u - v * w, y + h * v + u * w);
                q.triangle([p(0., -2.), p(0., 2.), p(3.46, 0.)]);
                q.line(p(3.46, 0.), p(9., 0.), d);
                let (a, b) = p(13., 0.);
                q.rect(a - 4., b - 4., 8., 8.);
                q.text((a, b), letter, 3.5)
            }
            Symbol::Control {
                x,
                y,
                kind,
                value,
                datums,
                target,
                diameter,
            } => {
                if value <= 0.
                    || value >= 100.
                    || datums.len() > 3
                    || datums
                        .iter()
                        .enumerate()
                        .any(|(i, r)| !refs.contains(r) || datums[..i].contains(r))
                    || (kind == "flatness") != datums.is_empty()
                    || diameter && kind != "position"
                {
                    return Err("幾何公差またはデータムを確認".into());
                }
                q.call(target, (x - 6., y), x, "", 3.);
                q.rect(x, y - 4., 26. + 8. * datums.len() as f64, 8.);
                q.line((x + 8., y - 4.), (x + 8., y + 4.), d);
                match kind.as_str() {
                    "position" => {
                        q.arc((x + 4., y), 2., 0., 360., d);
                        q.line((x + 1., y), (x + 7., y), d);
                        q.line((x + 4., y - 3.), (x + 4., y + 3.), d)
                    }
                    "flatness" => q.path(
                        &[
                            (x + 1., y + 1.5),
                            (x + 3., y - 1.5),
                            (x + 7., y - 1.5),
                            (x + 5., y + 1.5),
                            (x + 1., y + 1.5),
                        ],
                        d,
                    ),
                    "parallel" => {
                        for a in [2., 4.] {
                            q.line((x + a, y + 2.), (x + a + 2., y - 2.), d)
                        }
                    }
                    "perpendicular" => {
                        q.line((x + 4., y - 2.), (x + 4., y + 2.), d);
                        q.line((x + 1.5, y + 2.), (x + 6.5, y + 2.), d)
                    }
                    _ => return Err("unsupported control".into()),
                }
                q.text(
                    (x + 17., y),
                    format!("{}{value}", if diameter { "⌀" } else { "" }),
                    3.,
                );
                for (i, r) in datums.iter().enumerate() {
                    let a = x + 26. + 8. * i as f64;
                    q.line((a, y - 4.), (a, y + 4.), d);
                    q.text((a + 4., y), r, 3.25)
                }
            }
        }
    }
    let s = &mut page.sheet;
    if let Some(counts) = page.facts["before_dimensions"].as_array_mut() {
        for (c, n) in counts.iter_mut().zip([
            q.sheet.lines.len(),
            q.sheet.texts.len(),
            q.sheet.polygons.len(),
        ]) {
            *c = json!(c.as_u64().ok_or("bad range")? + n as u64)
        }
    }
    s.lines.splice(..0, q.sheet.lines);
    s.texts.splice(..0, q.sheet.texts);
    s.arcs.splice(..0, q.sheet.arcs);
    s.polygons.splice(..0, q.sheet.polygons);
    Ok(())
}
