//! Single-sheet vector PDF. Type 0 + embedded TrueType subset and ToUnicode.
//! Fails on missing glyphs rather than silently substituting question marks.
use super::*;
use std::{collections::BTreeMap, fmt::Write as _};
use subsetter::{subset, GlyphRemapper};
fn stream(data: &[u8], options: &str) -> Vec<u8> {
    [
        format!("<< /Length {} {} >>\nstream\n", data.len(), options).as_bytes(),
        data,
        b"\nendstream",
    ]
    .concat()
}
fn assemble(objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"%PDF-1.5\n%\xAA\xBB\xCC\xDD\n".to_vec();
    let n = objects.len() + 1;
    let mut xref = format!("xref\n0 {n}\n0000000000 65535 f \n");
    for (i, obj) in objects.iter().enumerate() {
        xref.push_str(&format!("{:010} 00000 n \n", out.len()));
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(obj);
        out.extend(b"\nendobj\n");
    }
    out.extend(
        format!(
            "{xref}trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            out.len()
        )
        .as_bytes(),
    );
    out
}
pub fn render(s: &DrawingSheet, c: &Settings, issues: &mut Vec<String>) -> Res<Vec<u8>> {
    let bytes = font()?;
    let face = ttf_parser::Face::parse(&bytes, 0).map_err(|_| "invalid font")?;
    if face.tables().glyf.is_none() {
        return Err("a TrueType glyf font is required".into());
    }
    let units = face.units_per_em() as f64;
    let mut remap = GlyphRemapper::new();
    let mut map = BTreeMap::new();
    let mut cmap=String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /JISLocal def /CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    let mut widths = String::new();
    for ch in s.texts.iter().flat_map(|t| t.text.chars()) {
        if map.contains_key(&ch) {
            continue;
        }
        let gid = face
            .glyph_index(ch)
            .ok_or_else(|| format!("font missing glyph {ch}"))?;
        let cid = remap.remap(gid.0);
        let adv = face.glyph_hor_advance(gid).ok_or("font advance missing")? as f64 / units;
        map.insert(ch, (cid, adv));
        let uni: String = ch
            .encode_utf16(&mut [0; 2])
            .iter()
            .map(|x| format!("{x:04X}"))
            .collect();
        writeln!(cmap, "1 beginbfchar\n<{cid:04X}> <{uni}>\nendbfchar")?;
        write!(widths, "{cid} [{:.3}] ", adv * 1000.)?;
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
    let font = subset(&bytes, 0, &remap).map_err(|_| "cannot subset font")?;
    let ps = face
        .names()
        .into_iter()
        .find(|n| n.name_id == 6 && n.is_unicode())
        .and_then(|n| n.to_string())
        .unwrap_or_else(|| "LocalFont".into());
    let name = format!(
        "VCADJP+{}",
        ps.chars()
            .filter(|x| x.is_ascii_alphanumeric() || *x == '-')
            .collect::<String>()
    );
    let mm = 72. / 25.4;
    let (w, h) = s.size.dimensions_mm();
    let mut content = format!("{mm:.8} 0 0 {mm:.8} 0 0 cm\n1 J 1 j\n");
    for l in [
        L::Hatch,
        L::Center,
        L::Hidden,
        L::Visible,
        L::Section,
        L::CuttingPlane,
        L::Dimension,
        L::Border,
    ] {
        let dash = l
            .dash_pattern_mm()
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(content, "{:.4} w [{dash}] 0 d", c.weight(l))?;
        for p in s.lines.iter().filter(|p| p.class == l) {
            writeln!(
                content,
                "{:.5} {:.5} m {:.5} {:.5} l S",
                p.start.x, p.start.y, p.end.x, p.end.y
            )?;
        }
        for a in s.arcs.iter().filter(|a| a.class == l).map(|a| &a.arc) {
            let span = a.end_angle - a.start_angle;
            let n = (span.abs() / 0.5).ceil().max(1.) as i32;
            let dt = span / n as f64;
            let f = 4. / 3. * (dt / 4.).tan();
            let xy = |t: f64, j: f64| {
                format!(
                    "{:.5} {:.5}",
                    a.center.x + a.radius * (t.cos() - j * t.sin()),
                    a.center.y + a.radius * (t.sin() + j * t.cos())
                )
            };
            writeln!(content, "{} m", xy(a.start_angle, 0.))?;
            for i in 0..n {
                let u = a.start_angle + dt * i as f64;
                writeln!(
                    content,
                    "{} {} {} c",
                    xy(u, f),
                    xy(u + dt, -f),
                    xy(u + dt, 0.)
                )?
            }
            writeln!(content, "S")?;
        }
    }
    for p in &s.polygons {
        for (i, q) in p.points.iter().enumerate() {
            writeln!(
                content,
                "{:.5} {:.5} {}",
                q.x,
                q.y,
                if i == 0 { "m" } else { "l" }
            )?
        }
        writeln!(content, "f")?;
    }
    let mut boxes = vec![];
    for t in &s.texts {
        let sz = t.height * if t.text.is_ascii() { 1.28 } else { 1.06 };
        let len = t.text.chars().map(|ch| map[&ch].1).sum::<f64>() * sz;
        let enc: String = t
            .text
            .chars()
            .map(|ch| format!("{:04X}", map[&ch].0))
            .collect();
        let dx = -0.5 * len * t.alignment.dxf_horizontal() as f64;
        let dy = -0.36 * sz * (t.alignment.dxf_vertical() as f64 - 1.);
        let (b, a) = t.rotation.sin_cos();
        let x = t.position.x + a * dx - b * dy;
        let y = t.position.y + b * dx + a * dy;
        let cx = x + a * len / 2. - b * sz * 0.36;
        let cy = y + b * len / 2. + a * sz * 0.36;
        let rx = (a.abs() * len + b.abs() * sz * 0.8) / 2.;
        let ry = (b.abs() * len + a.abs() * sz * 0.8) / 2.;
        if cx - rx < 0. || cy - ry < 0. || cx + rx > w || cy + ry > h {
            return Err(format!("text outside page {}", t.text).into());
        }
        for &(u, v, r, d, label) in &boxes {
            if f64::abs(cx - u) < rx + r && f64::abs(cy - v) < ry + d {
                issues.push(format!("文字範囲が重なっています {} / {label}", t.text))
            }
        }
        // Separating axis test for a line segment against the aligned text bounds.
        if s.lines.iter().any(|l| {
            let (dx, dy) = ((l.end.x - l.start.x) / 2., (l.end.y - l.start.y) / 2.);
            let (x, y) = (l.start.x + dx - cx, l.start.y + dy - cy);
            x.abs() < rx + dx.abs()
                && y.abs() < ry + dy.abs()
                && (x * dy - y * dx).abs() < rx * dy.abs() + ry * dx.abs()
        }) {
            issues.push(format!("B0001 §11.4 文字と直線の重なりを確認 {}", t.text))
        }
        // Test circular arcs against label boxes, including partial thread arcs.
        if s.arcs.iter().any(|arc| {
            let g = &arc.arc;
            let steps = (((g.end_angle - g.start_angle).abs() * g.radius / 0.3).ceil() as usize)
                .clamp(1, 10000);
            let px = (g.center.x - cx).abs();
            let py = (g.center.y - cy).abs();
            if px > g.radius + rx || py > g.radius + ry || (px + rx).hypot(py + ry) < g.radius {
                return false;
            }
            (0..=steps).any(|i| {
                let u = g.start_angle + (g.end_angle - g.start_angle) * i as f64 / steps as f64;
                (g.center.x + g.radius * u.cos() - cx).abs() < rx
                    && (g.center.y + g.radius * u.sin() - cy).abs() < ry
            })
        }) {
            issues.push(format!("B0001 §11.4 文字と円弧の重なりを確認 {}", t.text))
        }
        boxes.push((cx, cy, rx, ry, &t.text));
        writeln!(
            content,
            "BT /F1 {sz:.6} Tf {a:.7} {b:.7} {:.7} {a:.7} {x:.5} {y:.5} Tm <{enc}> Tj ET",
            -b
        )?;
    }
    let bb = face.global_bounding_box();
    let val = |i: i16| (1000. * i as f64 / units).round() as i32;
    Ok(assemble(vec![
 b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
 b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_vec(),
 format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.6} {:.6}] /Resources << /Font << /F1 4 0 R >> >> /Contents 9 0 R >>",w*mm,h*mm).into_bytes(),
 format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [5 0 R] /ToUnicode 8 0 R >>").into_bytes(),
 format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 6 0 R /W [{widths}] /CIDToGIDMap /Identity >>").into_bytes(),
 format!("<< /Type /FontDescriptor /FontName /{name} /FontBBox [{} {} {} {}] /Flags 4 /Ascent {} /Descent {} /CapHeight 720 /ItalicAngle 0 /StemV 80 /FontFile2 7 0 R >>",val(bb.x_min),val(bb.y_min),val(bb.x_max),val(bb.y_max),val(face.ascender()),val(face.descender())).into_bytes(),
 stream(&font,&format!("/Length1 {}",font.len())),stream(cmap.as_bytes(),""),stream(content.as_bytes(),"")]))
}
