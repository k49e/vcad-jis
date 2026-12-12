//! Drawing settings, annotation semantics, paper coordinates in mm (+Y up) and checks.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use vcad_jis_standards as standard;
use vcad_kernel_drafting::{LineClass as L, Point2D as P, *};
pub type Res<T> = Result<T, Box<dyn std::error::Error>>;
pub mod engineering;
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub standard: standard::Standard,
    #[serde(rename = "auto")]
    pub automatic: bool,
    pub axis: Option<String>,
    pub exclude: Vec<String>,
    pub annotations: Vec<Value>,
    pub organization: String,
    pub date: String,
    pub author: String,
    pub title: String,
    pub number: String,
    pub scale: f64,
    pub thick: f64,
    pub thin: f64,
    pub text: f64,
    pub arrow: f64,
    pub center_axes: bool,
    pub hidden_right: bool,
    pub precision: usize,
    pub notes: Vec<String>,
    pub dims: Vec<Dim>,
    pub paper_dims: Vec<engineering::PaperDim>,
    pub leaders: Vec<Leader>,
    pub recover_circles: bool,
    pub internal_gear: Option<InternalGear>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            standard: Default::default(),
            automatic: true,
            axis: None,
            exclude: vec![],
            annotations: vec![],
            organization: String::new(),
            date: String::new(),
            author: String::new(),
            title: "部品図".into(),
            number: "DRAFT".into(),
            scale: 0.,
            thick: 0.5,
            thin: 0.25,
            text: 3.5,
            arrow: 3.,
            center_axes: false,
            hidden_right: true,
            precision: 2,
            notes: vec![],
            dims: vec![],
            paper_dims: vec![],
            leaders: vec![],
            recover_circles: false,
            internal_gear: None,
        }
    }
}
impl Settings {
    pub fn check(&self) -> Res<()> {
        self.standard.validate()?;
        if !(0.1..=0.7).contains(&self.thin)
            || !(0.2..=1.4).contains(&self.thick)
            || self.thin >= self.thick
            || !(2.0..=6.).contains(&self.text)
            || !(1.0..=5.).contains(&self.arrow)
            || self.precision > 5
            || !(0.0..=100.).contains(&self.scale)
            || self.notes.len() > 3
        {
            return Err("invalid pen widths, text, arrow, scale, precision or note count".into());
        }
        Ok(())
    }
    pub fn weight(&self, l: L) -> f64 {
        match l {
            L::Visible | L::Section | L::CuttingPlane | L::Border => self.thick,
            _ => self.thin,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct InternalGear {
    pub tip: f64,
    pub pitch: f64,
    pub root: f64,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Leader {
    pub center: [f64; 2],
    #[serde(default)]
    pub count: Option<usize>,
    #[serde(default)]
    pub bore: Option<f64>,
    pub diameter: f64,
    pub elbow: [f64; 2],
    pub length: f64,
    pub text: String,
    #[serde(default)]
    pub note: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Dim {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub offset: f64,
    #[serde(default)]
    pub vertical: bool,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub notation: engineering::Notation,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Placed {
    pub p1: [f64; 2],
    pub p2: [f64; 2],
    pub base: [f64; 2],
    pub vertical: bool,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Page {
    pub sheet: DrawingSheet,
    #[serde(default = "unit")]
    pub scale: f64,
    #[serde(default)]
    pub dimensions: Vec<Placed>,
    #[serde(default)]
    pub facts: Value,
}
fn unit() -> f64 {
    1.
}
pub fn validate(page: &Page, style: &Settings) -> Res<Vec<String>> {
    let mut issues: Vec<String> = page.facts["checks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    if let (Some(f), Some(r)) = (
        page.facts["front_center"].as_array(),
        page.facts["right_center"].as_array(),
    ) {
        let xy = |v: &Vec<Value>, i: usize| {
            v.get(i)
                .and_then(Value::as_f64)
                .ok_or("invalid view placement")
        };
        if xy(r, 0)? <= xy(f, 0)? || (xy(f, 1)? - xy(r, 1)?).abs() > 0.1 {
            issues.push("第三角法の左右と高さの整列を確認".into())
        }
    }
    if let Some(views) = page.facts["views"].as_array() {
        let find = |name: &str| {
            views
                .iter()
                .find(|v| v["name"] == name)
                .map(|v| &v["sheet_center"])
        };
        if let Some(f) = find("front") {
            for (name, axis) in [("right", 0), ("top", 1)] {
                if let Some(t) = find(name) {
                    if t[axis].as_f64() <= f[axis].as_f64() {
                        issues.push(format!("第三角法の配置を確認 {name}"))
                    }
                }
            }
        }
    }
    let s = &page.sheet;
    let (w, h) = s.size.dimensions_mm();
    if !(1.0..=3000.).contains(&w)
        || !(1.0..=3000.).contains(&h)
        || !(0.0001..=100.).contains(&page.scale)
    {
        return Err("invalid sheet size or scale".into());
    }
    // Scope: unbound A3 sheet. No blanket application of this margin to other formats.
    if s.size == SheetSize::A3 {
        let edge = s
            .lines
            .iter()
            .filter(|e| e.class == L::Border)
            .collect::<Vec<_>>();
        if edge.len() < 4
            || edge.iter().flat_map(|e| [e.start, e.end]).any(|p| {
                p.x < (style.standard.a3_margin_mm - 0.001)
                    || p.y < (style.standard.a3_margin_mm - 0.001)
                    || p.x > w - (style.standard.a3_margin_mm - 0.001)
                    || p.y > h - (style.standard.a3_margin_mm - 0.001)
            })
        {
            issues.push("B0001 §5.2 表4 とじないA3の輪郭位置を確認".into());
        }
    }
    if style.thick < style.standard.min_border_mm {
        issues.push("B0001 §5.2 輪郭線が規格設定の下限未満".into())
    }
    for width in [style.thin, style.thick] {
        if !style.standard.widths_mm.contains(&width) {
            issues.push(format!("B0001 §6.1 線幅系列を確認 {width} mm"))
        }
    }
    if page.facts["before_dimensions"].is_array() {
        for (key, v) in [
            ("団体", &style.organization),
            ("作成日", &style.date),
            ("署名", &style.author),
        ] {
            if v.trim().is_empty() {
                issues.push(format!("B0001 §5.2 表題欄の{key}が未記入"))
            }
        }
    }
    for t in &s.texts {
        if let Some((n, r)) = t.text.split_once('-') {
            if n.parse::<usize>().is_ok() && r.starts_with(['φ', '⌀']) {
                issues.push(format!("B0001 §11.7 同一穴群の個数記号を確認 {}", t.text))
            }
        }
    }
    if (style.thick - style.standard.pen_ratio * style.thin).abs() > 0.025 {
        issues.push("B0001 §6.2 太線と細線の設定比 を確認".into())
    }
    let inside = |p: P| (-0.001..=w + 0.001).contains(&p.x) && (-0.001..=h + 0.001).contains(&p.y);
    if s.lines.iter().any(|l| !inside(l.start) || !inside(l.end))
        || s.polygons
            .iter()
            .any(|p| p.points.iter().any(|u| !inside(*u)))
    {
        return Err("line or arrow outside sheet".into());
    }
    for a in &s.arcs {
        if a.arc.radius <= 0.
            || a.arc.radius > 5000.
            || !a.arc.start_angle.is_finite()
            || !a.arc.end_angle.is_finite()
            || !inside(a.arc.center)
            || (a.arc.end_angle - a.arc.start_angle).abs() > 6.284
        {
            return Err("invalid arc".into());
        }
    }
    for (i, t) in s.texts.iter().enumerate() {
        if !inside(t.position)
            || !(0.1..=100.).contains(&t.height)
            || t.text.chars().any(char::is_control)
        {
            return Err(format!("invalid label {}", t.text).into());
        }
        if s.texts[..i]
            .iter()
            .any(|u| u.position.distance(&t.position) < t.height.min(u.height) * 0.6)
        {
            issues.push(format!("文字の近接を確認 {}", t.text))
        }
    }
    for (i, d) in page.dimensions.iter().enumerate() {
        if !inside(P::new(d.base[0], d.base[1])) {
            return Err("dimension outside sheet".into());
        }
        if page.dimensions[..i].iter().any(|q| {
            d.vertical == q.vertical
                && ((d.p1 == q.p1 && d.p2 == q.p2) || (d.p1 == q.p2 && d.p2 == q.p1))
        }) {
            issues.push(format!("重複寸法 {}", d.label))
        }
    }
    Ok(issues)
}
pub fn dimensions(p: &mut Page, c: &Settings) -> Res<()> {
    if !p.dimensions.is_empty() {
        return Err("dimensions already present".into());
    }
    let s = &mut p.sheet;
    if !p.facts.is_object() {
        return Err("sheet facts must be an object".into());
    }
    p.facts["before_dimensions"] = json!([s.lines.len(), s.texts.len(), s.polygons.len()]);
    for d in &c.paper_dims {
        p.dimensions.push(d.place(s, c)?)
    }
    Ok(())
}

pub fn recover(p: &Page) -> Res<Vec<engineering::PaperDim>> {
    p.dimensions
        .iter()
        .map(|z| {
            let e = z.extension.as_ref().ok_or("missing dimension extension")?;
            let mut prefix = e["prefix"].as_str().unwrap_or("").to_string();
            let notation: engineering::Notation = serde_json::from_value(e["notation"].clone())?;
            if notation.reference && prefix.starts_with('(') {
                prefix.remove(0);
            }
            Ok(engineering::PaperDim {
                a: z.p1,
                b: z.p2,
                at: z.base[usize::from(!z.vertical)],
                scale: e["scale"].as_f64().ok_or("missing scale")?,
                vertical: z.vertical,
                prefix,
                notation,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page() -> Page {
        Page {
            sheet: DrawingSheet::new(SheetSize::A3),
            scale: 1.,
            dimensions: vec![],
            facts: json!({}),
        }
    }
    #[test]
    fn third_angle_inversion() {
        let mut p = page();
        p.facts = json!({"front_center":[100,100],"right_center":[40,100]});
        assert!(validate(&p, &Settings::default())
            .unwrap()
            .iter()
            .any(|m| m.contains("第三角法")));
        p.facts = json!({"views":[{"name":"front","sheet_center":[10,50]},{"name":"top","sheet_center":[10,20]}]});
        assert_eq!(validate(&p, &Settings::default()).unwrap().len(), 1);
    }
    #[test]
    fn unbound_a3() {
        let mut p = page();
        let c = Settings::default();
        assert!(validate(&p, &c).unwrap().is_empty());
        p.sheet.lines[0].start.x = 9.;
        assert!(validate(&p, &c).unwrap().iter().any(|m| m.contains("表4")));
        p.sheet.lines[0].start.x = -1.;
        assert!(validate(&p, &c).is_err());
    }
    #[test]
    fn pen_series_and_ratio() {
        let c = Settings {
            thin: 0.20,
            thick: 0.35,
            ..Default::default()
        };
        let w = validate(&page(), &c).unwrap();
        for id in ["5.2", "6.1", "6.2"] {
            assert!(w.iter().any(|m| m.contains(id)))
        }
    }
    #[test]
    fn reversed_dimension_duplicate() {
        let mut p = page();
        let a = [20., 20.];
        let b = [40., 20.];
        for (p1, p2) in [(a, b), (b, a)] {
            p.dimensions.push(Placed {
                p1,
                p2,
                base: [30., 30.],
                vertical: false,
                label: "20".into(),
                extension: None,
            })
        }
        assert!(validate(&p, &Settings::default())
            .unwrap()
            .iter()
            .any(|s| s.contains("重複")));
    }
    #[test]
    fn finite_coordinates() {
        let mut p = page();
        p.sheet
            .texts
            .push(RenderedText::new(P::new(f64::NAN, 2.), "A", 3.5));
        assert!(validate(&p, &Settings::default()).is_err());
    }
    #[test]
    fn style_typos_are_errors() {
        assert!(serde_json::from_str::<Settings>(r#"{"thik":0.3}"#).is_err());
    }
    #[test]
    fn group_mark() {
        let mut p = page();
        p.sheet
            .texts
            .push(RenderedText::new(P::new(50., 50.), "3-φ5", 3.5));
        assert!(validate(&p, &Settings::default()).unwrap()[0].contains("11.7"));
        p.sheet.texts[0].text = "3×⌀5".into();
        assert!(validate(&p, &Settings::default()).unwrap().is_empty())
    }
}
