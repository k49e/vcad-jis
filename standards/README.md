# Drafting profiles / 製図規格の管理

The [default profile](jis-2019.json) is a partial implementation for single parts on unbound A3 landscape sheets. It combines engineering reference values with editable layout choices. The label on a rule identifies its source, not a certification of the generated drawing. Verify the applicable edition, amendments and drawing requirements against the official [JISC catalogue](https://www.jisc.go.jp/).

| Reference | Implemented subset | Needs design review |
| --- | --- | --- |
| [JIS B 0001:2019](https://kikakurui.com/b0/B0001-2019-01.html) | Sheet checks, line weights, third-angle symbol and views, linear dimensions, grouping of holes, selected sections | View selection, ambiguous features, dimension completeness, conflicts |
| [JIS B 0401-2:2016](https://kikakurui.com/b0/B0401-2-2016-01.html) | H6, H7, h6 and h7 up to 120 mm when explicitly specified | Selecting a fit and checking the mating part |
| [JIS B 0002-1:1998](https://kikakurui.com/b0/B0002-1-1998-01.html) | Explicit metric internal thread notation with configured diameter and pitch pairs | Thread geometry and effective engagement |

These links point to unofficial references. The official text and amendments have not been fully cross-checked. A mesh provides no reliable evidence for selecting material, threads, fits or surface finish.

## Changing a profile

1. Copy the JSON. Set a distinct `id`, record the edition, provenance and review status under `references`, and keep `schema` at 1 for this format.
2. Set `layout.scales` in descending order. The first offset, pitch, label gap and perpendicular hatch spacing are in paper mm. Candidate scales and spacing are application defaults.
3. Define increasing `fit_bands_mm` with inclusive upper boundaries. Each `fit_offsets_um` row contains one signed [lower, upper] pair in integer micrometres per band. The resulting limits are in mm. The pairs in `thread_pitch_mm` are [nominal diameter, pitch] in mm.
4. Validate with `vcad-jis standard profile.json`. Then pass `--standard profile.json` to `draw`. Explicit drawing settings such as pen widths override corresponding profile defaults. Projection algorithms and graphic symbols live in the Rust layout crate.
5. Compare the output with a known drawing. The effective `standard.json` is saved alongside its SHA-256 in `check.json`. Check `warnings` and `manual` before use.

## 日本語

設定の一部にはソフト独自の既定値が含まれます。引用先は非公式の閲覧資料です。公式規格票や追補との最終照合は未完了です。規格名の選択や警告の有無だけで適合性は判断できません。

変更するときはJSONを複製し、版と参照元を更新します。尺度は大きい順、公差の寸法区分は上端を含む昇順です。公差の偏差は下限、上限の順に整数のμmで記入します。寸法線の位置、ハッチング間隔、ねじの呼び径とピッチはmmで指定します。設定は再ビルドせずに切り替えられます。投影方法や記号の形状を変える場合はRust側の実装も更新してください。

規格ファイルはコマンドの `--standard`、部品設定内の `standard`、内蔵値の順に優先します。出力済みの図面は保存時の設定で開きます。部品設定で線幅や文字高さを直接指定すると、その値を優先します。
