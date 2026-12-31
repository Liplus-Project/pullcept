# AI からのセッション操作

## 目的

部屋の AI の席が、人の画面を介さずに、自分や他の席の起動・停止・再起動を頼めるようにする。頼みは一度だけ実行され、通信が切れても結果をたどれ、誰が誰に何をしたかが部屋に残る。

## 要求

- **R-1 頼める席** — 頼めるのは、部屋のトークンでの接続に加え、アプリが起動ごとに渡した操作 capability を WebSocket の handshake で照合できた、現在の起動の席だけである。`hello` で名乗るアカウントやトピックだけでは権限も依頼者も認めない。外部のクライアントの接続・アカウントの無い接続・終了した起動の接続からは受け付けない。capability の値は MCP の登録・argv・一覧・ログに載せない。
- **R-2 対象** — 対象は設定済みのアカウントと開いているトピックの組である。人（`admin`）とローカル MCP サーバのアカウントは対象にできない。呼び出しごとの人の確認は挟まず、画面からの起動・停止は今までどおり使える。
- **R-3 道具** — `list_account_sessions` は設定済みの `account_id`、開いている `topic_id`、今の `pty_id` を返し、コマンドや環境変数は返さない。`control_account_session` は依頼者が決めた一意の `operation_id` と対象を受ける。起動は `action: "start"` と `mode: "fresh"` か `"resume"` を明示し、停止 `"stop"` と再起動 `"restart"` は今の `expected_pty_id` を渡して `mode` を渡さない。`account_session_status` は `operation_id` で結果を照会し、新しい席や別の参加者も照会できる。
- **R-4 再起動は再開だけ** — 再起動は、今の会話 id とトピックの再開記録・会話ファイルを停止の前に照合し、再開の線で立て直す。id が取れない・会話ファイルが無い・再開の一行が無いときは失敗とし、対象を止めない。新しい会話へ自動では置き換えない。共通の Codex 接続を使う席は、ほかの席が使う接続と設定が合わなければ、対象を止めずに失敗とする（[共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) R-4）。
- **R-5 一度だけ実行する** — 受け付けた頼みは `session-operations.json`（app data）へ保存してから、接続とは独立に実行する。同じ `operation_id`・同じ内容・同じ依頼者の再試行は同じ記録を返して二度実行しない。同じ id を別の内容や別の依頼者で使うと拒む。別の id 同士の競合は、画面の起動と共有するロックと今の PTY の照合で処理し、対象の PTY が変わっていれば止めない。保存に失敗した頼みは受け付けない。
- **R-6 状態** — 状態は `accepted` → `running` → `process_started`・`stopped`・`failed` と進む。`process_started` はプロセスを作ったことであり、動いていることと部屋に繋がったことは別に確かめる。`stopped` はアプリが PTY を手放して終了を求めたことであり、OS 上の消滅の確認ではない。アプリの終了時と次の起動時に、終わっていない `accepted`・`running` を `interrupted` にし、自動では実行し直さない。
- **R-7 未確認** — サイドカーの待ち（15 秒）が切れるか接続が切れたら「未確認」と返し、実行が止まったとは言わない。依頼者には新しい id で送り直さず、同じ id で照会か再試行をするよう言う。
- **R-8 結果の知らせ** — 結果は、依頼者の部屋にアプリの知らせ一通として残す。本文は「誰が 誰を 何して どうなったか」を名前で書き（例「Lin が Lay を再起動しました（成功）」）、依頼者と対象が同じアカウント（id で判定）なら対象を「自分」と書く。対象の名前は呼び名（無ければ名前）、設定に無ければ「不明なアカウント」とする。失敗のときだけ「理由: …」を足し、末尾に `operation_id: …` を置く。UUID と内部の表記は本文に出さない。受け付けた時点では部屋に投稿しない。失敗は画面の状況行にも出す。

## 適用範囲

