//! A validated per-drawing snapshot. No global mutable standard or process defaults.
use serde::{Deserialize, Serialize};
type Res<T> = Result<T, Box<dyn std::error::Error>>;
use std::collections::BTreeMap;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub scales: Vec<f64>,
    pub first_mm: f64,
    pub pitch_mm: f64,
    pub gap_mm: f64,
    pub hatch_pitch_mm: f64,
    pub text_mm: f64,
    pub arrow_mm: f64,
    pub thick_mm: f64,
    pub thin_mm: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Standard {
    pub schema: u32,
    pub id: String,
    pub references: References,
    pub widths_mm: Vec<f64>,
    pub pen_ratio: f64,
    pub min_border_mm: f64,
    pub a3_margin_mm: f64,
    pub layout: Layout,
    pub fit_bands_mm: Vec<f64>,
    pub fit_offsets_um: BTreeMap<String, Vec<[i32; 2]>>,
    pub thread_pitch_mm: Vec<[f64; 2]>,
    pub thread_class: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct References {
    pub drawing: String,
    pub fits: String,
    pub threads: String,
    pub source: String,
    pub review: String,
}
impl Default for Standard {
    fn default() -> Self {
        serde_json::from_str(include_str!("../../../standards/jis-2019.json"))
            .expect("checked-in standard")
    }
}
impl Standard {
    pub fn validate(&self) -> Res<()> {
        let layout = &self.layout;
        let increasing =
            |a: &[f64]| !a.is_empty() && a[0] > 0. && a.windows(2).all(|w| w[0] < w[1]);
        if self.schema != 1
            || [
                &self.id,
                &self.references.drawing,
                &self.references.fits,
                &self.references.threads,
                &self.references.source,
                &self.references.review,
                &self.thread_class,
            ]
            .iter()
            .any(|s| s.trim().is_empty() || s.contains(['\n', '\r']))
            || !increasing(&self.widths_mm)
            || !increasing(&self.fit_bands_mm)
            || self.fit_offsets_um.is_empty()
            || self.fit_offsets_um.iter().any(|(k, v)| {
                k.is_empty()
                    || v.len() != self.fit_bands_mm.len()
                    || v.iter().any(|[lo, hi]| lo >= hi)
            })
            || self.thread_pitch_mm.iter().any(|[d, p]| {
                *d <= *p || *p <= 0. || (*p * 1000. - (*p * 1000.).round()).abs() > 1e-8
            })
            || !(1.0..=5.).contains(&self.pen_ratio)
            || self.min_border_mm <= 0.
            || !(5.0..=12.).contains(&self.a3_margin_mm)
            || layout.scales.is_empty()
            || layout.scales.windows(2).any(|x| x[0] <= x[1])
            || layout.scales.iter().any(|k| !(0.0001..=100.).contains(k))
            || layout.pitch_mm < layout.text_mm + 2.
            || !(0.5..=12.).contains(&layout.hatch_pitch_mm)
            || layout.gap_mm < 0.
            || layout.first_mm < 5.
            || !(2.0..=6.).contains(&layout.text_mm)
            || !(1.0..=5.).contains(&layout.arrow_mm)
            || layout.thin_mm <= 0.
            || layout.thick_mm <= layout.thin_mm
        {
            return Err("規格設定エラー。schema・版・尺度・寸法間隔・公差表・線幅を確認".into());
        }
        Ok(())
    }
    pub fn fit(&self, n: f64, name: &str) -> Res<[f64; 2]> {
        if n <= 0. {
            return Err("expected positive fit diameter".into());
        }
        let i = self
            .fit_bands_mm
            .iter()
            .position(|max| n <= max + 1e-9)
            .ok_or("fit outside configured range")?;
        let b = self
            .fit_offsets_um
            .get(name)
            .and_then(|v| v.get(i))
            .ok_or("fit not defined by this standard")?;
        Ok(b.map(|v| v as f64 / 1000.))
    }
}
