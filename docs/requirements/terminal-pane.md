# 診断面

## 目的

起動した CLI をそのまま端末として映し、部屋が黙っているときにそれが正常な待機か機構の停止かを読めるようにする。人間が CLI のセキュリティ上の確認に答えられる経路を用意する。端末は表示器であり、部屋の発言の情報源ではない。

## 要求

- **R-1 別枠の窓** — 会話面ともアカウントの一覧とも別枠として、CLI の出力を表示する診断面を持つ。会話面に端末を置かない。CLI はフルスクリーンの TUI であるため、端末エミュレータ（xterm.js）で描く。アプリは端末の出力を解析せず、部屋のメッセージ経路にも関与させない。
- **R-2 開閉** — 既定は畳んだ状態である。ヘッダの `端末` ボタンが開き、面の `✕` が畳む（`aria-expanded` で状態を言う）。`✕` で畳んでもセッションは終わらず、端末もスクロールバックも残る。▶ で起動しても面は開閉しない。起動した端末は選択中になり、面が開いていれば焦点が移り、畳まれていれば移さない。アプリが起動を断ったときも開かない。起動した CLI が頼まれずに終了したとき（起動直後に落ちた場合を含む）は、表示中の端末なら自動で開く。画面の再読み込みの後に席から繋ぎ直したときは、再読み込みの前に面が開いていた場合だけ開く（開閉はこの窓の `sessionStorage` の `pullcept.diagnostics-open` に持つ）。
- **R-3 畳んだままでも正しい寸法で始まる** — 端末は起動の前に面の寸法で `fit` する。畳まれていれば同じ処理の中で面を一度だけ開いて測り、すぐ畳み直す（面が開いたようには見えない）。起動の後に窓の寸法が変わっていれば、面を開いた時点で測り直してセッションへ伝える。
- **R-4 端末は（トピック, アカウント）ごと** — 診断面の中に、稼働中の（トピック, アカウント）の数だけ端末が立ち、選ばれた一つだけが見え、残りは破棄せず隠す。隠れた端末にも出力は届き続ける。トピックを切り替えると端末・タブ・セッションの値がそのトピックのものに替わり、戻ればそのトピックで最後に見ていた端末が出る。一つの端末を複数のセッションで共有しない。
- **R-5 選ぶことと開くことは別** — アカウントの一覧の行や端末タブで端末を選んでも、畳まれた面は開かず、端末へ焦点も移さない。面が開いていれば、見えている端末がその端末へ切り替わり焦点が移る。人間・MCP の行を選んでいる間は、表に出ている端末の行には色を付けない。
- **R-6 窓の形** — 面は上端にヘッダを持つ角丸の枠であり、角丸（`8px`）は面が持つ。ヘッダは左端に名前「端末」、その後ろに開いている端末のタブ、右に面を畳む `✕` を置く。ヘッダに色を敷かず、窓全体の地は `--bg` である。枠と端末の間の余白は `0.15rem` である。xterm の `.xterm-viewport` は描画から外し、端末の下辺に帯やスクロールバーの矢印を出さない。
- **R-7 描き方** — すべての端末を同じ関数で WebGL の描画（`@xterm/addon-webgl`）で開き、ブロック要素と罫線をセル単位で塗る。ブロック要素の四角は四辺を整数ピクセルへ丸めてから塗り（インストール時に当てるパッチ）、マス目の線を出さない。WebGL が使えない環境と、コンテキストを失ったときは DOM の描画へ戻り、端末は空にならない。
- **R-8 色とカーソル** — 端末のテーマは背景に `--bg`、文字に `--fg`、カーソルに `--fg`、カーソルの下の文字に `--bg` を渡す。カーソルの形は設定メニューの「表示」の「端末のカーソル」で四角（`block`、既定）・縦線（`bar`）・下線（`underline`）から選び、`localStorage`（`pullcept.terminal-cursor-style`）に持ち、知らない値は既定に戻す。変えると開いている端末すべてにすぐ効き、桁数と行数は変わらない。
- **R-9 文字の大きさ** — 端末の文字サイズは端末自身の軸であり、会話面と UI 全体の軸に相対で乗らない。設定メニューの「表示」のピッカーで、`9`・`10`・`11`・`12`・`13`・`14`・`16`・`18`・`20`・`24`px の段から選び（既定 `13px`、表示は `px`）、`localStorage`（`pullcept.terminal-font-size`）に持つ。段に無い値は既定に戻す。変えるたびに `fit` を呼び、セッションへ新しい桁数と行数を伝える。隠れている端末は次に表示されたときに測り直す。画面上のすべての端末が同じ寸法で出る。
- **R-10 入力路** — キー入力とペーストは今見えている端末のセッションへ送り、ウィンドウのリサイズも見えている端末のセッションへだけ伝える。信頼確認や権限確認にアプリが自動で答えることはしない。
- **R-11 終了は確認を挟む** — セッションの終了（行の ■、メニューの「終了」）は確認のダイアログを開き、答えるまで何も終わらない。ダイアログは webview の中の `<dialog>` で、「取消」と「終了」の二つの答えを持ち、焦点は「取消」、Escape は取消である。`window.confirm` は使わない。アカウントの削除も同じ形で問う。
- **R-12 終了した端末はタブが閉じられるまで残る** — 終了した端末のタブには `✕` が付き、押すまで出力が残る。走っているセッションのタブには `✕` を出さない。同じアカウントを再起動すると、前回の端末が新しい端末に置き換わる。起動に失敗した端末は破棄する。
- **R-13 頼んだ終了と頼んでいない終了を分ける** — アプリが自分で止めた終了（行の終了、トピックの削除、アプリの終了）は、状況行を「◯◯ を終了しました。」だけにし、エラーにせず、面を開きも閉じもせず、セッションの値も `終了` だけを出す。頼んでいない終了（CLI が自分で終わった、落ちた）は終了コードを添えたエラーの文面を出し、表示中の端末なら面を開く。印は止めた側が付け、終了の事象（`pty-exit-{id}` の `{ code, requested }`）が運ぶ。
- **R-14 終わりは子の終了で見る** — セッションの終わりは出力の終わりではなく子プロセスの終了で見る。終了の事象は、受け取った出力をすべて渡し終えてから出す。一覧への登録は終了の待ち受けを立てる前に済ませる。

