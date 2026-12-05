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
- **R-7 失敗しても閉じる** — 一括の終了で止められなかったセッションは `[pty] kill of <id> failed` としてログに出し、閉じるのは止めない。そのセッションの ConPTY は、インスタンスを捨てることで閉じる。一つの席を止める操作（`kill_pty`）は失敗を呼び手へ返す。
- **R-8 どの閉じ方も同じ問いを通る** — タイトルバーの閉じる・Alt+F4・OS の閉じるは、どれも `CloseRequested` を通って同じ確認を出す。閉じるを完了させる webview 側の `destroy` と、タイトルバーの閉じるが呼ぶ `close` には、`src-tauri/capabilities/default.json` の `core:window:allow-destroy`・`core:window:allow-close` の権限を持たせる。閉じる操作の差し止めは webview の購読だけで行い、Rust 側に配線を持たない。

## 適用範囲

- アプリの正常な終了。クラッシュで後始末が走らない場合と、前回の孤児を起動時に引き取ることは扱わない。

## 合格条件

- **R-1** — セッションを走らせたまま閉じて「終了」を選ぶと、CLI のプロセスが残らない。
- **R-2** — 確認のダイアログで Escape を押すと、アプリもセッションも残る。
- **R-4** — セッションが走っていなければ、閉じるで確認なしに閉じる。起動を押した直後に閉じると確認が出る。
- **R-8** — タイトルバーの閉じると Alt+F4 で同じ確認が出て、「終了」で実際に閉じる。

## 確認方法

- **R-1**〜**R-8** — 未。

## 実現

- [src/screen/end-confirm.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/end-confirm.ts) — アプリの終了の確認
- [src/screen/titlebar.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/titlebar.ts) — 閉じるのボタン
- [src-tauri/src/pty.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/pty.rs) — 一括の終了（`kill_all`）
- [src-tauri/capabilities/default.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/capabilities/default.json) — 窓の権限
