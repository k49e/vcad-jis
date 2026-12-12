//! Orthographic projection, automatic dimension placement and engineering symbols.
use serde::Deserialize;
use serde_json::{json, Value};
use vcad_jis_geometry::{recognize, section};
use vcad_jis_model::*;
use vcad_kernel_drafting::{LineClass as L, Point2D as P, *};
pub mod auto;
pub mod projection;
pub mod symbols;
