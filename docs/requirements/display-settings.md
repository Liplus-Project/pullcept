# 設定メニューと表示の寸法

## 目的

画面全体の見え方を一か所で変えられるようにする。会話の文字・端末の文字・それ以外の画面（UI）の三つの大きさを、互いに巻き込まずに変えられるようにする。

## 要求

- **R-1 設定メニュー** — タイトルバーの「設定」が同じ webview の中のダイアログを開き、左に項目、右にその中身を置く。項目は「表示」である。値は変えた時点で効き、ダイアログは「閉じる」だけを持つ。
- **R-2 三つの軸を一つの面に** — 「表示」は会話の文字サイズ、端末の文字サイズ、UI の大きさを並べる。三つは独立した軸で、互いに相対で乗らない。画面上でこれらを変える操作はここだけである（会話の文字サイズの `Ctrl` + `=` / `-` / `0` は残し、変えた値はピッカーにも出る）。
- **R-3 UI の大きさの範囲** — UI の大きさは、会話面の本文（発言者名・時刻・行の最大幅を含む）・入力欄の本文・端末の文字を除く画面（参加者パネル、トピックの一覧、タイトルバー、入力欄の操作と宛先の候補、状態行、端末面のヘッダ、ダイアログ）の寸法である。webview 自身のズームは使わない。
- **R-4 段** — UI の大きさは `80%`・`90%`・`100%`・`110%`・`120%`・`130%`・`140%`・`150%` の段から選び、既定に対する百分率で示す。既定は `100%`（ブラウザ既定の `16px`）である。
- **R-5 保持** — UI の大きさは `localStorage` の `pullcept.ui-scale` に持つ。段に無い値が保存されていれば既定に戻す。
- **R-6 端末の枠の追随** — UI の大きさで端末の枠の寸法が変わったら、端末の桁数と行数を合わせ直し、見えている端末のセッションへ伝える。

## 適用範囲

- アプリの画面全体。ローカル MCP サーバの設定は各 `mcp` アカウントの窓にある（[ローカル MCP サーバ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/local-mcp-servers.md)）。
- 左右の面も UI の大きさに従うため、大きくすると会話面の幅が減る。狭い窓では面を畳んで受ける。面の幅だけを UI の大きさから外すことはしない。

## 合格条件

- **R-1** — 値を変えると、閉じる前に画面に反映される。
- **R-2** — UI の大きさを変えても、会話の文字と端末の文字の実寸が変わらない。会話の文字サイズを変えても UI と端末は変わらない。
- **R-3** — `150%` にするとパネルとダイアログの文字が大きくなり、会話面の本文は変わらない。
- **R-4** — 選択肢が八つの段で、`80%` と `150%` が両端である。
- **R-5** — 再起動の後も選んだ段が残る。`pullcept.ui-scale` に `2` を書いておくと `100%` で開く。
- **R-6** — UI の大きさを上げると端末の枠が縮み、端末の桁数がそれに合う。

## 確認方法

- **R-1** — `tests/display-terminal.browser.test.mjs`「display-settings R-1: …」。
- **R-2** — `sidecar/test/frontend-lifecycle.test.mjs`「display initialization restores fonts before wiring changes without writing defaults」（起動時に保存値を戻すこと）。軸の独立は `tests/display-terminal.browser.test.mjs`「display-settings R-2: …」。
- **R-3** — `tests/display-terminal.browser.test.mjs`「display-settings R-3: …」。
- **R-4** — `tests/display-terminal.browser.test.mjs`「display-settings R-4: …」。
- **R-5** — `sidecar/test/frontend-lifecycle.test.mjs`「display initialization restores fonts before wiring changes without writing defaults」。段に無い値の扱いは `tests/display-terminal.browser.test.mjs`「display-settings R-5: …」。
- **R-6** — `tests/display-terminal.browser.test.mjs`「display-settings R-6: …」。

## 実現

- [src/display-settings.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/display-settings.ts) — 三つの軸、段、保持
- [src/styles/base.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/base.css)・[src/styles/room.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/room.css) — `:root` の倍率と会話面の割り戻し（`--ui-scale`・`--room-font-size`）
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html)・[src/main.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/main.ts) — 「設定」の入口とダイアログ
