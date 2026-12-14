# 席の利用上限

## 目的

席の AI が自分の利用上限とコンテキストの使用率を読めるようにし、上限の前に作業を区切る・途中まで push する・部屋に引き継ぎを頼む、を自分で判断できるようにする。

## 要求

- **R-1 `my_usage`** — 席は部屋の道具 `my_usage` で、自分の 5 時間の枠と週の枠の使用率とリセット時刻、それをアプリが受け取った時刻、コンテキストの使用率とその受け取った時刻を読む。道具の説明は、この値の使いみちと、自分の分だけであること、値は席が動いたときにしか届かず古くなりうることを述べる。
- **R-2 新しく測らない** — 値はアプリが参加者パネルのために既に受け取っているもの（Claude Code の席はステータスラインの報告、Codex の席は rollout の値と、止まっている間は app-server の答え）である。アプリは席（トピック, アカウント）ごとに最後に受け取った値を一つ持つ。
- **R-3 自分の分だけ** — 返すのは呼んだ席自身の分だけである。要求はどの席かを名指さず、部屋はその接続の部屋と、名乗ったアカウントで引く。アカウントを持たない接続には「この接続にはアカウントが無い」と `error` で返す。
- **R-4 無いものは無いと言う** — 値の無い窓は `not reported` と書き、0% と言わない。まだ何も届いていない席には `No usage figures received for this seat yet.` と返す。これは失敗ではない。
- **R-5 受け取った時刻** — 受け取った時刻は、新しく受け取るたびに進み（値が前と同じでも）、画面へ同じ値を送り直すときは進めない。時刻は部屋の札と同じく現地時刻と UTC からの差で書き、何分前かを添える。
- **R-6 寿命** — 枠の値はセッションが終わっても残し、トピックを消すと捨てる。同じ席を起動し直すと、自分の値が届くまで前の値を受け取った時刻つきで返す。コンテキストの値は新しい起動で捨て、前のセッションの値を引き継がない。
- **R-7 投稿の結果に添える** — `say_to_room` の結果には、配達の判定の後に、自分の今の呼び名、今の時刻（秒まで）、`my_usage` と同じ形の利用量を添える。利用量の読み出しは最大 1.5 秒待ち、読めなければ `Usage unavailable` と書いて 5h・週・context を `unknown` とする。添える内容は投稿の判定・`isError`・`last_seen`・下書きを変えない。
- **R-8 何も書かない** — `my_usage` と投稿の結果への追記は、床にもログにも触れず、発言もしない。Codex の席でも呼ぶたびの承認を求めない。

## 適用範囲

- このアプリが起動した、アカウントを持つ席（Claude Code・Codex CLI）。値を報告しない CLI の席には `not reported` が返る。
- 他の席の値は `status`（[参加者と状態の読み出し](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-status.md)）で読む。全員分を一度に返す形は持たない。

## 合格条件

- **R-1** — 値を受け取った席の `my_usage` が `5h: 85% used, resets <時刻>` の形の行を窓ごとに返し、受け取った時刻と何分前かを添える。
- **R-3** — 二つの席が値を持つとき、それぞれが自分の値だけを受け取る。アカウントの無い接続は理由のある `error` を受け取る。
- **R-4** — 週の値だけ報告した席では 5 時間の行が `not reported` になる。
- **R-5** — 同じ値を新しく受け取ると時刻が進み、画面への送り直しでは進まない。
- **R-6** — トピックを消すとその席の値が消える。新しい起動ではコンテキストが `not reported` に戻る。
- **R-7** — 利用量が 1.5 秒以内に読めないとき、投稿は配達済みとして返り、利用量だけが `unknown` になる。
- **R-8** — `my_usage` を呼んでもログに行が増えず、他の席の端末に何も打たれない。

## 確認方法

- **R-1** — `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」（`my_usage` の説明と答えの形、`request_id` での対応）。
- **R-2** — `src-tauri` の `claude_requirements_tests::a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one`（`Claude Code`）、`codex_limit::requirements_tests::changing_the_auth_timestamp_refreshes_panel_and_my_usage_without_stopping_a_running_seat`（`Codex CLI`）。
- **R-3** — `mcp-config` の `a_seat_reads_its_own_figures_and_no_other_seats`、`a_refusal_names_why`。
- **R-4** — `mcp-config` の `an_absent_window_is_left_out_not_zero`、`nothing_received_yet_carries_no_received_at`。
- **R-5** — `mcp-config` の `a_newer_report_replaces_the_seats_figures_whole`。送り直しで時刻を進めないことは `src-tauri` の `claude_requirements_tests::a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one`。
- **R-6** — `mcp-config` の `a_deleted_topic_takes_its_figures_with_it`、`context_is_seat_scoped_replaced_and_cleared_on_new_launch`。
- **R-7** — `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。
- **R-8** — `my_usage` が床にもログにも触れないことは `src-tauri` の `claude_requirements_tests::a_saved_nickname_reaches_the_live_seat_and_changes_nothing_it_said_before`、投稿を送らないことは `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。Codex の席の承認は `mcp-config` の `codex.rs` のテスト（`my_usage` の `approval_mode`）。

## 実現

- [crates/mcp-config/src/usage.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/usage.rs) — 席ごとの値の保持と引き方
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — `usage` フレームへの答え（`UsageBook`）
- [src-tauri/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/claude_limit.rs)・[src-tauri/src/codex_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_status.rs) — 値の受け取り
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `my_usage` と `say_to_room` の結果の整形
