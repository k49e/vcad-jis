# Local MCP tools / AIからの利用

Build the CLI and replace both absolute paths below. Create a dedicated project folder, put one binary STL in it and start the server through your MCP client. It communicates using newline-delimited JSON-RPC on stdio, with protocol version 2025-06-18. No HTTP listener is started. See the [MCP tools specification](https://modelcontextprotocol.io/specification/2025-06-18/server/tools).

```json
{
  "mcpServers": {
    "vcad-jis": {
      "command": "/absolute/path/to/target/release/vcad-jis",
      "args": ["mcp", "/absolute/path/to/project"]
    }
  }
}
```

Use an existing, trusted, dedicated folder. Give the client access only to files you intend to share with it. Requests use project-relative paths. Parent traversal, symlinks and existing output directories are rejected. This path check is not an OS sandbox. The server expects at most 1 MiB per request.

| Tool | Example arguments |
| --- | --- |
| `inspect_part` | `{"input":"shaft.stl"}` |
| `draw_part` | `{"input":"shaft.stl","output":"drawing","settings":{"title":"段付き軸","axis":"x"}}` |
| `check_drawing` | `{"drawing":"drawing"}` |
| `edit_dimensions` | `{"drawing":"drawing","output":"revised","changes":[{"op":"move","index":0,"offset":1,"shift":2}]}` |
| `get_standard` | `{}` returns the default profile. Supply a full `standard` object for validation. |

Read `check_drawing` before editing. It returns the saved report and paper dimensions. Indices are zero-based. A move adds `offset` perpendicular to a dimension line and `shift` along it, in paper mm. Other actions are `remove` with an index, `add` with a dimension, and `set` with both. The server can write a new drawing directory. It does not modify a running CAD document.

## 日本語

上記の実行ファイルと作業先の2つのパスを、利用環境の絶対パスに変更してください。作業先は、AIから参照してよいファイルだけを入れた専用フォルダにします。各ツールにはそのフォルダからの相対パスを渡します。

形状を調べ、図面を作り、警告を読み、必要な寸法だけを別版で直す順に操作します。寸法番号は0から始まります。移動量は紙上のmmです。`check_drawing` は保存時点の検査結果を返します。規格への適合を証明する機能ではありません。
