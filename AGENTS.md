# AGENTS.md

## 実装

- 対象は GNOME Shell 51 の Wayland セッションと IBus Mozc。キーボード本体と候補欄は Rust／GTK 4 で実装し、XWayland ウィンドウで入力先のフォーカスを維持する。Shell 拡張は表示制御と入力・候補の中継を担当する。
- JIS ローマ字配列は `keyboard/src/layout.rs`、GTK の表示と操作は `keyboard/src/main.rs`、テーマは `keyboard/*.css` を編集する。F1〜F12 は通常配列から外しておく。
- GNOME 連携は `bridge/extension.ts` を編集し、`npm run build` で追跡対象の `extension/extension.js` を再生成する。子プロセスとの JSON Lines の形式を変更したら Rust と TypeScript の両方を更新する。
- Shell の内部 API を変更するときは GNOME Shell 51 の実装を確認する。拡張を無効にしたときにシグナル接続と差し替えた処理が解除され、標準 OSK の動作が戻ることを確認する。

## 検証と配布

- Rust の変更には `cargo test --release --locked`、ブリッジの変更には `npm run check` と `npm run build` を使う。Node.js はブリッジの開発時に使う。
- インストール用 ZIP は `./pack.sh` で生成し、`unzip -t osk@usbharu.local.shell-extension.zip` で検証する。実行ファイル `osk`、`extension.js`、`metadata.json` が同梱される。セットアップ手順は [README.md](README.md) を参照する。
- 入力や表示を変更したら、変更に関係する操作を GNOME セッションで確認する。確認対象には入力欄のフォーカス、自動開閉、Mozc の変換と右側だけの候補表示がある。GNOME セッションを使えない場合は、実機で未確認の操作を報告する。

## コミット

- 検証を終えた、独立してレビューできる作業単位ごとにコミットする。ステージ前に差分を確認し、その作業に関係する変更だけを含める。
