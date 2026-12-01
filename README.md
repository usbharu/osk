# osk

GNOME Shell 51 の Wayland セッション向けに、Rust と GTK 4 で作った日本語オンスクリーンキーボードです。左側は JIS 106/109 をベースにしたローマ字配列、右側は IBus Mozc の変換候補です。GTK ウィンドウは XWayland を使い、GNOME Shell 拡張との通信は子プロセスのパイプを使います。

## ビルドとインストール

Fedora でビルド用パッケージを用意します。

```sh
sudo dnf install cargo rust gtk4-devel libX11-devel
```

リポジトリのルートで、Rust の実行ファイルを含む ZIP を作成してインストールします。

```sh
./pack.sh
gnome-extensions install --force ./osk@usbharu.local.shell-extension.zip
test -x "${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/osk@usbharu.local/osk"
```

必ず `./pack.sh` で作った ZIP を使ってください。`gnome-extensions pack extension` で直接作ると Rust の実行ファイルが含まれず、上部バーから起動できません。上の `test -x` が失敗する場合は、ZIP を作り直して上書きインストールしてください。

ログアウトして入り直し、拡張機能アプリで「osk」を有効にするか、端末で次を実行します。

```sh
gnome-extensions enable osk@usbharu.local
```

GNOME の設定で入力ソースに「日本語 (Mozc)」を追加してください。アクセシビリティの「スクリーンキーボード」はオフで使用できます。

## 使い方

1. 入力欄を選ぶと、GNOME の入力欄通知に応じてキーボードが自動表示されます。上部バーのキーボードアイコンでも開閉できます。
2. 日本語 (Mozc) を選択し、半角/全角でひらがな入力に切り替えます。Esc は左上、英数はホーム段、無変換・変換・かなは空白キーの前後にあります。
3. ローマ字を入力して空白キーを押します。右側の候補欄に、IBus が渡す候補、選択位置、未確定文字列、補助テキストが表示されます。候補を直接選ぶか、矢印と Enter を使います。
4. Esc と Delete の間にある取っ手をドラッグすると、キーボードを移動できます。少しはみ出した位置にも置けます。画面の端までドラッグして離すと閉じます。ボタンで閉じるには上部バーのアイコンか、キーボードの「閉じる」を押します。

開くときはポインターがあるモニターの画面下部に表示されます。キーボード全体の目安はモニター幅の 76%、高さの 27% です。自動表示したキーボードは入力欄から離れると閉じます。拡張が有効な間は GNOME 標準キーボードの表示を抑止します。無効化すると標準の表示動作に戻ります。

## 見た目を変える

標準テーマは GNOME のライト・ダーク設定に追従します。共通の GTK CSS は `keyboard/theme.css`、配色は `keyboard/light.css` と `keyboard/dark.css` にあります。配色、角丸、文字サイズ、候補の選択色は GTK CSS で変更できます。ビルドせずに試すには、同じファイルをユーザー設定へコピーします。

```sh
theme_dir="${XDG_CONFIG_HOME:-$HOME/.config}/osk"
mkdir -p "$theme_dir"
cp -n keyboard/theme.css "$theme_dir/theme.css"
```

以前のカスタム CSS に固定色がある場合、その色は標準テーマより優先されます。コピー先の `theme.css` を編集し、上部バーからキーボードを閉じて開き直してください。キーの並びと幅は `keyboard/src/layout.rs` で変更し、再ビルドします。

## 開発

Rust 側は `keyboard/src`、GNOME との連携は `bridge/extension.ts` にあります。連携処理を変更したら `npm install` と `npm run build` で `extension/extension.js` を生成します。通常の Rust ビルドには Node.js は不要です。配列のテストは `cargo test` で実行できます。起動に失敗した場合は `journalctl --user -b _COMM=gnome-shell` でエラーを確認できます。
