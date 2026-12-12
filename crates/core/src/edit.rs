//! Keep the unannotated source separate from the editable paper dimensions.
use super::*;
use engineering::PaperDim;
pub struct Document {
    pub base: Page,
    pub cfg: Settings,
}
impl Document {
    pub fn open(dir: &Path) -> Res<Self> {
        let mut base = pipeline::sheet(pipeline::load(&dir.join("drawing.sheet.json"))?)?;
        let mut cfg = pipeline::settings(pipeline::load(&dir.join("settings.json"))?, None)?;
        cfg.paper_dims = recover(&base)?;
        if let Some(arr) = base.facts.get("before_dimensions") {
            let [l, t, q]: [usize; 3] = serde_json::from_value(arr.clone())?;
            if l > base.sheet.lines.len()
                || t > base.sheet.texts.len()
                || q > base.sheet.polygons.len()
            {
                return Err("invalid sheet boundary".into());
            }
            base.sheet.lines.truncate(l);
            base.sheet.texts.truncate(t);
            base.sheet.polygons.truncate(q);
        } else if !cfg.paper_dims.is_empty() {
            return Err("no editable dimension range".into());
        }
        base.dimensions.clear();
        cfg.annotations.clear();
        cfg.leaders.clear();
        cfg.dims.clear();
        cfg.internal_gear = None;
        Ok(Self { base, cfg })
    }
    pub fn save(&self, out: &Path) -> Res<Value> {
        let f = tempfile::NamedTempFile::new()?;
        let mut page = self.base.clone();
        page.facts["layout"]["manual"] = json!(true);
        serde_json::to_writer(f.as_file(), &page)?;
        pipeline::generate(f.path(), self.cfg.clone(), out)
    }
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Change {
    Move {
        index: usize,
        offset: f64,
        shift: f64,
    },
    Remove {
        index: usize,
    },
    Add {
        dimension: PaperDim,
    },
    Set {
        index: usize,
        dimension: PaperDim,
    },
}
pub fn apply(dir: &Path, out: &Path, patch: Value) -> Res<Value> {
    let mut doc = Document::open(dir)?;
    let d = &mut doc.cfg.paper_dims;
    for op in serde_json::from_value::<Vec<Change>>(patch)? {
        match op {
            Change::Move {
                index,
                offset,
                shift,
            } => {
                let m = d.get_mut(index).ok_or("index")?;
                m.at += offset;
                m.notation.shift += shift
            }
            Change::Remove { index } => {
                if index >= d.len() {
                    return Err("index".into());
                }
                d.remove(index);
            }
            Change::Add { dimension } => d.push(dimension),
            Change::Set { index, dimension } => *d.get_mut(index).ok_or("index")? = dimension,
        }
    }
    doc.save(out)
}
