//! Dimension semantics shared by projected meshes and independently scaled details.
use super::*;
use std::f64::consts::FRAC_PI_2;
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notation {
    pub fit: Option<String>,
    pub thread_pitch: Option<f64>,
    pub pm: Option<f64>,
    pub limits: Option<[f64; 2]>, // lower, upper, signed offsets
    pub reference: bool,
    pub shift: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaperDim {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub at: f64,
    pub scale: f64,
    #[serde(default)]
    pub vertical: bool,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub notation: Notation,
}
#[cfg(test)]
fn fit_range(n: f64, fit: &str) -> Res<[f64; 2]> {
    standard::Standard::default().fit(n, fit)
}
pub fn number(x: f64, n: usize) -> String {
    let mut s = format!("{x:.n$}");
    if n > 0 {
        s = s.trim_end_matches('0').trim_end_matches('.').into()
    }
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}
fn signed(x: f64) -> String {
    let sign = if x > 0. {
        "+"
    } else if x < 0. {
        "−"
    } else {
        ""
    };
    format!("{sign}{}", number(x.abs(), 5))
}
impl PaperDim {
    pub fn place(&self, s: &mut DrawingSheet, c: &Settings) -> Res<Placed> {
        let t = &self.notation;
        let flip = |[x, y]: [f64; 2]| if self.vertical { [y, x] } else { [x, y] };
        let pt = |x, y| {
            let [a, b] = flip([x, y]);
            P::new(a, b)
        };
        let (mut a, mut b) = (flip(self.a), flip(self.b));
        if b[0] < a[0] {
            std::mem::swap(&mut a, &mut b)
        }
        let span = b[0] - a[0];
        let y = self.at;
        let mid = (a[0] + b[0]) / 2.;
        let n = ((span / self.scale) * 1e10).round() / 1e10;
        if !(0.0001..=100.).contains(&self.scale)
            || span < 0.001
            || n < 0.00001
            || ((a[1] - y) * (b[1] - y) < 0.)
            || (a[1] - y).abs().min((b[1] - y).abs()) < 2.
        {
            return Err("invalid dimension scale, span or extension".into());
        }
        if [
            t.reference,
            t.fit.is_some(),
            t.pm.is_some(),
            t.limits.is_some(),
        ]
        .iter()
        .filter(|&&v| v)
        .count()
            > 1
        {
            return Err("conflicting dimension tolerances/reference".into());
        }
        let val = number(n, c.precision);
        if val == "0"
            || ((t.pm.is_some() || t.limits.is_some() || t.fit.is_some())
                && (val.parse::<f64>()? - n).abs() > 1e-7)
        {
            return Err("insufficient precision for nominal size".into());
        }
        for v in t.limits.iter().flatten().chain(t.pm.iter()) {
            if (v * 1e5 - (v * 1e5).round()).abs() > 1e-8 || v.abs() > 10000. {
                return Err("tolerance precision exceeds five decimals".into());
            }
        }
        if self.prefix == "M" && t.thread_pitch.is_none() {
            return Err("specify metric thread pitch".into());
        }
        let mut prefix = self.prefix.clone();
        let mut suffix = String::new();
        let mut offsets = None;
        if let Some(pitch) = t.thread_pitch {
            if prefix != "M"
                || !c.standard.thread_pitch_mm.contains(&[n, pitch])
                || t.fit.is_some()
                || t.pm.is_some()
                || t.limits.is_some()
                || t.reference
            {
                return Err("unsupported metric internal thread specification".into());
            }
            suffix = format!("×{}-{}", number(pitch, 3), c.standard.thread_class);
        }
        if t.reference {
            prefix.insert(0, '(');
            suffix.push(')')
        }
        if let Some(fit) = &t.fit {
            offsets = Some(c.standard.fit(n, fit)?);
            suffix = format!(" {fit}")
        }
        if let Some(d) = t.pm {
            if d < 0.00001 {
                return Err("invalid symmetric tolerance".into());
            }
            offsets = Some([-d, d]);
            suffix = format!(" ±{}", number(d, 5))
        }
        if let Some([lo, hi]) = t.limits {
            if lo >= hi || signed(lo) == signed(hi) {
                return Err("invalid limit deviations".into());
            }
            offsets = t.limits
        }
        if let Some([lo, _]) = offsets {
            if n + lo <= 0. {
                return Err("non-positive lower limit".into());
            }
        }
        let label = format!("{prefix}{val}{suffix}");
        let arrow = c.arrow;
        let ext = t.shift.abs() > span / 2.;
        let outside = span < arrow * 2. + 1. || ext;
        let gap = if outside { arrow + 1. } else { 0. };
        let mut line = |start, end| {
            s.lines.push(SheetLine {
                start,
                end,
                class: L::Dimension,
            })
        };
        for [x, v] in [a, b] {
            let dir = (y - v).signum();
            line(pt(x, v + dir), pt(x, y + 1.5 * dir))
        }
        let over = if ext {
            c.text
                * (label.chars().count() as f64 * 0.34 + if t.limits.is_some() { 1.8 } else { 0. })
                + 1.
        } else {
            0.
        };
        let x = mid + t.shift;
        line(
            pt((a[0] - gap).min(x - over), y),
            pt((b[0] + gap).max(x + over), y),
        );
        for (tip, sign) in [(a[0], 1.), (b[0], -1.)] {
            let tail = tip + if outside { -sign } else { sign } * arrow;
            s.polygons.push(SheetPolygon {
                class: L::Dimension,
                points: vec![
                    pt(tip, y),
                    pt(tail, y + arrow * 0.145),
                    pt(tail, y - arrow * 0.145),
                ],
            })
        }
        let h = c.text;
        let dir = if self.vertical { -1. } else { 1. };
        let mut text = |u, v, msg: &str, height| {
            s.texts.push(
                RenderedText::new(pt(u, y + dir * v), msg, height)
                    .with_rotation(if self.vertical { FRAC_PI_2 } else { 0. }),
            )
        };
        if let Some([lo, hi]) = t.limits {
            text(x - h * 1.15, h * 1.15, &label, h);
            text(x + h * 0.95, h * 1.65, &signed(hi), h * 0.71);
            text(x + h * 0.95, h * 0.68, &signed(lo), h * 0.71)
        } else {
            text(x, h * 0.88, &label, h)
        }
        Ok(Placed {
            p1: flip(a),
            p2: flip(b),
            base: flip([mid, y]),
            vertical: self.vertical,
            label,
            extension: Some(
                json!({"scale":self.scale,"nominal":n,"prefix":prefix,"suffix":suffix,"offsets_mm":offsets,"limits_mm":offsets.map(|[a,b]|[((n+a)*1e10).round()/1e10,((n+b)*1e10).round()/1e10]),"notation":t}),
            ),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        assert_eq!(fit_range(6., "H7").unwrap(), [0., 0.012]);
        assert_eq!(fit_range(6.01, "H7").unwrap(), [0., 0.015]);
        assert_eq!(fit_range(15., "h7").unwrap(), [-0.018, 0.]);
        assert_eq!(fit_range(17., "h6").unwrap(), [-0.011, 0.]);
        assert!(fit_range(17., "k6").is_err())
    }
    #[test]
    fn rejects_conflicts() {
        let mut d:PaperDim=serde_json::from_value(json!({"a":[12,23],"b":[42,23],"at":32,"scale":2,"notation":{"reference":true,"pm":0.1}})).unwrap();
        let mut s = DrawingSheet::new(SheetSize::A3);
        assert!(d.place(&mut s, &Settings::default()).is_err());
        d.notation = Notation {
            limits: Some([0.1, 0.]),
            ..Default::default()
        };
        assert!(d.place(&mut s, &Settings::default()).is_err());
        d.notation = Notation {
            fit: Some("h7".into()),
            ..Default::default()
        };
        assert_eq!(
            d.place(&mut s, &Settings::default()).unwrap().label,
            "15 h7"
        )
    }
}
