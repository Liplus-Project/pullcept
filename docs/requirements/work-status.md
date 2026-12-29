# 作業記録と判断待ち

## 目的

席が自分の作業メモと、人に求める判断を、トピックに残るかたちで書けるようにする。人の答えは部屋の発言を証拠として結び付け、再起動の後も誰が何をしていて何を待っているかを読めるようにする。webhook のキューの未処理の様子も、イベントを消費せずに見えるようにする。

## 要求

- **R-1 保存** — トピックの作業メモ・判断依頼・完了の履歴・操作の受領記録は `logs/main/work-status/{トピックの id}.json` に持つ。書き込みは同期した一時ファイルを rename して置き換え、失敗したら成功を返さない。構文や状態の壊れた記録はエラーにし、空で上書きしない。記録を持つトピックは索引へ先に登録し、発言が無くても再起動後に開ける。トピックを削除すると一緒に消える。
- **R-2 書くのは本人だけ** — 席は `update_work_status` で自分の記録だけを書く。本人かどうかは、セッション操作と同じ認証（今の接続と起動）で決め、本文の持ち主や `role` は受け付けない。画面からの編集と回答は、サーバが持つ画面の本人として行う。
- **R-3 再試行と版** — 記録 id・`operation_id`・`expected_revision` により、同じ頼みの再試行は一件にまとめる。内容の変わった頼みと古い版の頼みは拒む。`expected_revision=0` で作り、以後は `status` で読んだ最新の版を渡す。`put` は種類（作業・判断）と本文を要し、種類は変えられない。判断は設定済みの人を対象にする。`complete` は手作業の完了だけ、`cancel` は履歴を残して取り消す。
- **R-4 人の答えの証拠** — 判断依頼は `kind=decision` で登録し、`target_account_id` に設定済みの `admin` のアカウントを渡す。席が判断を完了するときは、同じトピックのログにある対象の人の `admin` 投稿の id（`answer_message_id`）を渡す。アプリはその id がログに一つだけあることを確かめ、原文・投稿者・投稿時刻を取り込む。壊れたログ・重複した id・別のトピックの id・別の人の投稿は拒む。席は答えの本文や持ち主を渡さない。画面からの直接の回答は部屋への投稿を伴わずに保存できる。取消も回答も履歴に残る。
- **R-5 発信元の記録** — 新しいログの行には配送時の `role` を残し、札と同じ値とする（[部屋のログ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-log.md) R-2）。`role` の無い古い行は不明のままにする。
- **R-6 計画** — 席自身が報告した計画を、許可した欄（段の文と状態）だけに絞って持つ。
  - Codex の席（app-server 方式）は、親の会話の今のターンと一致する `turn/plan/updated` の知らせだけを受ける。hook 方式の Codex の席は計画を送らないので、明示の登録を使う。
  - Claude Code の席は、今の起動の認証を通った hook のうち、成功した親の `PostToolUse` の `TodoWrite`・`TaskCreate`・`TaskUpdate` だけを受ける。`TodoWrite` は一覧全体を置き換える。`TaskCreate` と `TaskUpdate` は席ごとに積み上げて一覧を組み直し、`status: deleted` の項目は一覧から外す。積み上げは席の起動ごとに空から始める。
  - 失敗した道具・子エージェント・古い起動・壊れた中身では更新しない。
  - 計画と手作業は別である。待機・ターンの終わり・計画の全段の完了から、手作業を完了にしない。
- **R-7 読み出しの上限** — `status` の無指定の読み出しは、今の作業と判断依頼の要約と件数、計画の進行中の段、MCP の観測だけを返し、完了した回答の本文は返さない。要約は作業 20 件・計画 20 件まで。`account_id` を指定した詳細は、作業 10 件、最新の履歴 5 件（回答は 1000 字）、計画 20 段（各 300 字）まで。省略したことと総数を明示する。画面は同じ記録を別の詳細で読み、保存された原文を変えない。
- **R-8 キューの受動観測** — 同梱のブリッジと完全に一致する設定のサーバに限り、その世代ごとに一つだけ、追加の観測用の子プロセス（`WEBHOOK_OBSERVER=1`・`WEBHOOK_CHANNEL=0`）を起動する。保存した設定は変えず、子の channel の通知は配らない。親の終了や再起動で子も終わる。観測は、ブリッジが `get_pending_status` の `_meta["io.github.Liplus-Project/github-webhook-mcp/pending-status-observer"] === 1` を示すときだけ、30 秒ごと・同時に一件・答え 5 秒・パイプ書き込み 1 秒の上限で取る。要求の id は通知の要求とは別の、一回ごとに異なる文字列とし、答えはその id で照らす。古い答えや古い世代は新しい観測を上書きしない。公開するのは `pending_count`・`types`・`latest_received_at`（今の未処理の中でいちばん新しい受信）だけで、未認証・未取得・時間切れは件数なしで区別する。観測はイベントを処理済みにせず、認可のブラウザも開かない。

