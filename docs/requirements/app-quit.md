# アプリの終了

## 目的

アプリを閉じたときに、走っている CLI が孤児として残らないようにする。一度のクリックで走っているセッションを全部終わらせてしまう前に、人が承知できるようにする。

## 要求

- **R-1 閉じればセッションも終わる** — アプリを閉じると、走っているセッションもすべて終わる。「アプリは閉じるが CLI は残す」使い方は持たない。
- **R-2 落とす前に確認** — 走っているセッションがあれば、閉じる前に確認のダイアログを出す。webview の中の `<dialog>` で出し、焦点は「取消」、Escape は取消と同じ答えである。`window.confirm` は使わない。
- **R-3 セッションの終了とは別の問い** — このダイアログはセッションの終了のダイアログとは別の要素で、文言も「アプリの終了」として問う。「閉じないがセッションだけ落とす」答えは置かない。
- **R-4 走っていなければ問わない** — 走っているセッションが無ければ確認を出さずにそのまま閉じる。走っているかどうかはアプリの席の台帳へ問い、画面の写しでは決めない。起動が飛んでいる最中の席も数に入れる。
- **R-5 取消は閉じる操作の取り消し** — 「取消」ではアプリは閉じず、セッションも落ちない。
- **R-6 一括の終了** — 終了はアプリ側で PTY の一覧そのものを一度に掃き、画面の一覧の写しに載っていないセッションも残さない。席の解放は別に行わない。
- **R-7 失敗しても閉じる** — 一括の終了で止められなかったセッションは `[pty] kill of <id> failed` としてログに出し、閉じるのは止めない。止められなかったと数えるのは、止めた後もプロセスが生きている場合だけで、既に終わっていたものは数えない。そのセッションの ConPTY は、インスタンスを捨てることで閉じる。一つの席を止める操作（`kill_pty`）は失敗を呼び手へ返す。
- **R-8 どの閉じ方も同じ問いを通る** — タイトルバーの閉じる・Alt+F4・OS の閉じるは、どれも `CloseRequested` を通って同じ確認を出す。閉じるを完了させる webview 側の `destroy` と、タイトルバーの閉じるが呼ぶ `close` には、`src-tauri/capabilities/default.json` の `core:window:allow-destroy`・`core:window:allow-close` の権限を持たせる。閉じる操作の差し止めは webview の購読だけで行い、Rust 側に配線を持たない。

## 適用範囲

- アプリの正常な終了。クラッシュで後始末が走らない場合と、前回の孤児を起動時に引き取ることは扱わない。

## 合格条件

- **R-1** — セッションを走らせたまま閉じて「終了」を選ぶと、CLI のプロセスが残らない。
- **R-2** — 確認のダイアログで Escape を押すと、アプリもセッションも残る。
- **R-4** — セッションが走っていなければ、閉じるで確認なしに閉じる。起動を押した直後に閉じると確認が出る。
- **R-8** — タイトルバーの閉じると Alt+F4 で同じ確認が出て、「終了」で実際に閉じる。

## 確認方法

- **R-1** — `tests/window-chrome.browser.test.mjs`「app-quit R-1, R-4, R-5: …」（「終了」で `kill_all_ptys` と `destroy` が呼ばれること）と R-6 のテスト。CLI のプロセスが実際に残らないことは CI では未（実機では 2026-08-26 に一度確かめた。[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)「終了の確認」）。
- **R-2**・**R-3** — `tests/window-chrome.browser.test.mjs`「app-quit R-2, R-3: …」。
- **R-4**・**R-5** — `tests/window-chrome.browser.test.mjs`「app-quit R-1, R-4, R-5: …」。
- **R-6** — `src-tauri` の `pty::quit_requirements_tests::the_sweep_ends_every_session_in_the_map_and_goes_on_past_a_failed_kill`。
- **R-7** — `src-tauri` の `pty::quit_requirements_tests::the_sweep_ends_every_session_in_the_map_and_goes_on_past_a_failed_kill`（止められなかった席も捨てられ、掃き続けること、ログの文言）、`pty::quit_requirements_tests::ending_one_session_returns_its_failure`。
- **R-8** — `tests/window-chrome.browser.test.mjs`「app-quit R-8: …」、`tests/window-chrome.browser.test.mjs`「titlebar R-5: …」、`sidecar/test/screen-static.test.mjs`「app-quit R-8: …」（権限と、Rust 側に差し止めの配線が無いこと）。Alt+F4 と OS の閉じるが同じ問いを通ることは未（実機の OS の窓）。

## 実現

- [src/screen/end-confirm.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/end-confirm.ts) — アプリの終了の確認
- [src/screen/titlebar.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/titlebar.ts) — 閉じるのボタン
- [src-tauri/src/pty.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/pty.rs) — 一括の終了（`kill_all`）
- [src-tauri/capabilities/default.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/capabilities/default.json) — 窓の権限
