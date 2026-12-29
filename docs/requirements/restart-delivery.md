# 再起動の後の受け渡しと最初の挨拶

## 目的

席を部屋から再起動したとき、止まっている間と立ち上がりの途中に言われたことを、立ち上がった席へ取りこぼさずに順に渡す。アプリを起動してから最初に立った席には、部屋に入ったことを部屋へひとこと知らせてもらう。

## 要求

- **R-1 非公開の入力** — アプリは、部屋の発言ではない入力を一つの席にだけ渡せる。入力の一行目は部屋の札と同じ形で、`role` は `app`、`from` は `Pullcept（自動通知）` であり、`message_id` の代わりに `delivery_id` を持つ。この入力は床にもログにも会話面にも載らず、`last_seen` には使えない。`delivery_id` は、アプリが席の `UserPromptSubmit` と突き合わせるためだけに読む。
- **R-2 再起動の間は溜める** — 部屋からの再起動（[AI からのセッション操作](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-control.md) R-4）では、対象の席を止める直前から、その部屋で受理された発言を、対象の席の分だけ床の順に溜める。対象の席自身の発言は溜めない。再起動の成功の知らせも、対象の席が同じ部屋に居れば同じ列に入る。ほかの席と画面へは今までどおりすぐに届ける。
- **R-3 溜める上限** — 溜めるのは 64 件、合わせて 256 KiB までである。一度でも上限を超えたら、それより後の発言は溜めない（間を飛ばして後の発言だけを渡さない）。渡さなかった発言は部屋の履歴に在る。
- **R-4 渡し始める時** — 新しい起動が部屋に認証済みで繋がり、かつ立ち上がりの合図から 1 秒経ってから渡し始める。合図は、`Claude Code` ではその起動の最初のステータスラインの報告、app-server 方式の `Codex CLI` では待ち始めである。15 秒待っても揃わないとき、その起動が今の席でなくなったときは渡さない。
- **R-5 一件ずつ渡す** — 溜めた発言は一件ずつ渡し、その発言で始まったターンが終わってから次を渡す。
  - `Claude Code`：端末へ打つ。打ちかけの保留と許可待ちの預かり（[発言の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md) R-7・R-8）を通る。渡した発言の id を持つ `UserPromptSubmit` と、その後の `Stop` を同じ起動から受け取り、`Stop` から 1.5 秒経ち、席の hook が仕事も待ちも言っていなければ、ターンが終わったとする。
  - app-server 方式の `Codex CLI`：端末へは打たず、アプリが席の会話に持つ接続から、札付きの本文をそのまま利用者の入力とする `turn/start` を送る。送るのは会話が待機中の間だけで、人が端末で始めたターンの最中には送らず、終わるまで持つ。`turn/start` の答えが名指したターンの `turn/completed` を受けたら、ターンが終わったとする。
- **R-6 諦める時** — 渡し始めてから 60 秒で渡し終わらないとき、部屋への接続が切れたとき、端末が替わったとき、`turn/start` が断られたとき、app-server との接続が切れたときは、残りを渡さず履歴に残す。送信キーの打ち直しはしない。渡し終えるか諦めた後の発言は、今までどおり届く。
- **R-7 最初の挨拶** — アプリを起動してから、あるアカウントの席が初めて立ったとき、それが画面からの起動で、`Claude Code` か app-server 方式の `Codex CLI` なら、部屋のみんなへのひとことの挨拶を R-1 の非公開の入力で一度だけ頼む。頼みには今の現地時刻を札の `at` で添え、人の名前や、誰が居るかは書かない。渡す条件は R-4 と同じで、揃わなければ頼まない。繋ぎ直し・席の再起動・別のトピックでの起動では繰り返さない。

## 適用範囲

- R-2〜R-6 は、部屋の道具で再起動した `Claude Code` の席と app-server 方式の `Codex CLI` の席。hook 方式の `Codex CLI` と `CLI（汎用）` の席は溜めず、発言は今までどおり端末へ打つ。
- ステータスラインの報告は起動の途中経過であり、入力欄が受け付けられることは保証しない。
- 人が画面で止めて起動し直した席、停止だけの操作では溜めない。
- 最初に立ったのが AI からの操作による起動や、挨拶の対象でない種別・方式なら、そのアカウントの挨拶は、アプリを起動し直すまで頼まない。
- 非公開の入力は [ハートビート](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/heartbeat.md) も使う。席が `role` `app` の入力をどう読むかは [部屋の作法と署名](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md) R-4 が持つ。

## 合格条件

- **R-1** — 非公開の入力の札に `message_id` が無く、部屋のログにも会話面にも出ない。
- **R-2** — 再起動の間に言われた二件と成功の知らせが、立ち上がった席に床の順で一度ずつ届く。ほかの席にはすぐ届く。
- **R-3** — 70 件言われたときは最初の 64 件だけが渡る。大きすぎる一件の後に小さい一件が来ても、後の一件だけが渡ることはない。
- **R-4** — 合図から 1 秒経つまで渡らない。15 秒で揃わない起動と、替わった起動には渡らない。
- **R-5** — 前の発言のターンが終わるまで、次の発言は渡らない。
- **R-6** — 諦めた後に、残りが遅れて届くことはない。
- **R-7** — 画面から最初に起動した席だけに頼みが一度届き、同じアカウントの二度目の起動では届かない。

## 確認方法

- **R-1** — `terminal-input` の `private_app_input_has_a_delivery_id_and_no_room_watermark`。席の作法の一行は `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。ログと会話面に出ないことは未。
- **R-2** — 未（再起動を通す操作で、CI では CLI の席を起動しない）。溜めた順に出ることは R-3 のテスト。
- **R-3** — `mcp-config` の `restart_intake_keeps_floor_order_and_leaves_overflow_in_history`。
- **R-4** — `mcp-config` の `restart_notice_waits_for_statusline_and_grace`、`restart_notice_stays_in_history_after_expiry_or_relaunch`。部屋への接続を待つことは未。
- **R-5** — `mcp-config` の `replay_requires_the_matching_submit_stop_and_grace`（`Claude Code`）、`codex::prompt_turn` の `a_prompt_is_sent_only_while_idle_and_frees_the_line_when_its_turn_ends`、`an_end_heard_before_the_answer_still_frees_the_line`（`Codex CLI`）。
- **R-6** — `codex::prompt_turn` の `a_refusal_or_a_lost_connection_fails_the_line`。60 秒の上限と残りを履歴に残すことは未。
- **R-7** — `mcp-config` の `a_welcome_is_reserved_only_on_an_accounts_first_eligible_activation`。頼みが席に届くことは未（実機）。

## 実現

- [src-tauri/src/session_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session_control.rs) — 待ちと受け渡し（`await_startup`・`replay_restart_intake`・`deliver_private`）、最初の挨拶（`seat_activated`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 床の判定と同じロックの中で溜める（`begin_restart`・`next_restart_post`・`cancel_restart`）
- [crates/mcp-config/src/prompt_hold.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/prompt_hold.rs) — 溜める上限（`RestartIntake`）、ターンの終わりの照合（`TurnReceipt`）
- [crates/mcp-config/src/session_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/session_control.rs) — 渡し始める時の判定（`startup_delivery`）、挨拶の一度だけ（`StartupWelcomes`）
- [crates/mcp-config/src/codex/prompt_turn.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/prompt_turn.rs)・[src-tauri/src/codex_app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_app_server.rs) — `Codex CLI` の席の `turn/start`
- [crates/terminal-input/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/terminal-input/src/lib.rs) — 非公開の入力の札（`private_app_prompt`・`prompt_delivery_id`）