## 適用範囲

- 部屋の道具を持つ、認証を通った今の席と、画面の人。
- 複数の席で進める作業では、作業名・参照・進捗をメモに残し、進むたびに更新し、終わったら完了にできる。作業メモの登録は自動ではなく、メモは排他の錠でもない。相手の状況や担当は部屋で直接確かめる。
- 計画の欄を誰に出すか（Claude Code の席は計画のツールのスイッチ、環境変数 `CLAUDE_CODE_ENABLE_TODO_TOOLS`。Claude Code 2.1.304 は、この変数が無ければ計画の道具を持たない）は [参加者の作業と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-details.md) R-7 が持つ。
- 計画の知らせの形の根拠は CLI 0.162.1 の安定版の schema であり、実機での受信の観測ではない。
- R-8 は同梱の `github-webhook-mcp` で観測の契約を持つ版（0.12.1 から）だけに当たる。持たない版では観測を取らず、未対応と出す。

## 合格条件

- **R-1** — 書き込みの途中でプロセスが落ちても、記録は前の版か新しい版のどちらかで残る。壊れた記録は読み出しでエラーになり、上書きされない。発言の無いトピックに書いた作業が、再起動後に一覧から開ける。
- **R-2** — 別の席の記録を書き換えようとすると拒まれる。
- **R-3** — 接続が切れて同じ `operation_id` で送り直しても、記録は一件である。古い版の更新は拒まれる。
- **R-4** — 別の人の投稿 id、別のトピックの id、ログに二つある id での完了は拒まれる。正しい id で完了した記録に、その投稿の原文と投稿者と時刻が入る。
- **R-6** — 子のスレッドや別のターンの計画は採らず、許可していない欄は落ちる。Claude Code の席の `TaskCreate` を二つ受けると二段の一覧になり、`deleted` の更新でその段が消え、失敗した更新では変わらない。
- **R-7** — 無指定の読み出しに完了した回答の本文が無く、件数の上限を超えると省略と総数が示される。
- **R-8** — 観測の答えが遅れて届いても、新しい観測を上書きしない。観測の前後でキューの未処理の件数が減らない。

## 確認方法

- **R-1** — `topic-index` の `topic_delete_takes_only_its_work_journal`、`a_save_replaces_the_journal_whole_or_not_at_all`。`src-tauri` の `work_status::requirements_tests::a_journal_realizes_its_topic_and_a_broken_one_is_never_overwritten`。書き込みの途中でプロセスが落ちることそのものは CI で起こさず、未。
- **R-2** — `mcp-config` の `human_target_ownership_filter_and_payload_identity`、`durable_retry_revision_and_ownership`。
- **R-3** — `mcp-config` の `durable_retry_revision_and_ownership`、`direct_answer_retry_binds_text_but_not_generated_timestamp`。
- **R-4** — `mcp-config` の `decision_answers_require_host_evidence_and_owner`、`topic-index` の `unknown_cross_topic_duplicate_and_malformed_evidence_fail`。
- **R-5** — `src-tauri` の `room::log_requirements_tests::a_logged_post_keeps_its_delivery_role_and_an_old_line_stays_unknown`。
- **R-6** — `mcp-config` の `plan_is_bounded_and_allowlisted`、`parent_thread_turn_and_successful_parent_hook_only`。
- **R-7** — `mcp-config` の `ordinary_status_excludes_completed_answers_and_large_plan_bodies`。
- **R-8** — `mcp-config` の `unsafe_old_servers_and_secrets_are_excluded`、`bounded_poll_ignores_late_replies_and_never_overlaps`。`sidecar/test/webhook-bridge.test.mjs`「the published observer advertises raw snapshots without opening a channel」「observer EOF cancels a pending HTTP snapshot and closes its connection」「unexpected bridge worker errors and nonzero exits remain failures」。

## 実現

- [crates/mcp-config/src/work_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/work_status.rs) — 記録の更新規則、答えの証拠、計画の読み方
- [crates/mcp-config/src/status_projection.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/status_projection.rs) — 読み出しの上限
- [crates/mcp-config/src/mcp_observer.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/mcp_observer.rs) — キューの受動観測
- [src-tauri/src/work_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/work_status.rs) — 保存と認証
- [sidecar/src/webhook-bridge.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/webhook-bridge.mjs) — ブリッジを worker で動かす包み
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `update_work_status`・`status`
