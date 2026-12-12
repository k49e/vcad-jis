//! Command-line entry point.
use serde_json::json;
use std::{
    env,
    path::{Path, PathBuf},
};
use vcad_jis_core::{bridge, edit, pipeline::*};
#[cfg(feature = "gui")]
use vcad_jis_gui as gui;
use vcad_jis_mcp as mcp;
use vcad_jis_model::Res;
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
const HELP: &str = "vcad-jis · draft one mechanical part in millimetres

  vcad-jis samples NEW_DIR
  vcad-jis draw OUT [--input MODEL.stl|SHEET.json] [--settings FILE] [--standard FILE] [--axis x|y|z]
  vcad-jis inspect MODEL.stl [--axis x|y|z] [--settings FILE] [--standard FILE]
  vcad-jis edit DRAWING OUT CHANGES.json
  vcad-jis gui [DRAWING]          Build with --features gui
  vcad-jis mcp ROOT               Local JSON-RPC over stdio
  vcad-jis standard [FILE]
  vcad-jis INPUT SETTINGS OUT

Supply a binary STL in mm or omit --input to read the open part in vcad.app.
Outputs use a new directory. Check every drawing before manufacture.";

fn run() -> Res<()> {
    let a: Vec<_> = env::args().skip(1).collect();
    #[cfg(feature = "gui")]
    if a.first()
        .is_none_or(|s| s.starts_with("-psn_") || s.starts_with("-NS") || s.starts_with("-Apple"))
        && env::current_exe()?
            .file_name()
            .is_some_and(|s| s == "vcad-jis-editor")
    {
        return gui::open(None);
    }
    let cmd = a.first().map(String::as_str).unwrap_or("--help");
    let v = match cmd {
        "--version" | "-V" => {
            println!("vcad-jis {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "samples" if a.len() == 2 => {
            use vcad_jis_geometry::samples::*;
            let dir = Path::new(&a[1]);
            std::fs::create_dir(dir)?;
            for (name, m) in [
                ("shaft", shaft(96)),
                ("sleeve", sleeve()),
                ("plate", plate()),
                ("block", block()),
                ("blind", blind()),
            ] {
                std::fs::write(dir.join(format!("{name}.stl")), bytes(m))?;
            }
            return Ok(());
        }
        "--help" | "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        "standard" if a.len() <= 2 => {
            let s = settings(json!({}), a.get(1).map(Path::new))?;
            json!(s.standard)
        }
        "mcp" if a.len() == 2 => return mcp::serve(Path::new(&a[1])),
        #[cfg(not(feature = "gui"))]
        "gui" => return Err("Rebuild vcad-jis with --features gui to enable the editor.".into()),
        #[cfg(feature = "gui")]
        "gui" if a.len() <= 2 => return gui::open(a.get(1).map(PathBuf::from)),
        "edit" if a.len() == 4 => {
            edit::apply(Path::new(&a[1]), Path::new(&a[2]), load(Path::new(&a[3]))?)?
        }
        "draw" | "inspect" if a.len() >= 2 => {
            let mut input = None;
            let mut profile = json!({});
            let mut std = None;
            let mut axis = None;
            let mut it = a[2..].iter();
            while let Some(k) = it.next() {
                let value = it.next().ok_or("missing option value")?;
                match k.as_str() {
                    "--settings" => profile = load(Path::new(value))?,
                    "--standard" => std = Some(Path::new(value)),
                    "--input" if cmd == "draw" => input = Some(PathBuf::from(value)),
                    "--axis" => axis = Some(value),
                    _ => return Err(HELP.into()),
                }
            }
            if !profile.is_object() {
                return Err("settings must be a JSON object".into());
            }
            if let Some(ax) = axis {
                profile["axis"] = json!(ax)
            }
            if cmd == "inspect" {
                inspect(Path::new(&a[1]), &settings(profile, std)?)?
            } else {
                let out = Path::new(&a[1]);
                let tmp;
                let input = if let Some(f) = input {
                    f
                } else {
                    tmp = tempfile::tempdir()?;
                    let path = tmp.path().join("part.stl");
                    let name = bridge::current(&path)?;
                    if profile.get("title").is_none() {
                        profile["title"] = json!(name)
                    }
                    path
                };
                let r = generate(&input, settings(profile, std)?, out)?;
                for warning in r["warnings"].as_array().into_iter().flatten() {
                    eprintln!("要確認 {}", warning.as_str().unwrap_or(""))
                }
                eprintln!("保存しました {}", out.display());
                return Ok(());
            }
        }
        _ if a.len() == 3 && Path::new(&a[0]).is_file() => generate(
            Path::new(&a[0]),
            settings(load(Path::new(&a[1]))?, None)?,
            Path::new(&a[2]),
        )?,
        _ => return Err(HELP.into()),
    };
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}
