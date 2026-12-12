//! PDF and DXF writers. The bundled font covers Japanese and drafting symbols.
use std::{fs, path::Path};
use vcad_jis_model::{recover, Page, Res, Settings};
use vcad_kernel_drafting::{LineClass as L, Point2D as P, *};
pub mod dxf;
pub mod pdf;
pub const FONT: &[u8] = include_bytes!("../../../assets/fonts/DraftSansJP-Regular.ttf");
pub fn font() -> Res<std::borrow::Cow<'static, [u8]>> {
    Ok(match std::env::var_os("VCAD_JIS_FONT") {
        Some(path) => fs::read(path)?.into(),
        None => FONT.into(),
    })
}
