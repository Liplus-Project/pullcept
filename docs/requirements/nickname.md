# ニックネーム

## 目的

アカウントの元の名前とは別に、部屋で呼び合う短い呼称を持てるようにする。呼称を変えたら、走っている席も起動し直さずにその呼称で呼ばれ、宛先・札・画面の見出しが同じ一つの呼称で揃う。宛先の照合と、過去の投稿の宛先を変えないことは [宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md) R-5 が持つ。

## 要求

- **R-1 保存** — アカウントの窓の「ニックネーム」は任意の文字列で、作成・編集のときに保存する。前後の空白を除いて空になる値は保存せず、未設定（`nickname` が null）として扱う。
- **R-2 呼称の決め方** — 呼称はニックネーム（前後の空白を除く）であり、未設定・空・空白だけのときは名前（前後の空白を除く）を使う。名前は元の名前という表示の属性であり、ニックネームがあるとき宛先の別名にはしない。
- **R-3 どの経路も同じ呼称** — 人、`Claude Code` の席、`Codex CLI` の席（端末の方式と app-server 方式）、`CLI（汎用）` の席は、同じ関数で決めた同じ呼称で部屋に並ぶ。端末へ打つ札の `from` と受け手の `you` は呼称、`full_name` と `your_full_name` は元の名前である。
- **R-4 保存したら走っている席も変わる** — 保存に成功したら、すべてのトピックの今の接続のうち、そのアカウント id を持つものの呼称・元の名前・色を新しい設定に替え、各サイドカーへ今の呼称と元の名前（`identity`）を送り直す。接続の id と床の並び（入った順）は変えない。走っている席の以後の発言と、返事待ちの解除は新しい呼称で行う。
- **R-5 繋ぎ直しても設定が勝つ** — 席が部屋へ繋ぎ直したときも、起動の時に受け取った名前ではなく、保存済みの設定の呼称を使う。部屋に居ない行は、設定の呼称を表示する（[アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) R-6）。
- **R-6 ローカル MCP サーバの通知** — `mcp` のアカウントの通知は、投稿のたびにそのサーバのアカウントの呼称と元の名前を読んで話し手にする。通知は席を取らず、宛先の候補にも出ない（[宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md) R-4）。
- **R-7 呼称のほかは変えない** — ニックネームの保存は、キャラクター・CLI の設定・アカウントの環境変数の値を変えない。古い投稿・旧い設定・旧いログを書き換えない。

## 適用範囲

- すべての種別のアカウント（`admin`・`Claude Code`・`Codex CLI`・`CLI（汎用）`・`mcp`）。
- 宛先の照合と `@名前`、同じ呼称の参加者の扱いは [宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md) が持つ。行の上下段の表示は [アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) R-6 が持つ。

## 合格条件

- **R-1** — ニックネームを書いて保存し、窓を開き直すと同じ値があり、消して保存すると未設定に戻る。
- **R-2** — ニックネームが空白だけのアカウントは名前で呼ばれる。
- **R-3** — 呼称 `Luna`・名前 `Codex Luna` の席の発言の札は `from` が `Luna`、`full_name` が `Codex Luna` である。
- **R-4** — 走っている二つの席のニックネームを変えると、どちらも新しい呼称になり、入った順と接続のアカウントは変わらない。
- **R-5** — 繋ぎ直した席が、起動の時の古い名前ではなく保存済みの呼称で並ぶ。

## 確認方法

- **R-1** — `sidecar/test/frontend-lifecycle.test.mjs`「account form saves, reloads and clears optional nickname」。
- **R-2** — `mcp-config` の `optional_nickname_has_no_original_name_alias`。
- **R-3** — `terminal-input` の `full_name_is_metadata_and_nickname_is_address`。`sidecar/test/nickname-ui.test.mjs`「conversation headers show the posting nickname in history and new messages」。
- **R-4** — `room-floor` の `live_edit_clear_and_reconnect_keep_account_and_floor_position`。`sidecar/test/nickname-ui.test.mjs`「awaiting replies follows addressing nickname and drops renamed/disconnected call-names」。サイドカーへの `identity` の送り直しは `src-tauri` の `claude_requirements_tests::a_saved_nickname_reaches_the_live_seat_and_changes_nothing_it_said_before`。
- **R-5** — `room-floor` の `live_edit_clear_and_reconnect_keep_account_and_floor_position`（繋ぎ直した接続の呼称）。
- **R-6** — `src-tauri` の `app_mcp::requirements_tests::each_notice_is_said_under_the_accounts_nickname_of_that_moment`。
- **R-7** — `src-tauri` の `claude_requirements_tests::a_saved_nickname_reaches_the_live_seat_and_changes_nothing_it_said_before`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 呼称の決め方（`address_name`）
- [crates/room-floor/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/room-floor/src/lib.rs) — 接続の呼称の付け替え（`Seat::rename`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 保存後の全トピックの更新（`refresh_accounts`）と `identity` の送り直し
- [src-tauri/src/config.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config.rs) — 通知の話し手（`mcp_speaker`）
- [crates/terminal-input/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/terminal-input/src/lib.rs) — 札の `from`・`full_name` と受け手の `you`
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 「ニックネーム」の欄
