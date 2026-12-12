//! R2010 ASCII DXF. Use native DIMENSION entities and independent anonymous
//! rendering blocks so both CAD editors and non-regenerating viewers show them.
use super::*;
use std::f64::consts::TAU;
use std::fmt::Display;
use std::io::{BufWriter, Write};
struct Writer {
    out: BufWriter<fs::File>,
    next: usize,
    k: f64,
    owner: usize,
}
impl Writer {
    fn tag(&mut self, n: u16, x: impl Display) -> Res<()> {
        writeln!(self.out, "{n}\n{x}")?;
        Ok(())
    }
    fn pt(&mut self, n: u16, p: [f64; 2]) -> Res<()> {
        self.tag(n, p[0] * self.k)?;
        self.tag(n + 10, p[1] * self.k)?;
        self.tag(n + 20, 0)
    }
    fn handle(&mut self, n: u16, x: usize) -> Res<()> {
        self.tag(n, format!("{x:X}"))
    }
    fn new_id(&mut self, n: u16) -> Res<()> {
        self.next += 1;
        self.handle(n, self.next)
    }
    fn section(&mut self, name: &str) -> Res<()> {
        self.tag(0, "SECTION")?;
        self.tag(2, name)
    }
    fn table(&mut self, id: usize, name: &str, count: usize) -> Res<()> {
        self.tag(0, "TABLE")?;
        self.tag(2, name)?;
        self.handle(5, id)?;
        self.tag(330, 0)?;
        self.tag(100, "AcDbSymbolTable")?;
        self.tag(70, count)
    }
    fn record(&mut self, id: usize, name: &str, kind: &str, key: &str) -> Res<()> {
        self.tag(0, name)?;
        self.new_id(if name == "DIMSTYLE" { 105 } else { 5 })?;
        self.handle(330, id)?;
        self.tag(100, "AcDbSymbolTableRecord")?;
        self.tag(100, kind)?;
        self.tag(2, key)
    }
    fn entity(&mut self, name: &str, layer: &str, kind: &str) -> Res<()> {
        self.tag(0, name)?;
        self.new_id(5)?;
        self.handle(330, self.owner)?;
        self.tag(100, "AcDbEntity")?;
        self.tag(8, layer)?;
        self.tag(100, kind)
    }
    fn tables(&mut self, c: &Settings, n: usize) -> Res<()> {
        self.section("HEADER")?;
        self.tag(9, "$ACADVER")?;
        self.tag(1, "AC1024")?;
        self.tag(9, "$INSUNITS")?;
        self.tag(70, 4)?;
        self.tag(9, "$HANDSEED")?;
        self.tag(5, "FFFFFF")?;
        self.tag(9, "$LTSCALE")?;
        self.tag(40, self.k)?;
        self.tag(9, "$EXTMIN")?;
        self.pt(10, [0., 0.])?;
        self.tag(9, "$EXTMAX")?;
        self.pt(10, [420., 297.])?;
        self.tag(0, "ENDSEC")?;
        self.section("TABLES")?;
        self.table(1, "LTYPE", 6)?;
        for (name, pattern) in [
            ("ByLayer", &[][..]),
            ("ByBlock", &[]),
            ("Continuous", &[]),
            ("DASH", &[3., -1.5]),
            ("AXIS", &[6., -1.5, 1., -1.5]),
            ("CUT", &[8., -1.5, 1.5, -1.5]),
        ] {
            self.record(1, "LTYPE", "AcDbLinetypeTableRecord", name)?;
            self.tag(70, 0)?;
            self.tag(3, name)?;
            self.tag(72, 65)?;
            self.tag(73, pattern.len())?;
            self.tag(40, pattern.iter().map(|x: &f64| x.abs()).sum::<f64>())?;
            for x in pattern {
                self.tag(49, x)?;
                self.tag(74, 0)?
            }
        }
        self.tag(0, "ENDTAB")?;
        self.table(2, "LAYER", 10)?;
        for (name, w, lt) in [
            ("0", c.thin, "Continuous"),
            ("NOTE", c.thin, "Continuous"),
            ("DIMENSION", c.thin, "Continuous"),
            ("BORDER", c.thick, "Continuous"),
            ("VISIBLE", c.thick, "Continuous"),
            ("SECTION", c.thick, "Continuous"),
            ("HATCH", c.thin, "Continuous"),
            ("CENTER", c.thin, "AXIS"),
            ("HIDDEN", c.thin, "DASH"),
            ("CUTPLANE", c.thick, "CUT"),
        ] {
            self.record(2, "LAYER", "AcDbLayerTableRecord", name)?;
            self.tag(70, 0)?;
            self.tag(62, 7)?;
            self.tag(6, lt)?;
            self.tag(370, (w * 100.).round() as u32)?;
            self.tag(390, "0")?
        }
        self.tag(0, "ENDTAB")?;
        self.table(3, "STYLE", 1)?;
        self.record(3, "STYLE", "AcDbTextStyleTableRecord", "NOTE")?;
        let font = self.next;
        self.tag(70, 0)?;
        self.tag(40, 0)?;
        self.tag(41, 1)?;
        self.tag(50, 0)?;
        self.tag(71, 0)?;
        self.tag(42, c.text * self.k)?;
        self.tag(3, "DraftSansJP-Regular.ttf")?;
        self.tag(4, "")?;
        self.tag(0, "ENDTAB")?;
        self.table(4, "APPID", 1)?;
        self.record(4, "APPID", "AcDbRegAppTableRecord", "ACAD")?;
        self.tag(70, 0)?;
        self.tag(0, "ENDTAB")?;
        self.table(5, "DIMSTYLE", 1)?;
        self.tag(100, "AcDbDimStyleTable")?;
        self.tag(71, 1)?;
        self.record(5, "DIMSTYLE", "AcDbDimStyleTableRecord", "JIS-DRAFT")?;
        self.tag(70, 0)?;
        self.handle(340, font)?;
        for (n, val) in [
            (41, c.arrow),
            (42, 1.),
            (44, 1.5),
            (140, c.text),
            (147, 0.85),
        ] {
            self.tag(n, val * self.k)?
        }
        self.tag(77, 1)?;
        self.tag(78, 8)?;
        self.tag(271, c.precision)?;
        self.tag(278, 46)?;
        self.tag(0, "ENDTAB")?;
        self.table(6, "BLOCK_RECORD", n + 2)?;
        for i in 0..n + 2 {
            self.tag(0, "BLOCK_RECORD")?;
            self.handle(5, i + 16)?;
            self.tag(330, 6)?;
            self.tag(100, "AcDbSymbolTableRecord")?;
            self.tag(100, "AcDbBlockTableRecord")?;
            self.tag(2, block_name(i))?;
            self.tag(70, 0)?;
            self.tag(280, 1)?;
            self.tag(281, 0)?
        }
        self.tag(0, "ENDTAB")?;
        self.tag(0, "ENDSEC")
    }
    fn geom(&mut self, s: &DrawingSheet, block: bool, counts: [usize; 3]) -> Res<()> {
        let pt = |p: P| [p.x, p.y];
        for l in s.lines.iter().take(counts[0]) {
            self.entity("LINE", l.class.dxf_layer(), "AcDbLine")?;
            self.pt(10, pt(l.start))?;
            self.pt(11, pt(l.end))?
        }
        for a in &s.arcs {
            let r = &a.arc;
            let arc = (r.end_angle - r.start_angle).abs() < TAU - 1e-8;
            self.entity(
                if arc { "ARC" } else { "CIRCLE" },
                a.class.dxf_layer(),
                "AcDbCircle",
            )?;
            self.pt(10, pt(r.center))?;
            self.tag(40, r.radius * self.k)?;
            if arc {
                self.tag(100, "AcDbArc")?;
                self.tag(
                    50,
                    r.start_angle.min(r.end_angle).to_degrees().rem_euclid(360.),
                )?;
                self.tag(
                    51,
                    r.start_angle.max(r.end_angle).to_degrees().rem_euclid(360.),
                )?;
            }
        }
        for p in s.polygons.iter().take(counts[2]) {
            for i in 2..p.points.len() {
                self.entity("SOLID", p.class.dxf_layer(), "AcDbTrace")?;
                for (j, idx) in [0, i - 1, i, i].iter().enumerate() {
                    self.pt(10 + j as u16, pt(p.points[*idx]))?
                }
            }
        }
        for t in s.texts.iter().take(counts[1]) {
            if block {
                self.entity("MTEXT", "DIMENSION", "AcDbMText")?;
                self.pt(10, pt(t.position))?;
                self.tag(40, t.height * self.k)?;
                self.tag(71, 5)?;
                self.tag(1, &t.text)?;
                self.tag(7, "NOTE")?;
                self.tag(11, t.rotation.cos())?;
                self.tag(21, t.rotation.sin())?;
                self.tag(31, 0)?
            } else {
                self.entity("TEXT", "NOTE", "AcDbText")?;
                self.pt(10, pt(t.position))?;
                self.tag(40, t.height * self.k)?;
                self.tag(1, &t.text)?;
                self.tag(50, t.rotation.to_degrees())?;
                self.tag(7, "NOTE")?;
                self.tag(72, t.alignment.dxf_horizontal())?;
                self.pt(11, pt(t.position))?;
                self.tag(100, "AcDbText")?;
                self.tag(73, t.alignment.dxf_vertical())?
            }
        }
        Ok(())
    }
}
fn block_name(i: usize) -> String {
    match i {
        0 => "*Model_Space".into(),
        1 => "*Paper_Space".into(),
        _ => format!("*D{}", i - 1),
    }
}
pub fn export(p: &Page, c: &Settings, path: &Path, native: bool) -> Res<()> {
    let dims = if native { recover(p)? } else { Vec::new() };
    let mut w = Writer {
        out: BufWriter::new(fs::File::create(path)?),
        next: 0x1000 + dims.len(),
        k: 1. / p.scale,
        owner: 16,
    };
    w.tables(c, dims.len())?;
    w.section("BLOCKS")?;
    let mut anchor = vec![];
    for i in 0..dims.len() + 2 {
        w.owner = 16 + i;
        w.entity("BLOCK", "0", "AcDbBlockBegin")?;
        w.tag(2, block_name(i))?;
        w.tag(70, usize::from(i >= 2))?;
        w.pt(10, [0., 0.])?;
        w.tag(3, block_name(i))?;
        w.tag(1, "")?;
        if i >= 2 {
            let mut s = DrawingSheet::new(SheetSize::A3);
            s.lines.clear();
            dims[i - 2].place(&mut s, c)?;
            anchor.push(s.texts[0].position);
            w.geom(&s, true, [usize::MAX; 3])?
        }
        w.entity("ENDBLK", "0", "AcDbBlockEnd")?;
    }
    w.tag(0, "ENDSEC")?;
    w.section("ENTITIES")?;
    w.owner = 16;
    let count = if native && p.facts["before_dimensions"].is_array() {
        serde_json::from_value(p.facts["before_dimensions"].clone())?
    } else {
        [usize::MAX; 3]
    };
    w.geom(&p.sheet, false, count)?;
    for (i, (z, d)) in p.dimensions.iter().zip(&dims).enumerate() {
        let ext = z.extension.as_ref().ok_or("dimension metadata")?;
        let text = format!(
            "{}<>{}",
            ext["prefix"].as_str().unwrap_or(""),
            ext["suffix"].as_str().unwrap_or("")
        );
        if text.contains(['\n', '\r']) {
            return Err("invalid dimension".into());
        }
        w.entity("DIMENSION", "DIMENSION", "AcDbDimension")?;
        w.tag(2, block_name(i + 2))?;
        w.pt(10, z.base)?;
        w.pt(11, [anchor[i].x, anchor[i].y])?;
        w.tag(70, 160)?;
        w.tag(71, 5)?;
        w.tag(1, text)?;
        w.tag(3, "JIS-DRAFT")?;
        w.tag(100, "AcDbAlignedDimension")?;
        w.pt(13, z.p1)?;
        w.pt(14, z.p2)?;
        w.tag(50, if z.vertical { 90 } else { 0 })?;
        w.tag(100, "AcDbRotatedDimension")?;
        w.tag(1001, "ACAD")?;
        w.tag(1000, "DSTYLE")?;
        w.tag(1002, "{")?;
        w.tag(1070, 144)?;
        w.tag(1040, p.scale / d.scale)?;
        if let Some([lo, hi]) = d.notation.limits {
            w.tag(1070, 71)?;
            w.tag(1070, 1)?;
            for (code, v) in [(47, hi), (48, -lo)] {
                w.tag(1070, code)?;
                w.tag(1040, v)?
            }
        }
        w.tag(1002, "}")?;
    }
    w.tag(0, "ENDSEC")?;
    w.tag(0, "EOF")?;
    w.out.flush()?;
    Ok(())
}
