use super::*;
use sha2::{Digest, Sha256};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn load(path: &Path) -> Res<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn json_file<T: Serialize>(p: PathBuf, v: &T) -> Res<()> {
    let mut b = BufWriter::new(fs::File::create(p)?);
    serde_json::to_writer_pretty(&mut b, v)?;
    b.flush()?;
    Ok(())
}
pub fn settings(mut input: Value, standard: Option<&Path>) -> Res<Settings> {
    if !input.is_object() {
        return Err("settings must be a JSON object".into());
    }
    if let Some(path) = standard {
        input["standard"] = load(path)?
    }
    let mut c: Settings = serde_json::from_value(input.clone())?;
    let l = &c.standard.layout;
    if input.get("thin").is_none() {
        c.thin = l.thin_mm
    }
    if input.get("thick").is_none() {
        c.thick = l.thick_mm
    }
    if input.get("text").is_none() {
        c.text = l.text_mm
    }
    if input.get("arrow").is_none() {
        c.arrow = l.arrow_mm
    }
    c.check()?;
    Ok(c)
}
fn read_mesh(input: &Path) -> Res<vcad_kernel_tessellate::TriangleMesh> {
    if fs::metadata(input)?.len() > 100_000_084 {
        return Err("input over binary STL limit".into());
    }
    mesh::read(&fs::read(input)?)
}
pub fn inspect(input: &Path, c: &Settings) -> Res<Value> {
    Ok(serde_json::to_value(recognize::analyze(
        &mut read_mesh(input)?,
        c,
    )?)?)
}
pub fn sheet(mut v: Value) -> Res<Page> {
    Ok(if v.get("sheet").is_none() {
        Page {
            sheet: serde_json::from_value(v)?,
            scale: 1.,
            dimensions: vec![],
            facts: json!({}),
        }
    } else if v.get("main").is_some() {
        Page {
            scale: v["main"]["scale"].as_f64().ok_or("missing scale")?,
            sheet: serde_json::from_value(v["sheet"].take())?,
            dimensions: vec![],
            facts: json!({"source":"vcad DrawingResult","views":v["views"]}),
        }
    } else {
        serde_json::from_value(v)?
    })
}
pub fn generate(input: &Path, mut c: Settings, out: &Path) -> Res<Value> {
    if out.exists() {
        return Err("既存フォルダは上書きできません".into());
    }
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = tempfile::Builder::new()
        .prefix(".vcad-rs-")
        .tempdir_in(parent)?;
    let dir = tmp.path();
    let stl = input
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("stl"));
    let mut p = if stl {
        if !c.paper_dims.is_empty() {
            return Err("paper dimensions need sheet input".into());
        }
        let mut m = read_mesh(input)?;
        fs::copy(input, dir.join("input.stl"))?;
        mesh::save(&m, &c.title, &dir.join("model.vcad"))?;
        if c.automatic && c.dims.is_empty() && c.leaders.is_empty() && c.internal_gear.is_none() {
            let analysis = recognize::analyze(&mut m, &c)?;
            json_file(dir.join("features.json"), &analysis)?;
            if c.title == "部品図" {
                c.title = if analysis.cylinders.iter().any(|r| !r.bore) {
                    "回転部品"
                } else if !analysis.cylinders.is_empty() {
                    "穴付き部品"
                } else {
                    "部品図"
                }
                .into()
            }

            auto::draw(&m, &analysis, &c)?
        } else {
            let mut rings = Vec::new();
            if c.recover_circles {
                // Manual annotations use the input XZ and YZ frames.
                let fixed = Settings {
                    axis: Some("x".into()),
                    ..c.clone()
                };
                rings = recognize::analyze(&mut m, &fixed)?.cylinders;
            }
            let selected = rings
                .iter()
                .filter(|r| !c.exclude.contains(&r.id))
                .collect::<Vec<_>>();
            projection::draw(&m, &c, &selected)?
        }
    } else {
        fs::copy(input, dir.join("input.sheet.json"))?;
        let mut p = sheet(load(input)?)?;
        if !c.paper_dims.is_empty() {
            dimensions(&mut p, &c)?
        }
        p
    };
    if !p.facts.is_object() {
        return Err("sheet facts must be an object".into());
    }
    if p.facts["holes"].is_array() {
        json_file(dir.join("holes.json"), &p.facts["holes"])?;
    }
    if !c.annotations.is_empty() {
        symbols::apply(&mut p, &c.annotations)?
    }
    p.facts["source_kind"] = json!(if stl { "mesh" } else { "sheet" });
    let r = emit(&mut p, &c, dir)?;
    if out.exists() {
        return Err("destination appeared during export".into());
    }
    fs::rename(dir, out)?;
    Ok(r)
}
fn emit(p: &mut Page, c: &Settings, dir: &Path) -> Res<Value> {
    let mut warnings = validate(p, c)?;
    if let Some(entries) = p.facts["leader_fits"].as_array_mut() {
        for e in entries {
            let n = e["nominal"].as_f64().ok_or("bad nominal")?;
            let off = c.standard.fit(n, e["fit"].as_str().ok_or("bad fit")?)?;
            e["limits_mm"] = json!(off.map(|d| ((n + d) * 1e9).round() / 1e9));
        }
    }
    let bytes = pdf::render(&p.sheet, c, &mut warnings)?;
    fs::write(dir.join("drawing.pdf"), bytes)?;
    dxf::export(p, c, &dir.join("editable.dxf"), true)?;
    dxf::export(p, c, &dir.join("outline.dxf"), false)?;
    let report = json!({"status":"review_required","standard_verified":false,"standard_id":c.standard.id,
 "reference":c.standard.references,"standard_sha256":digest(&serde_json::to_vec_pretty(&c.standard)?),
 "warnings":warnings,"facts":p.facts,"dimensions":p.dimensions,"scale":p.scale,
 "manual":["投影の向きと寸法の過不足","ねじ・材質・はめあい・仕上げ","形状認識・干渉・記号の目視確認","適用する規格と指定用紙の照合"]});
    json_file(dir.join("check.json"), &report)?;
    json_file(dir.join("settings.json"), c)?;
    json_file(dir.join("drawing.sheet.json"), p)?;
    json_file(dir.join("standard.json"), &c.standard)?;
    Ok(report)
}
