# Claude Code の親の利用上限

## 目的

Claude Code の席の親セッションが利用上限で止まったこと、正常に戻ったことを、端末の文字を読まずに会話の記録から読み、パネルの「制限中」と部屋への知らせに使う。サブエージェント（子）の停止は親とは別に知らせ、親の停止とは扱わない。止まっている間に解除予定時刻で端末へ打つ再開の指示は [解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md) が持つ。

## 要求

- **R-1 親の会話の id** — 親の id は、新規の起動では起動の行の `--session-id`、明示の再開では再開する会話の id である。どちらも無い起動では停止も回復も判定しない。席の会話が移ったら、移った先の id になる（[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) R-13）。
- **R-2 起動の印** — 起動ごとに印（`PULLCEPT_CLAUDE_LAUNCH`、UUID）を新しく作り、子の環境にだけ置く。ステータスラインと http 型の hook はヘッダでこの印を渡し、アプリは印・親の id・トピックとアカウント・今の起動の端末が合う報告だけを採る（[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) R-6）。前の起動の報告は、同じ親の id の再開であっても採らない。Codex の席の `PULLCEPT_LAUNCH_ID` とは別物である。
- **R-3 読む記録** — 読むのは、起動の `CLAUDE_CONFIG_DIR`（アカウントの環境変数、アプリの環境変数、`~/.claude` の順。相対パスは作業ディレクトリに対して解決）の下の `projects/<project>/<親 id>.jsonl` だけである。報告が運ぶ `transcript_path` を正規化し、`projects` の直下のディレクトリにあり、ファイル名が `<親 id>.jsonl` であるときだけ採る。子の `subagents` の下・それ以外のファイル・範囲の外を指すリンクは採らない。読むたびに同じ確かめをやり直す。`<project>` の名前は報告の path から取り、作業ディレクトリから作らない。
- **R-4 読み始め** — 再開の起動は、起動の前に在った親の記録をその時点の長さから読む。起動の前に記録が無ければ、報告が path を運んだときから先頭を読み、起動の時刻より前の出来事は数えない。ファイルが短くなった・作り直された・同じ長さで中身が替わったときは先頭から読み直し、既に数えた出来事は id で数えない。読むのは見張りの一秒ごとの一回で、一回に 1 MiB までである。
- **R-5 止まり** — 親の記録の `type` が `assistant`、`isSidechain` が `false`、会話の id が親の id の行で、`isApiErrorMessage` が `true`、`error` が `rate_limit`、かつ `apiErrorStatus` が 429 か `quotaLimits.status` が `rejected` のものを、拒否として親を「止まった」とする。
- **R-6 回復** — 拒否より後の時刻の、親の正常な応答だけを回復とする。正常な応答は、同じ条件の親の行で、`isApiErrorMessage` が無いか `false`、`error` が無く、`requestId` があり、`message.model` が空でなく `<` で始まらない（`<synthetic>` は回復にしない）ものである。解除時刻や使用率だけでは戻さない。子の行・他の会話の行は止まりにも回復にも数えない。
- **R-7 読めない行** — 一行は 4 MiB まで読み、それを超える行は次の改行まで読み飛ばして、その行からは何も数えない。JSON として読めない行・改行の届いていない行は数えない。超えた行が正常な応答であれば「制限中」のまま、次に読める正常な応答で回復とする。記録の本文は状態にもログにも保存しない。
- **R-8 記録が無い間** — 記録がまだ無い・見つからない間も、今の起動に合う報告の値と様子はそのまま使い、停止と回復だけを判定しない。後の報告で有効な記録が分かった時点で読み始める。再開の記録が曖昧・読めないときは、保存した会話の id を消さない。
- **R-9 起動し直した席** — 起動の前の親の記録の末尾（読み始めの位置より前、最大 4 MiB）で、親の最後の出来事が拒否であれば、その起動は「制限中」から始まる。正常な応答なら止まっていない。この拒否は読み始めの位置より前にあるので、見張りがもう一度数えることはない。
- **R-10 「制限中」** — 親の止まりから回復までを、`session-stats` の `limited`（`limited_source` は `claude-parent`）として画面へ送る（[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-8）。値は見張りが毎秒送り直す。
- **R-11 止まっている間も発言は打つ** — 部屋の発言は、止まっている間もその席の端末へ打つ。預からない。人は解除後に端末から手動で再開できる。
- **R-12 親の止まりの知らせ** — 親が止まったら、部屋へ「<名前> の親セッション は利用上限で停止しました。解除予定は <時刻> です。」に、再開の扱いを一文足して出す。解除予定は拒否の `quotaLimits.resetsAt`（行の直下、無ければ `message` の下）で、拒否の時刻から 8 日以内の Unix 秒であるときだけ採り、それ以外は「解除予定は不明です。」とする。足す一文は、解除予定が分かれば「解除予定時刻を過ぎたら、Pullcept が端末へ再開の指示を一度打ちます。」、分からなければ「解除予定が分からないため、自動では再開を試しません。端末で手動再開できます。」である。止まった席の端末へは打たない。知らせを出すのは見張りであり、親の `StopFailure` からは出さない。
- **R-13 子の止まりの知らせ** — 子の止まりは、起動の `--settings` に載せた `StopFailure`（matcher `rate_limit`）の http 型 hook が `/hooks/claude-limit/<トピック>/<アカウント>` へ送る本文から知る。印と親の id と今の起動の端末が合い、`error` が `rate_limit` で、`agent_id`（英数字・`-`・`_`、128 文字まで）を持つものだけを子の止まりとし、親の状態は変えない。部屋へは「<名前> のサブエージェント（<agent_id>） は利用上限で停止しました。解除予定は <時刻|不明> です。子の停止だけでは親の停止・回復を判定しません。」を出す。
- **R-14 子の解除予定** — 子の解除予定は、本文の `transcript_path` を R-3 で親の記録として確かめ、その隣の `<親 id>/subagents/agent-<agent_id>.jsonl` を正規化して読む。本文の `agent_transcript_path` は無くてよく、あってもこの path と一致しなければ読まない。末尾最大 4 MiB の、起動の時刻より後の `assistant` の行のうち、最後の拒否の `quotaLimits.resetsAt` を R-12 と同じ条件で採る。拒否の後に正常な応答（`requestId` があり、`message.model` が `claude-` で始まる）があれば、解除予定は無いものとし、その応答の id で止まりの回を区切る。範囲の外・前の記録・読めないときは解除予定を推測しない。
- **R-15 止まりの回** — 同じ起動の中で、親・子それぞれの止まりを一つの回にまとめ、知らせは回ごとに一度である。親は正常な応答で回復した後の拒否が次の回である。子は R-14 で区切った応答の id が変わったときが次の回であり、id が分からなければ同じ子の止まりを一つの回にまとめる。同じ回で後から解除予定が分かれば、「<誰> の解除予定は <時刻> と分かりました。回復は未確認です。」を出す（親なら R-12 の再開の扱いの一文を足す）。
- **R-16 子の解除予定時刻** — 子の解除予定時刻が来たら、一度だけ「<名前> のサブエージェント（<agent_id>）の解除予定時刻になりました。回復は未確認です。端末で再試行できます。子の予定時刻だけでは親の停止・回復を判定しません。」と知らせる。親の解除予定時刻では、この知らせの代わりに再開の指示を打つ（[解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md)）。
- **R-17 知らせの出どころ** — 知らせは今走っている起動の見張りの巡回からだけ出す。アプリが終わっている間の OS の予約は持たない。一般の API エラーと許可待ちの知らせは出さない。知らせのために別の参加者・接続・AI の応答を作らない。
- **R-18 会話が移ったとき（#725）** — 親の id と読む記録を移った先のものに替え、止まっていない状態から始める。移った先の記録に既に在る分は読まず、移った時刻より前の出来事は数えない（写しは、元の会話の拒否を元の時刻のまま自分の id で持つ）。前の会話の「制限中」、まだ出していない知らせ、親と子の再開の予定、子の解除予定時刻の知らせは捨て、移った先のものとして知らせも打ちもしない。前の会話の記録と報告はもう読まない。移った先で止まれば、新しい回として R-12 のとおり知らせる。起動し直したときは R-9 のとおりに読む。

## 適用範囲

- 種別 `Claude Code` の席。親の停止は記録から読み、ステータスラインの使用率の 100% から読む「制限中」（[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-3）とは別である。
- Claude Code には制限を問い合わせる口が無い。ログイン先が替わっても聞き直さず、「制限中」は次の正常な応答で外れる。
- 記録の行の形（`isApiErrorMessage`・`error`・`quotaLimits`）は Claude Code の公開仕様ではなく、実際の記録で観測した形である。
- アカウントが再開の指示を切っているときの知らせの違いは [再開の指示を切る](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-notice.md) が持つ。
- 実機での親の制限 → 再開 → 正常な応答の確認は、合成試験の成功だけでは完了としない。
- 止まっている間に打たれた発言（R-11）はそれぞれ利用上限で終わるターンになり、解除の後にまとめは渡らない。席は要るなら `read_room_history` で読む。

## 合格条件

- **R-3** — 子の `subagents` の記録、範囲の外のファイル、別の親 id のファイルを指す報告では読み始めない。
- **R-5**・**R-6** — 親の拒否で「制限中」になり、その後の正常な応答で消える。`<synthetic>` の応答、子の応答、使用率の値では消えない。
- **R-7** — 4 MiB を超える正常な応答の行では回復せず、次の読める正常な応答で回復する。
- **R-9** — 止まったまま起動し直した席は「制限中」から始まる。
- **R-12** — 親が止まると、解除予定とその後の扱いを一文で言う知らせが一通出る。
- **R-13** — 子だけが止まっても親は「制限中」にならず、子の知らせが一通出る。
- **R-15** — 同じ止まりで拒否が続いても、知らせは一通だけ出る。

## 確認方法

- **R-1**・**R-2** — `mcp-config` の `starting_and_bound_reports_validate_generation_parent_and_root_not_event_name`、`snapshots_require_current_live_pty_and_expected_parent`。
- **R-3** — `mcp-config` の `config_scope_honors_relative_custom_config_and_named_project`、`starting_and_bound_reports_validate_generation_parent_and_root_not_event_name`。
- **R-4** — `mcp-config` の `resumed_tail_starts_at_pre_spawn_eof`、`incremental_partial_duplicate_and_missing_or_replaced_transcript`、`equal_length_replacement_with_shared_suffix_is_read_again`、`history_and_equal_timestamp_do_not_recover_current_rejection`。
- **R-5**・**R-6** — `mcp-config` の `observed_parent_reject_normal_without_error_flag_and_reject_again`、`child_other_parent_synthetic_errors_and_usage_are_not_success`、`a_success_then_a_rejection_in_the_next_chunk_or_a_partial_line_is_read_in_order`。
- **R-7** — `mcp-config` の `large_normal_and_oversized_line_skip_cannot_forge_partial_recovery`。
- **R-8** — `mcp-config` の `missing_transcript_preserves_reporters_and_can_be_adopted_later`、`ambiguous_or_unreadable_search_is_not_missing_resume`。
- **R-9** — `mcp-config` の `restart_reads_the_parents_last_rejection_and_its_reset`。
- **R-10** — `sidecar/test/claude-limit-ui.test.mjs`「confirmed Claude parent rejection outranks stale delegation and terminal repaint without removing it」「reloaded views accept the current PTY snapshot and reject delayed old-launch stats」。
- **R-11** — `src-tauri` の `claude_limit::requirements_tests::a_stopped_seat_is_still_typed_posts_and_then_one_labelled_resume`。
- **R-12** — `mcp-config` の `root_and_message_reset_metadata_keep_parent_gate_and_hook_order_separate`、`unknown_or_invalid_reset_does_not_schedule`、`parent_hook_is_ignored_and_child_has_no_gate_authority`。
- **R-13** — `mcp-config` の `parent_hook_is_ignored_and_child_has_no_gate_authority`、`route_is_notification_only_and_requires_both_seat_keys`。
- **R-14** — `mcp-config` の `child_reset_and_episode_require_own_root_new_metadata`。
- **R-15** — `mcp-config` の `parent_child_episodes_reset_and_recovery_are_distinct`。
- **R-16** — `mcp-config` の `parent_child_episodes_reset_and_recovery_are_distinct`。部屋への知らせは `src-tauri` の `claude_limit::requirements_tests::a_childs_reset_is_told_once_by_the_running_launch_and_nothing_else_is_told`。
- **R-17** — `src-tauri` の `claude_limit::requirements_tests::a_childs_reset_is_told_once_by_the_running_launch_and_nothing_else_is_told`。
- **R-18** — `src-tauri` の `claude_limit::requirements_tests::a_seat_that_goes_on_in_a_copy_is_read_there_and_comes_back_there`、`claude_limit::requirements_tests::a_stop_and_its_resumes_stay_with_the_conversation_they_were_in`、`claude_limit::requirements_tests::a_move_made_while_the_seat_is_starting_outlives_the_launchs_own_record`。

## 実現

- [crates/mcp-config/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_limit.rs) — 記録の範囲（`projects`・`checked`・`search`）、報告の照合（`reporter_matches`・`report_path`）、止まりと回復の読み方（`event`・`State`）、追記分の読み取り（`Tail`）、起動し直した席の最後の拒否（`last_rejection`）
- [crates/mcp-config/src/claude_notice.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_notice.rs) — 解除予定の読み方、子の止まり（`child`・`enrich`）、止まりの回（`Notices`）、知らせの文面
- [src-tauri/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/claude_limit.rs) — 起動ごとの登録（`configure`）と端末への結び付け（`bind`）、報告の受け口、見張りの巡回と知らせ
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 親の id・記録の範囲・起動の時刻を決めて登録する
