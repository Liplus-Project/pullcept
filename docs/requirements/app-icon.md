# アプリのアイコン

## 目的

タスクバー・窓・インストーラーで、Pullcept を一つの同じ絵で見分けられるようにする。絵は一枚の元から作り、色や形を変えるときに直す場所を一か所にする。

## 要求

- **R-1 一枚の元** — アイコンの絵は `src-tauri/app-icon.svg` の一枚が元である。透明の地に、青の吹き出しと、その中に並ぶ同じ大きさの白い三つの点を描く。吹き出しの青（`#1e9be8`）は SVG の根の `color` の一か所にあり、塗りと縁は `currentColor` で引く。画面の強調色（`--accent`）には追随しない。
- **R-2 各サイズは元から作る** — `src-tauri/icons/` の各サイズは `tauri icon` で SVG から直接作り、同じ名前で上書きする。`bundle.icon` が指す名前（`32x32.png`・`128x128.png`・`128x128@2x.png`・`icon.icns`・`icon.ico`）は変えない。PNG と `icon.ico` の各サイズは透明の地である。
- **R-3 タスクバーの大きいアイコン** — Windows では、窓を作った時点で、実行ファイルに埋め込まれた `icon.ico`（resource 32512）の標準サイズを読み、窓の大きいアイコン（`WM_SETICON` の `ICON_BIG`）として渡す。小さいアイコンは Tauri に任せる。ハンドルは共有のものとして読み（`LR_SHARED`）、アプリの側で破棄しない。窓や絵が取れなければ標準エラーに理由を出し、部屋の起動は続ける。

## 適用範囲

- 窓の左上（[タイトルバー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/titlebar.md) R-2）・タスクバー・Alt+Tab・インストーラーに出るアプリのアイコン。
- 窓の題は [タイトルバー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/titlebar.md) R-9 が持つ。

## 合格条件

- **R-1** — `src-tauri/app-icon.svg` の根の `color` だけを変えて作り直すと、吹き出しの色だけが変わる。
- **R-2** — `src-tauri/icons/` の PNG と `icon.ico` の角の画素が透明である。
- **R-3** — 窓の大きいアイコンが埋め込みの絵になり、小さいアイコンは変わらず、表示・最小化・非表示を繰り返しても有効なままである。

## 確認方法

- **R-1** — `sidecar/test/screen-static.test.mjs`「app-icon R-1: …」。
- **R-2** — `sidecar/test/screen-static.test.mjs`「app-icon R-2: …」（`bundle.icon` の名前と、PNG と `icon.ico` の各サイズの四隅が透明であること）。`tauri icon` で SVG から作り直したことは未（作り方の手順であり、出来上がったファイルからは区別できない）。
- **R-3** — CI の「Check native Windows large icon lifetime」（`scripts/window-icon-check`）。今の ICO を埋め込んだ別の exe で製品と同じ関数を呼び、表示・最小化・復帰・非表示・題の変更を 100 回繰り返した後と窓の破棄の後にも絵が有効なこと、小さいアイコンと前面の窓が変わらないことを見る。稼働中の Pullcept には触れない。resource のコンパイラーとリンカーの形をそろえるため、target を指定せずに走らせる。

## 実現

- [src-tauri/app-icon.svg](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/app-icon.svg) — 絵と色
- [src-tauri/icons/](https://github.com/Liplus-Project/pullcept/tree/main/src-tauri/icons) — 各サイズ
- [src-tauri/tauri.conf.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/tauri.conf.json) — `bundle.icon`
- [src-tauri/src/window_icon.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/window_icon.rs) — 大きいアイコンの設定
