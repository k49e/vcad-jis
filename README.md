# vcad-jis

[日本語](README.ja.md) · [Releases](https://github.com/kageyama-kotaro/vcad-jis/releases) · [Drawing profiles](standards/README.md) · [MCP](docs/mcp.md) · [Contributing](CONTRIBUTING.md)

Turn one **binary STL in millimetres** into an A3 mechanical drawing. This Rust workspace provides a command-line tool, a native dimension editor and a local MCP server. STL input works offline after the build. The Japanese labels, line styles and dimension rules are based on selected JIS conventions.

![Generated plate drawing with four counterbored through holes and baseline dimensions](docs/plate.png)

The example above is generated from a synthetic 88 × 56 × 12 mm plate. Its four bores are 6 mm in diameter, each with a 10 mm counterbore 3 mm deep. The [example settings](examples/plate.json) supply title-block text and a note. The software finds and dimensions the holes.

**Review every drawing.** The exported report always sets `standard_verified` to `false`. See the [standards notes](standards/README.md) for references and manual checks. This independent project has no official affiliation with vcad or a standards body.

## Make your first drawing

Use Rust 1.94.0 with Cargo, Git and a system linker. On macOS, install the Xcode command line tools. The project downloads versioned crates using `Cargo.lock`. There is no separate CAD checkout or system font setup for the CLI.

```sh
git clone https://github.com/kageyama-kotaro/vcad-jis.git
cd vcad-jis
cargo build --release --locked
./target/release/vcad-jis samples demo
./target/release/vcad-jis draw out --input demo/plate.stl --settings examples/plate.json
```

Open **out/drawing.pdf** and review **out/check.json**. Every output directory must be new. Try `shaft.stl`, `sleeve.stl`, `blind.stl` and `block.stl` in `demo`. For the full examples run `VCAD_JIS_BIN=target/release/vcad-jis scripts/examples.sh drawings` from a POSIX shell.

The first release ships source and sample drawings. [Build details and platform checks](CONTRIBUTING.md) cover the native editor and local packaging.

## Inspect, edit and reproduce

```sh
./target/release/vcad-jis inspect demo/shaft.stl
./target/release/vcad-jis edit out revised examples/move.json
./target/release/vcad-jis draw replay --input revised/input.sheet.json --settings revised/settings.json
cargo run --locked --release --features gui -- gui revised
```

On macOS, `scripts/build-macos.sh` also builds `target/dist/vcad-jis.app` for local use. The GUI is in Japanese. Select a dimension by its label, drag it or adjust its tolerance. Save to a new directory. An edit changes paper dimensions only. Check feature callouts and view scales again after a model change.

| Output | Use |
| --- | --- |
| `drawing.pdf` | A3 landscape. Print at 100%. A Japanese TrueType subset is embedded. |
| `editable.dxf` | DXF R2010 with native linear dimensions. Callouts and symbols are geometry and text. Install the [bundled font](assets/fonts/DraftSansJP-Regular.ttf) for DXF viewers that require it. |
| `outline.dxf` | Flattened graphic version of the drawing. |
| `features.json` and `holes.json` | Geometric evidence for automatically analysed parts, in the chosen drawing frame. |
| `settings.json`, `standard.json` and `check.json` | Effective settings, profile snapshot, SHA-256 of that snapshot, measurements and warnings. |
| `drawing.sheet.json` | Editable drawing state. Keep the output folder together. |

## Which parts work?

- **Stepped shafts and simple sleeves** — outside diameters, shoulder positions and axial sections for selected parts with a single through or blind bore.
- **Plates** — overall dimensions, through holes, selected two-stage counterbores and hole positions. Equal holes may share a callout. Other groups may use a coordinate table.
- **Other meshes** — external dimensions, visible and hidden edges and candidate keyways where supported. Check warnings for skipped or crowded dimensions.

The recogniser tries X, Y and Z. Use `--axis x`, `--axis y` or `--axis z` to override. Tilted bores, complex intersecting features, incomplete meshes, coarse polygons and assemblies need manual review. A mesh cannot specify the intended thread, tolerance, material or finish. STEP input is outside this release.

To change rules, validate a copy with `vcad-jis standard profile.json` and pass `--standard profile.json` to `draw`. To read the open part in a running vcad.app on a Mac, omit `--input`. Only this optional path uses the local desktop bridge.

## License

Project code is under [Apache-2.0](LICENSE). See [NOTICE](NOTICE), [third-party materials](THIRD_PARTY.md) and the font's [OFL-1.1](assets/fonts/OFL.txt).
