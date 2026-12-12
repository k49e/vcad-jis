# vcad-jis

[English](README.md) · [リリース](https://github.com/kageyama-kotaro/vcad-jis/releases) · [規格の設定](standards/README.md) · [MCP](docs/mcp.md) · [開発手順](CONTRIBUTING.md)

mm単位のバイナリSTLから、第三角法のA3横図面を作るRust製ツールです。CLI、寸法編集画面、AIから呼び出せるMCPサーバーを備えています。ビルド後はSTLだけでオフラインでも製図できます。

![4か所のざぐり穴を認識して製図したプレート](docs/plate.png)

この例は88×56 mm、厚さ12 mmの板です。直径6 mmの通し穴4個と、直径10 mm、深さ3 mmのざぐりを認識して寸法を記入しました。[設定ファイル](examples/plate.json)で指定したのは表題欄と備考です。

**JISの一部に沿った製図支援ツールです。** 公式規格票や追補との照合は未完了です。すべての出力に `standard_verified: false` と確認事項を残します。[規格と適用範囲](standards/README.md)を参照し、加工や提出の前に寸法の過不足を確認してください。vcadや規格団体とは独立したプロジェクトです。

## 最初の図面を作る

Git、Rust 1.94.0、Cargo、リンカーを用意します。MacではXcode Command Line Toolsを使います。初回ビルドで依存ライブラリを取得します。vcad本体や日本語フォントの事前インストールは不要です。

```sh
git clone https://github.com/kageyama-kotaro/vcad-jis.git
cd vcad-jis
cargo build --release --locked
./target/release/vcad-jis samples demo
./target/release/vcad-jis draw out --input demo/plate.stl --settings examples/plate.json
```

`out/drawing.pdf` と `out/check.json` を開いてください。出力先は毎回新しいフォルダ名を指定します。`demo` 内の `shaft.stl`（段付き軸）、`sleeve.stl`（つば付きブッシュ）、`blind.stl`（止まり穴付き丸棒）、`block.stl`（角材）も試せます。

## 編集画面を使う

```sh
cargo run --release --locked --features gui -- gui out
```

Macでは `scripts/build-macos.sh` で `target/dist/vcad-jis.app` を作れます。v0.3.0の配布物はソースと製図例です。ほかの環境は[ビルド手順](CONTRIBUTING.md)を参照してください。

1. 新規作図では「自動製図」を選び、「表題・軸」で品名や図番を入力します。「STL から製図」でファイルと保存先を選びます。Macで開いている単一部品は「vcad から製図」でも読み込めます。
2. 数字をドラッグして寸法線や文字を動かします。寸法を選択して参考寸法、はめあい、上下偏差、ねじなどを指定できます。
3. 「＋ 寸法を追加」で向きと尺度を確認し、始点、終点、寸法線の位置をクリックします。Escで中止できます。
4. 「別版を保存」で元の図面を残して保存します。紙上の編集は元の3D形状や引出線には連動しません。図面を開き直すときはフォルダごと指定します。

## 出力と設定

- `drawing.pdf` はA3横、印刷は100%です。`editable.dxf` は直線寸法を編集できるR2010形式です。引出線と記号は線や文字で表します。DXFの日本語が欠ける場合は[同梱フォント](assets/fonts/DraftSansJP-Regular.ttf)をインストールしてください。`outline.dxf` は寸法を図形に展開します。
- 自動製図では `features.json` と `holes.json` に形状の根拠を残します。`check.json` に警告と寸法、`standard.json` に適用した規格を保存します。規格を変更するときは「規格を選ぶ」か `--standard` を使います。
- `inspect` で円筒面と溝の候補を確認できます。X、Y、Zから投影軸を自動選択します。向きが違うときは `--axis x` などで上書きします。斜め穴、複雑な溝、粗い曲面、開いたメッシュなどは手動で確認します。
- 単一部品向けです。組立品やSTEPの直接入力は対象外です。材質、公差、表面性状、ねじの選択は設計者が行います。

コードは [Apache-2.0](LICENSE)、同梱フォントは [OFL-1.1](assets/fonts/OFL.txt) です。[第三者の著作物](THIRD_PARTY.md)と[権利表記](NOTICE)も参照してください。
