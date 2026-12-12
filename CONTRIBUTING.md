# Working on vcad-jis

Tested locally with Rust 1.94.0 on Apple Silicon. The CI matrix targets Ubuntu, macOS and Windows. CI checks the CLI and editor logic without opening a window. Native window behaviour, font rendering and the optional macOS vcad bridge need separate manual checks.

## Setup

Use the stable Rust toolchain with the rustfmt and clippy components. Use a native linker, such as Xcode command line tools on macOS or MSVC Build Tools with the Windows SDK on Windows. Ubuntu GUI builds can install the following dependencies.

```sh
sudo apt-get install build-essential pkg-config libwayland-dev libxkbcommon-dev libx11-dev libxi-dev libxcursor-dev libgl1-mesa-dev
```

From the project root, run these checks.

```sh
cargo fmt --all --check
cargo test --locked -p vcad-jis
cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo run --locked --release --features gui -- gui
```

With a custom `CARGO_TARGET_DIR`, use that directory in place of `target`. For a local Mac build run `scripts/build-macos.sh`. It assembles an ad hoc signed app for your Mac and a headless executable in `target/dist`. It does not install services, register MCP clients or publish binaries.

## Workspace

| Crate | Responsibilities |
| --- | --- |
| [standards](crates/standards) | Versioned profile parsing, numerical validation and fit lookup |
| [model](crates/model) | Sheet data, drawing checks and dimension semantics |
| [geometry](crates/geometry) | Mesh import, recognition, slicing and synthetic parts |
| [layout](crates/layout) | Views, hatching placement, callouts, dimension candidates and symbols |
| [export](crates/export) | PDF and DXF writers, embedded font |
| [core](crates/core) | Drawing and edit pipeline, optional desktop bridge |
| [cli](crates/cli) | Commands and end-to-end tests |
| [gui](crates/gui) | Native egui application |
| [mcp](crates/mcp) | Local stdio server and path checks |

The CLI uses the workspace default member. Use `--features gui` to opt in to the windowing dependencies. Paper coordinates are mm from the bottom left. For axis Y the working coordinates become (Y,Z,X), and for Z they become (Z,X,Y). The original mesh keeps its input orientation. Hole coordinates in the report are measured from the lower-left of the right-view bounds.

## Changes

Start with a minimal synthetic case in [samples.rs](crates/geometry/src/samples.rs). Test both successful and rejected inputs. Run the example generator in a new directory and inspect dimensions and layer visibility in a PDF and DXF viewer. Use public-domain or self-authored data only. Do not include confidential CAD files, copies of standards, absolute paths, personal identifiers or production drawings in issues or fixtures.

When updating the [profile](standards/README.md), record the edition and source and add tests on both sides of a band boundary. Keep general layout choices distinct from standard requirements. For a release, check the platform matrix, reproduce sample files from the tagged source and inspect the contents before publishing.

## Release review

A pushed version tag such as `v0.3.0` runs the platform matrix, bundles the Linux job's sample files with a SHA-256 checksum and stages a draft GitHub Release. Only the tag job can create the draft. Review its assets, add release notes and publish manually. The workflow does not publish binaries or packages to a registry.