- このアプリが起動した、アカウントを持つ AI の席（Claude Code・Codex CLI・汎用 CLI）。
- 再起動の間の発言の扱いは [再起動の後の受け渡しと最初の挨拶](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/restart-delivery.md) が持つ。画面が新しい端末を繋ぎ直すことは [アカウントの席と繋ぎ直し](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-seats.md) R-5・R-7 が持つ。
- 頼みの記録は消さずに持ち続ける。app data を消すと、二度目の実行を防ぐ履歴も消える。
- 結果の保存に失敗したときは画面にログの失敗を出す。そのとき実際の席は `list_account_sessions` で確かめる。アプリが強制終了されたときは、最後に保存できた状態から判断する。
- 自動の異常検出、席どうしの停止の取り決め、Li+ の更新や版の固定はこの機能に含めない。再起動の成功だけで、新しい席が新しい設定を読んだとは扱わない。

## 合格条件

- **R-1** — capability を持たない接続、別の起動の capability、終了した起動の接続からの頼みは拒まれ、何も実行されない。`hello` で別の席を名乗っても、その席として頼めない。
- **R-2** — 人や `mcp` のアカウントを対象にした頼みは拒まれる。
- **R-3** — `start` に `mode` が無い頼み、`restart` に `mode: "fresh"` を渡す頼みは拒まれる。
- **R-4** — 会話ファイルが無い席の再起動は失敗になり、対象は止まらない。
- **R-5** — 同じ頼みを同時に二回送っても一度だけ実行される。依頼者が切断しても実行は続き、再開記録が保たれる。対象の PTY が変わった後の古い頼みは新しい起動を止めない。
- **R-6** — アプリを途中で終えて起動し直すと、途中だった頼みが `interrupted` になり、再実行されない。自分を再起動した記録は、再起動の後も照会でき、二度実行されない。
- **R-8** — 自分を再起動した知らせが「Lin が自分を再起動しました（成功）」の形をとり、`operation_id` で終わる。

## 確認方法

- **R-1** — `mcp-config` の `caller_authority_is_live_launch_and_current_socket_bound`、`hello_cannot_change_capability_scope_and_early_connection_survives_hold`。`sidecar/test/admission.test.mjs` の各テスト（起動の照合）。
- **R-2** — `src-tauri` の `session_control::requirements_tests::a_person_an_mcp_server_an_unknown_account_or_a_closed_topic_is_not_a_target`（CI の「Test the native Codex seat requirements」が `requirements_tests::` として走らせる）。呼び出しごとに人の確認を挟まないことと、画面からの起動・停止が今までどおり使えることは未（どちらも実際の CLI の席の起動を通す操作で、CI では起動しない）。
- **R-3** — `mcp-config` の `modes_are_explicit_and_restart_cannot_request_fresh`。
- **R-4** — `mcp-config` の `wrong_target_missing_resume_and_launch_failure_are_observable`。
- **R-5** — `mcp-config` の `concurrent_identical_requests_are_accepted_once`、`retries_and_requester_identity`、`failed_journal_write_does_not_accept_or_schedule_an_operation`、`stale_target_does_not_stop_a_new_launch`、`worker_survives_caller_disconnect_and_preserves_resume`。
- **R-6** — `mcp-config` の `self_restart_record_outlives_caller_and_survives_restart_without_replay`。
- **R-7** — `sidecar/test/room-requirements.test.mjs`「session-control R-7: a request the room does not answer within 15 seconds is unconfirmed, not stopped」。接続が切れたときは `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。
- **R-8** — `mcp-config` の `notice_names_who_did_what`。

## 実現

- [crates/mcp-config/src/session_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/session_control.rs) — 受け付け、重複の排除、状態、知らせの本文（`notice_text`）
- [src-tauri/src/session_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session_control.rs) — 認証と実行
- [sidecar/src/admission.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/admission.mjs) — 起動の照合
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `list_account_sessions`・`control_account_session`・`account_session_status`
