//! End-to-end tests exercise the distributed CLI in private temporary directories.
use serde_json::{json, Value};
use std::path::Path;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
use vcad_jis_geometry::samples;
const BIN: &str = env!("CARGO_BIN_EXE_vcad-jis");
fn run(root: &Path, args: &[&str], ok: bool) -> Value {
    let o = Command::new(BIN)
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert_eq!(
        o.status.success(),
        ok,
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    if ok && !o.stdout.is_empty() {
        serde_json::from_slice(&o.stdout).unwrap()
    } else {
        Value::Null
    }
}
fn put(p: &Path, name: &str, data: impl AsRef<[u8]>) {
    fs::write(p.join(name), data).unwrap()
}
fn read(p: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(p.join(name)).unwrap()).unwrap()
}
fn fixture(p: &Path) {
    put(p, "part.stl", samples::bytes(samples::plate()));
    put(p, "style.json", "{}");
}
#[test]
fn rotated_and_sparse() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    for n in [24, 64, 192] {
        for i in 0..3 {
            let mut t = samples::shaft(n);
            for tri in &mut t {
                for v in tri {
                    v[0] += 0.00049 + v[1] * 0.000002;
                    v.rotate_right(i)
                }
            }
            put(p, "shaft.stl", samples::bytes(t));
            let q = run(p, &["inspect", "shaft.stl"], true);
            assert_eq!(q["axis"], ["x", "y", "z"][i]);
            assert_eq!(q["watertight"], true);
            assert_eq!(q["cylinders"].as_array().unwrap().len(), 4, "{n} {q}");
            assert_eq!(q["cylinders"][2]["dia"], 32.);
        }
    }
}
#[test]
fn open_and_polygon() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let mut t = samples::shaft(96);
    t.remove(0);
    put(p, "open.stl", samples::bytes(t));
    let q = run(p, &["inspect", "open.stl"], true);
    assert_eq!(q["watertight"], false);
    assert_eq!(q["cylinders"], json!([]));
    put(p, "hex.stl", samples::bytes(samples::shaft(6)));
    assert_eq!(
        run(p, &["inspect", "hex.stl"], true)["cylinders"],
        json!([])
    );
}
#[test]
fn generic_drawings_have_expected_dimensions() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fixture(p);
    for (name, model, count) in [
        ("plate", samples::plate(), 7),
        ("shaft", samples::shaft(96), 8),
        ("sleeve", samples::sleeve(), 5),
        ("block", samples::block(), 3),
        ("blind", samples::blind(), 4),
    ] {
        put(p, "part.stl", samples::bytes(model));
        let data = run(p, &["part.stl", "style.json", name], true);
        assert_eq!(
            data["dimensions"].as_array().unwrap().len(),
            count,
            "{name}"
        );
        assert_eq!(data["standard_verified"], false);
        assert!(
            data["warnings"].as_array().unwrap().iter().all(|w| ![
                "重なり",
                "重複",
                "配置候補不足",
                "近接",
                "交差"
            ]
            .iter()
            .any(|s| w.as_str().unwrap().contains(s))),
            "{}",
            data["warnings"]
        );
        assert_eq!(
            read(p, &format!("{name}/model.vcad"))["nodes"]["1"]["op"]["type"],
            "ImportedMesh"
        );
        let dxf = fs::read_to_string(p.join(name).join("editable.dxf")).unwrap();
        assert_eq!(dxf.matches("\nDIMENSION\n5\n").count(), count);
    }
    assert_eq!(read(p, "blind/check.json")["facts"]["section"], "axial");
    let blind = read(p, "blind/holes.json");
    assert_eq!(blind[0]["depth"], 12.);
    assert_eq!(blind[0]["diameter"], 8.);
    assert_eq!(blind[0]["from"], "右");
    let report = read(p, "plate/check.json");
    let holes = &report["facts"]["holes"];
    assert_eq!(holes.as_array().unwrap().len(), 4);
    assert_eq!(report["facts"]["hole_style"], "leader");
    for h in holes.as_array().unwrap() {
        assert_eq!(h["counterbore"], json!([10., 3.]));
        assert_eq!(h["diameter"], 6.);
        assert!(h["depth"].is_null())
    }
    let sleeve = read(p, "sleeve/drawing.sheet.json");
    assert_eq!(sleeve["facts"]["section"], "axial");
    let mid = sleeve["facts"]["front_center"][1].as_f64().unwrap();
    let hatched: Vec<_> = sleeve["sheet"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["class"] == "hatch")
        .collect();
    assert!(hatched.len() > 8);
    for l in hatched {
        let a = l["start"]["y"].as_f64().unwrap() - mid;
        let b = l["end"]["y"].as_f64().unwrap() - mid;
        assert!(a * b > 0. && a.abs().min(b.abs()) >= 15.99)
    }
}
#[test]
fn edition_is_data() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fixture(p);
    let mut std = run(p, &["standard"], true);
    std["id"] = json!("test-rules");
    std["layout"]["scales"] = json!([1., 0.5]);
    std["fit_offsets_um"]["h6"][3] = json!([-13, 0]);
    put(p, "custom.json", std.to_string());
    run(
        p,
        &[
            "draw",
            "trial",
            "--input",
            "part.stl",
            "--standard",
            "custom.json",
        ],
        true,
    );
    let cfg = read(p, "trial/check.json");
    assert_eq!(cfg["standard_id"], "test-rules");
    assert_eq!(cfg["scale"], 1.);
    assert_eq!(read(p, "trial/standard.json"), std);
    use sha2::{Digest, Sha256};
    let hash = format!(
        "{:x}",
        Sha256::digest(fs::read(p.join("trial/standard.json")).unwrap())
    );
    assert_eq!(cfg["standard_sha256"], hash);
    std["schema"] = json!(2);
    put(p, "custom.json", std.to_string());
    run(p, &["standard", "custom.json"], false);
    std["schema"] = json!(1);
    std["fit_bands_mm"] = json!([4, 3]);
    put(p, "custom.json", std.to_string());
    run(p, &["standard", "custom.json"], false);
}
#[test]
fn manual_edit_roundtrip() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fixture(p);
    run(p, &["part.stl", "style.json", "first"], true);
    put(
        p,
        "motion.json",
        r#"[{"op":"move","index":0,"shift":2,"offset":1}]"#,
    );
    let q = run(p, &["edit", "first", "second", "motion.json"], true);
    assert_eq!(q["dimensions"][0]["extension"]["notation"]["shift"], 2.);
    run(
        p,
        &["second/input.sheet.json", "second/settings.json", "replay"],
        true,
    );
    assert_eq!(
        fs::read(p.join("second/drawing.pdf")).unwrap(),
        fs::read(p.join("replay/drawing.pdf")).unwrap()
    );
    run(p, &["edit", "first", "second", "motion.json"], false);
    put(p, "bad.json", r#"[{"op":"remove","index":999}]"#);
    run(p, &["edit", "first", "third", "bad.json"], false);
    assert!(!p.join("third").exists());
}
#[test]
fn json_rpc_session() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fixture(p);
    let mut server = Command::new(BIN)
        .args(["mcp", "."])
        .current_dir(p)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let rpc = |id: i32, method: &str, params: Value| json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
    let tool = |id: i32, name: &str, args: Value| {
        rpc(id, "tools/call", json!({"name":name,"arguments":args}))
    };
    for msg in [
        rpc(1, "initialize", json!({"protocolVersion":"2025-06-18"})),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        rpc(2, "tools/list", json!({})),
        tool(3, "inspect_part", json!({"input":"part.stl"})),
        tool(4, "draw_part", json!({"input":"part.stl","output":"drawn"})),
        tool(
            5,
            "edit_dimensions",
            json!({"drawing":"drawn","output":"changed","changes":[{"op":"move","index":0,"offset":1.0,"shift":0.}]}),
        ),
        tool(6, "check_drawing", json!({"drawing":"changed"})),
        tool(7, "get_standard", json!({})),
        tool(8, "inspect_part", json!({"input":"../part.stl"})),
        tool(
            9,
            "draw_part",
            json!({"input":"part.stl","output":"changed"}),
        ),
        rpc(10, "ping", json!({})),
    ] {
        writeln!(input, "{msg}").unwrap()
    }
    drop(input);
    let out = server.wait_with_output().unwrap();
    let msgs: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(msgs.len(), 10);
    assert_eq!(msgs[1]["result"]["tools"].as_array().unwrap().len(), 5);
    for i in 3..=9 {
        assert_eq!(msgs[i - 1]["result"]["isError"], i >= 8, "{}", msgs[i - 1])
    }
    assert!(p.join("changed/drawing.pdf").exists());
}
#[test]
fn bore_from_left_and_manual_exclusion() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let mut m = samples::blind();
    for tri in &mut m {
        for v in tri.iter_mut() {
            v[0] = 32. - v[0];
        }
        tri.swap(0, 1);
    }
    put(p, "test.stl", samples::bytes(m));
    put(p, "cfg.json", "{}");
    let q = run(p, &["test.stl", "cfg.json", "bore"], true);
    assert_eq!(q["facts"]["holes"][0]["from"], "左");
    assert_eq!(q["facts"]["holes"][0]["depth"], 12.);
    let dims = q["dimensions"].as_array().unwrap();
    for label in ["⌀24", "⌀8", "12", "32"] {
        assert!(dims.iter().any(|x| x["label"] == label), "{label}");
    }
    let id = q["facts"]["recognition"]["cylinders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["bore"] == true)
        .unwrap()["id"]
        .clone();
    put(p, "exclude.json", json!({"exclude":[id]}).to_string());
    let q = run(p, &["test.stl", "exclude.json", "excluded"], true);
    assert_eq!(q["facts"]["holes"], json!([]));
    assert!(q["facts"]["section"].is_null());
    put(p, "bad.json", r#"{"exclude":["C9999"]}"#);
    run(p, &["test.stl", "bad.json", "bad"], false);
    assert!(!p.join("bad").exists());
}

#[test]
fn generate_demo_set_without_external_files() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    run(p, &["samples", "demo"], true);
    run(p, &["samples", "demo"], false);
    for name in ["plate", "block", "shaft", "blind", "sleeve"] {
        let f = format!("demo/{name}.stl");
        let q = run(p, &["inspect", &f], true);
        assert_eq!(q["watertight"], true);
    }
    run(p, &["draw", "out", "--input", "demo/plate.stl"], true);
    let pdf = fs::read(p.join("out/drawing.pdf")).unwrap();
    let has = |token: &[u8]| pdf.windows(token.len()).any(|s| s == token);
    assert!(has(b"/FontFile2") && has(b"/ToUnicode"));
    for code in [b"<2300>", b"<2334>", b"<21A7>"] {
        assert!(has(code), "missing engineering symbol {:?}", code);
    }
    let flat = fs::read_to_string(p.join("out/outline.dxf")).unwrap();
    assert!(!flat.contains("\nDIMENSION\n5\n"));
    assert!(flat.contains("\nLINE\n"));
    assert_eq!(
        read(p, "out/check.json")["facts"]["circles"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
}

#[test]
fn excluded_features_stay_out_of_circle_recovery() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    put(p, "part.stl", samples::bytes(samples::shaft(64)));
    let q = run(p, &["inspect", "part.stl"], true);
    let circle = &q["cylinders"][0];
    put(p, "cfg.json", json!({"exclude":[circle["id"]]}).to_string());
    let r = run(p, &["part.stl", "cfg.json", "out"], true);
    assert!(r["facts"]["circles"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["diameter_mm"] != circle["dia"]));
    assert_eq!(r["facts"]["circles"].as_array().unwrap().len(), 3);
}

#[test]
fn regenerate_with_profile_in_project_subdirectory() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fixture(p);
    put(
        p,
        "profile.json",
        include_str!("../../../examples/plate.json"),
    );
    run(
        p,
        &[
            "draw",
            "original",
            "--input",
            "part.stl",
            "--settings",
            "profile.json",
        ],
        true,
    );
    run(
        p,
        &[
            "draw",
            "copy",
            "--input",
            "original/input.stl",
            "--settings",
            "original/settings.json",
            "--standard",
            "original/standard.json",
        ],
        true,
    );
    use sha2::{Digest, Sha256};
    for key in [
        "drawing.pdf",
        "drawing.sheet.json",
        "editable.dxf",
        "outline.dxf",
        "standard.json",
    ] {
        assert_eq!(
            Sha256::digest(fs::read(p.join("original").join(key)).unwrap()),
            Sha256::digest(fs::read(p.join("copy").join(key)).unwrap()),
            "{key}"
        );
    }
}

#[test]
fn unsupported_or_missing_font_does_not_leave_partial_outputs() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    fixture(p);
    let r = Command::new(BIN)
        .env("VCAD_JIS_FONT", p.join("missing.ttf"))
        .current_dir(p)
        .args(["draw", "preview", "--input", "part.stl"])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(!p.join("preview").exists());
    assert_eq!(fs::read_dir(p).unwrap().count(), 2);
}