## 適用範囲

- 診断面と、その中の端末。セッションの値は [セッションの値と使用率](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-facts.md)、アプリの終了は [アプリの終了](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-quit.md) が持つ。
- 端末の出力から部屋へ読むものは無い（[発言の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md) R-9）。
- 画面の再読み込みの後に席から繋ぎ直した端末に戻るのは、出力・入力・終了だけである。それまでのスクロールバックは消えた端末にだけあり、戻らない。
- 終了した端末は、タブを閉じるまで出力をメモリに持つ（R-12）。閉じずに置いたタブの分だけ、メモリを使い続ける。

## 合格条件

- **R-2** — ▶ で起動しても畳んだ面は開かない。CLI が自分で落ちると面が開く。`✕` で畳んでもセッションは走り続ける。
- **R-3** — 畳んだまま起動したセッションの TUI が、面を開いたときに正しい桁数で描かれている。
- **R-4** — 同じアカウントを二つのトピックで動かし、トピックを切り替えると端末が切り替わる。
- **R-6** — 窓の高さを変えても端末の下辺に黒い帯やスクロールバーの矢印が出ない。
- **R-7** — Claude Code の起動時のマスコットにマス目の線が入らない。
- **R-8** — ライトテーマで端末のカーソルが見える。カーソルの形を変えると開いている端末にすぐ効く。
- **R-9** — 端末の文字サイズを変えると CLI の桁数が変わる。
- **R-11** — ■ を押してから Escape を押すと、セッションは止まらない。
- **R-13** — 行の終了で止めたセッションの状況行にエラーが出ず、面も開かない。

## 確認方法

- **R-1** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-1: …」。
- **R-2** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-2: …」（三つ: 既定で畳むことと開閉、頼まない終了で開くこと、再読み込みの後）。
- **R-3** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-3: …」。
- **R-4** — `sidecar/test/frontend-lifecycle.test.mjs`「sessions subscribe in order, keep topics separate, and release listeners/timers/emulator on discard」。
- **R-5** — `tests/participant-details.browser.test.mjs`「participant details use actual index, styles and row controller without starting terminals」（行の選択で畳んだ面が開かないこと）。
- **R-6** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-6: …」。
- **R-7** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-7: …」（二つ: WebGL が始まらないときの DOM の描画、WebGL で開きコンテキストを失うと DOM へ戻ること。WebGL の無い環境では後者を skip する）。ブロック要素の丸めは `sidecar/test/screen-static.test.mjs`「terminal-pane R-7: …」（インストール時のパッチが当たり、隣り合う四角が整数ピクセルで接すること）。実際のマスコットの見え方は CI では未（実機では 2026-10-05 に線が消えたことを確かめた。[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)「診断面」）。
- **R-8** — `sidecar/test/frontend-lifecycle.test.mjs`「an unknown stored cursor shape falls back to the block default」。カーソルの色と端末の地と文字は `tests/display-terminal.browser.test.mjs`「terminal-pane R-8: …」。
- **R-9** — `sidecar/test/frontend-lifecycle.test.mjs`「display initialization restores fonts before wiring changes without writing defaults」。
- **R-10** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-10: …」。
- **R-11** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-11: …」。
- **R-12** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-12: …」。
- **R-13** — `tests/display-terminal.browser.test.mjs`「terminal-pane R-13: …」。
- **R-14** — `portable-pty-patch` の `conpty_exit` のテスト（子が自分で終わっても出力は終わらず、master を捨てると終わること。別のスレッドが待っている子を複製した killer で止めると、待ちが返ること）。

## 実現

- [src/session-controller.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/session-controller.ts) — 端末の生成、テーマ、文字サイズとカーソル、終了の扱い
- [src/screen/diagnostics.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/diagnostics.ts)・[src/screen/end-confirm.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/end-confirm.ts) — 面の開閉、タブ、終了の確認
- [src/styles/diagnostics.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/diagnostics.css)・[src/styles/terminal.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/terminal.css)・[src/styles/terminal-header.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/terminal-header.css) — 窓の形
- [src-tauri/src/pty.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/pty.rs) — PTY、子の終了の待ち受け、終了の事象
- [scripts/patch-xterm-webgl.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/patch-xterm-webgl.mjs) — ブロック要素のパッチ
