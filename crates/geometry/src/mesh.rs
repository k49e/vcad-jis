//! Millimetre STL input and vcad's native imported-mesh interchange.
use std::collections::HashMap;
use std::{fs, path::Path};
use vcad_jis_model::Res;
use vcad_kernel_tessellate::TriangleMesh;
pub fn read(bytes: &[u8]) -> Res<TriangleMesh> {
    let header = bytes.get(80..84).ok_or("missing binary STL header")?;
    let n = u32::from_le_bytes(header.try_into()?) as usize;
    if n == 0 || n > 2_000_000 || bytes.len() != 84 + 50 * n {
        return Err("expected exact binary STL (1–2000000 triangles, mm)".into());
    }
    let mut vertices = vec![];
    let mut indices = vec![];
    let mut lut = HashMap::new();
    for rec in bytes[84..].chunks_exact(50) {
        let mut tri = [0u32; 3];
        for (j, v) in rec[12..48].chunks_exact(12).enumerate() {
            let mut xyz = [0.; 3];
            for (i, b) in v.chunks_exact(4).enumerate() {
                let x = f32::from_le_bytes(b.try_into()?);
                if !x.is_finite() || x.abs() > 1e6 {
                    return Err("invalid STL vertex".into());
                }
                xyz[i] = x;
            }
            let key = xyz.map(|x| ((x as f64) * 1e5).round() as i64);
            let idx = *lut.entry(key).or_insert_with(|| {
                let i = (vertices.len() / 3) as u32;
                vertices.extend(xyz);
                i
            });
            tri[j] = idx
        }
        if tri[0] != tri[1] && tri[1] != tri[2] && tri[2] != tri[0] {
            indices.extend(tri)
        }
    }
    if indices.is_empty() {
        return Err("empty mesh after welding".into());
    }
    Ok(TriangleMesh {
        vertices,
        indices,
        normals: vec![],
        face_ids: vec![],
        face_kinds: vec![],
    })
}
// Stream numeric arrays to disk instead of building a JSON Value per coordinate.
pub fn save(m: &TriangleMesh, title: &str, path: &Path) -> Res<()> {
    use std::io::{BufWriter, Write};
    let mut f = BufWriter::new(fs::File::create(path)?);
    f.write_all(br#"{"version":"0.1","nodes":{"1":{"id":1,"name":"#)?;
    serde_json::to_writer(&mut f, title)?;
    f.write_all(br#","op":{"type":"ImportedMesh","positions":"#)?;
    serde_json::to_writer(&mut f, &m.vertices)?;
    f.write_all(br#","indices":"#)?;
    serde_json::to_writer(&mut f, &m.indices)?;
    f.write_all(br#"}}},"materials":{"default":{"name":"default","color":[0.54,0.68,0.79],"metallic":0.42,"roughness":0.4}},"part_materials":{},"roots":[{"root":1,"material":"default"}]}"#)?;
    f.flush()?;
    Ok(())
}
#[test]
fn rejects_corrupt() {
    assert!(read(&[0; 84]).is_err());
    let mut b = [0; 134];
    b[80] = 1;
    b[96..100].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(read(&b).is_err());
}
