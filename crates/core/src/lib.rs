//! Shared entry points for the CLI, native editor and read/write MCP tools.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{env, fs, path::Path};
use vcad_jis_export::{dxf, pdf};
use vcad_jis_geometry::{mesh, recognize};
use vcad_jis_layout::{auto, projection, symbols};
use vcad_jis_model::*;
pub mod bridge;
pub mod edit;
pub mod pipeline;
