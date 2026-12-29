# Codex の席の利用上限

## 目的

Codex CLI の席が利用上限で止まったとき、止まったことを部屋に知らせて作業を振らせないようにし、解除を確かめたら席に再開を促す。Codex には「エラーで止まった」ときの hook も「解除された」知らせも無いため、Claude Code の席では手作りの hook がしていることをアプリが担う。解除は推測せず、Codex に聞いて確かめる。

## 要求

- **R-1 止まりは rollout から読む** — 席の rollout（[Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md)）に、`event_msg` / `task_complete` の行で `payload.error.codex_error_info` が `usage_limit_exceeded` のものが現れたら、その席を「止まった」とする。読むのは五欄と同じ見張りの一回である。使用率からは読まない。止まった席の「制限中」は `session-stats` の `limited` で画面へ渡す（[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-3）。`error` を持たない `task_complete` は正常に終わったターン、それ以外の `error` は利用上限でない失敗である。`event_msg` / `task_started` の行はターンの始まりとして読む。
- **R-2 止まったら部屋に一通** — 止まった時点で、部屋へ「<席の名前> は利用上限で止まりました。解除予定は <時刻> です。」を一通出す（解除予定が無ければ「解除予定は分かっていません。」）。発言者は `Pullcept（自動通知）`、札の `role` は `app` で、止まった席の端末へは打たない。解除予定は、止まった時点で一度だけ app-server に聞いた答えのもの（R-5 の `ordinaryUsageAllowed: false` の答え）を採り、聞けなければ rollout の最後の `token_count` が運んだものを採る。どちらも、`codex` の枠の二つの窓のうち使用率がいちばん高い窓の解除時刻であり、二つが同じなら遅いほうである。時刻はこの PC の現地時刻で書く。すでに止まっている席に重ねて止まりを読んでも、知らせは出し直さない。
- **R-3 止まっている間も発言は打つ** — 部屋の発言は、止まっている間もその席の端末へ打つ。預からない。打たれた発言は会話に残り、そのターンが利用上限で終わる。
- **R-4 解除は聞いて確かめる** — 止まっている席についてだけ、app-server に `account/rateLimits/read` を聞く。答えの `ordinaryUsageAllowed` が `true` のときに限って解除とする。`false`・`null`・真偽値でない値・エラー・応答なし・壊れた応答は、どれも「まだ止まっている」である。止まっていない席には聞かない（ログイン先が替わったときの一回は [Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md) R-14 が持つ）。
- **R-5 聞き方** — 問い合わせのたびに、席のアカウントの起動コマンドに `app-server` を付けたプロセスを一つ起動し（`.exe` で終わらないコマンドは `cmd.exe /C` 経由）、席の環境変数・作業ディレクトリ・`CODEX_HOME` をそのまま渡して stdio で聞く。送るのは一行一つの JSON で、`initialize`・`initialized`・`account/rateLimits/read`、続けて `account/read`（`refreshToken: false`）である。会話は始めず、モデルは呼ばない。答えは id で待ち、全体で 20 秒以内に `account/rateLimits/read` の答えが無ければ「応答なし」とする。`account/read` に答えが無くても制限の答えはそのまま使う。終わりには標準入力を閉じ、3 秒で終わらなければプロセスの木ごと止める。
- **R-6 聞く間隔** — 最初に聞くのは、解除予定の 30 秒後である。解除予定が分からないか、その 30 秒後がもう過ぎていれば、1 分後。まだ解除でなければ、1 分・2 分・5 分・10 分・15 分と間を空け、以後は 15 分ごとに聞く。答えが今より先の解除予定を名指せば（5 時間の後に週次で止まった等）、その 30 秒後まで待ち、間隔は最初に戻す。止まった時点の一回の答えは解除予定を知るためだけに使い、そこで `true` が返っても解除とはしない。
- **R-7 正常なターンで聞き直しを繰り上げる** — 止まっている間にターンがエラー無しで終われば（端末で直接打った、上限を手でリセットした後に部屋の発言が通った等）、次の問い合わせを今に繰り上げる。それ自体を解除とはしない。
- **R-8 止まっている間の使用率は答えから** — 止まった時点の一回と予定の問い合わせの答えから、`codex` の枠の二つの窓を読む。窓は位置ではなく長さ（`windowDurationMins` が 300 と 10080）で見分け、`rateLimitsByLimitId.codex` があればそれを、無ければ `limitId` が `codex` か無い `rateLimits` を読む。二つの窓を一緒に置き換え、無い方は「—」にする。読めた値は、パネルの 5 時間・週次・リセット時刻として rollout の値の上に出し、`my_usage` の値としてその時刻で受け取ったものとする（[席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-usage.md)）。答えが取れない、またはどちらの窓も読めない答えなら、持っている値を変えない。rollout が次に `rate_limits` を運べば rollout の値に戻る。そのための問い合わせは足さない。
- **R-9 解除を確かめたら部屋に一通、席に一通** — 部屋へ「<名前> の利用上限の解除を確かめました。<名前> の端末へ再開の指示を打ちます。」を出し（その席の端末へは打たない）、続けて一つの錠の内で、席を「制限中」から戻し、R-11 の印を消し、その席の端末へ「利用上限の解除を確認しました。中断していた作業を再開してください。中断していた作業がなければ、そのまま待機してください。」を一度だけ打つ。打つ文の札は `Pullcept（自動通知）`・`app` で、その `message_id` は部屋への解除の知らせの id である。錠の後に届いた発言は、この一通の後に打たれる。打つのは解除を確かめた時点で席を占めている起動の端末であり、その起動がもう席を占めていなければ打たず、印も消さない。
- **R-10 打った後の分かれ道** — 打った後にターンが始まるか終われば、指示への応答であり、それ以上は打たない。ターンが利用上限で終われば、まだ解けていなかっただけであり、新しい停止として R-2 から扱い、次に解除を確かめたときにもう一度打つ。どちらも 120 秒無ければ、利用上限以外の理由（起動時の選択画面、ログイン切れ、信頼の確認など）で止まっているとみなし、部屋に一度だけ「端末を見てください」と知らせて、打ち直さない。その席が後でターンを正常に終えたら、戻ったことを一度だけ知らせる。知らせたかどうかは席（トピック, アカウント）ごとにアプリのメモリに持ち、起動をまたぐ。
- **R-11 止まっている席の印** — 席が止まったとき、トピックの記録と同じ部屋のディレクトリの `mailboxes/<トピックの id>.json` に、そのアカウントの項目（値は空の並び）を書く。ファイルは全体を隣のファイルに書いてから置き換え、項目が一つも無くなればファイルを消す。読めない・壊れたファイルは印が無いものとする。値が空でない並び（以前の版が書いたもの）も同じ印として読む。トピックを消せばファイルも消える。印は R-9 の通り、再開の指示を打つ前に消す。
- **R-12 印から始まる起動** — 席を起動したとき、そのトピックとアカウントの印が残っていれば、その起動は止まった状態から始め、パネルへ「制限中」を一度送る。部屋への停止の知らせは出し直さない。最初の見張りの一回目で、解除予定を待たず、rollout が見つかるのも待たずに app-server に聞き、まだなら R-6 の間隔で聞き直す。
- **R-13 判断ごとに一行を記録する** — `%APPDATA%\org.liplus-project.pullcept\logs\codex-resume.log` に、`[codex-resume] <action> room=<トピック id> account=<アカウント id> at=<時刻> <詳細>` の一行を書く。action は次のとおりで、会話の本文は書かない。
  - `stopped`：席が止まった（`reset=` と `next=`。分からなければ `unknown`）。
  - `pending`：打たずに印を残した。印から始めた起動（`mark=left`）と、解除を確かめた時点でその起動が席を占めていなかったとき（`terminal_left=launch`）。
  - `still-limited`：問い合わせが「まだ」か答えなし（`answer=denied` / `answer=unavailable` と `next=`）、または打った指示の後のターンが利用上限で終わった（`after=prompt`）。
  - `typed` / `refused`：指示を打った／端末が受け付けなかった。
  - `skipped`：アカウントの設定で打たなかった（`resume_notice=off`、[再開の指示を切る](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-notice.md)）。
  - `recovered`：打った指示の後にターンが始まるか終わった（`after=prompt`）、または「端末を見てください」を知らせた席が戻った（`told=back_after_other_cause`）。
  - `other-cause`：指示から 120 秒、ターンが始まりも終わりもしなかった。

  項目は空白と制御文字を `_` に替えて 120 文字で切る。書き込めなければ捨て、動作は止めない。

## 適用範囲

- 種別 `Codex CLI` の席（app-server 方式・hook 方式とも）。Claude Code の席は [Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) が持つ。
- `usage_limit_exceeded` の値と `task_complete` の形は Codex の公開仕様ではなく、実際のセッションで観測したものである。版が変わって読めなくなれば、止まった席は「制限中」にならず、停止の知らせも再開の指示も出ない。発言は止まっていない席と同じに打たれる。受け入れた範囲である。
- app-server に繋がらなければ解除を確かめられず、席は「制限中」のまま再開の指示は打たれない。使用率と解除時刻から推して戻すことはしない。受け入れた範囲である。
- アカウントが再開の指示を切っているときの違いは [再開の指示を切る](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-notice.md) が持つ。
- 止まっている間に打たれた発言（R-3）は会話に残るが、解除の後にまとめは渡らない。席は要るなら `read_room_history` で読む。

## 合格条件

- **R-1** — 利用上限で終わったターンの行で席が「制限中」になり、使用率が 99% のままでも「制限中」が出る。
- **R-2** — 止まった席の名前と解除予定の知らせが部屋に一通出て、止まった席の端末には打たれない。
- **R-4** — `ordinaryUsageAllowed` が `false`・`null`・壊れた答え・応答なしのどれでも席は「制限中」のままで、`true` のときだけ戻る。
- **R-6** — 解除予定が分かっている席は、その 30 秒後に初めて聞かれ、まだなら 1 分・2 分…と間が空く。
- **R-8** — 止まっている席のパネルの 5 時間・週次が、問い合わせの答えの値に変わる。
- **R-9** — 解除を確かめた席の端末に再開の指示が一度だけ打たれ、その前に部屋への知らせが出る。
- **R-10** — 指示の後 120 秒何も起きない席について、部屋に「端末を見てください」が一度だけ出て、指示は打ち直されない。
- **R-12** — 止まったまま Pullcept を起き直すと、席は「制限中」から始まり、解除されていれば再開の指示が打たれる。

## 確認方法

- **R-1** — `mcp-config` の `a_turn_end_is_read_off_task_complete`、`the_last_turn_end_and_reset_are_kept_for_the_limit`。
- **R-2** — `mcp-config` の `the_reset_is_the_fullest_windows`、`the_notices_name_the_seat_and_the_reset_and_hold_nothing`。`src-tauri` の `stopped_seat_receives_room_input_and_resumes_after_one_public_notice`。
- **R-3** — `src-tauri` の `stopped_seat_receives_room_input_and_resumes_after_one_public_notice`（制限中の端末への入力）。実アカウントで利用上限に達したターンの結果は未（CI に実アカウントの利用上限を用意しない）。
- **R-4** — `mcp-config` の `only_ordinary_usage_allowed_true_is_a_recovery`、`no_or_no_answer_backs_off_and_stays_limited`、`a_free_seat_is_never_due`。
- **R-5** — `mcp-config` の `the_requests_are_one_json_object_per_line`。`src-tauri` の `short_lived_stdio_query_inherits_seat_environment_and_times_out_silent_server`。
- **R-6** — `mcp-config` の `the_first_question_is_a_little_after_the_reset`、`the_question_at_the_stop_only_refines_the_reset`、`no_or_no_answer_backs_off_and_stays_limited`。
- **R-7** — `mcp-config` の `a_turn_that_worked_brings_the_question_forward_but_is_not_a_recovery`。
- **R-8** — `mcp-config` の `the_answer_carries_the_two_windows`。`src-tauri` の `stopped_seat_receives_room_input_and_resumes_after_one_public_notice`、`changing_the_auth_timestamp_refreshes_panel_and_my_usage_without_stopping_a_running_seat`。
- **R-9** — `mcp-config` の `a_confirmed_recovery_frees_the_seat_once`、`the_notices_name_the_seat_and_the_reset_and_hold_nothing`。`src-tauri` の `stopped_seat_receives_room_input_and_resumes_after_one_public_notice`。
- **R-10** — `mcp-config` の `the_resume_is_answered_by_a_turn_or_by_the_limit_or_counts_as_another_cause`、`the_typed_resume_is_awaited_until_a_turn_or_a_stop_answers_it`。`src-tauri` の `completed_turn_announces_return_once_across_launches`。
- **R-11** — `mcp-config` の `the_marks_outlive_a_restart_and_go_at_the_resume`。`topic-index` の `deleting_a_topic_takes_its_mailboxes_and_only_its_own`。
- **R-12** — `mcp-config` の `a_resumed_seat_is_stopped_and_asks_at_once`。
- **R-13** — `mcp-config` の `the_resume_log_line_has_the_claude_shape_under_its_own_tag`。

## 実現

- [crates/mcp-config/src/codex/limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/limit.rs) — 止まりと解除時刻の読み方、答えの読み方（解除と使用率）、問い合わせの予定（`Limit`）、印のファイル（`Mailboxes`）、知らせと指示の文面、記録の行
- [crates/mcp-config/src/codex/status.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/status.rs) — rollout からターンの始まりと終わり、解除時刻を取り出す（`Tail`）
- [crates/topic-index/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/topic-index/src/lib.rs) — 印の置き場所（`mailboxes_path`）とトピックと一緒に消すこと
- [src-tauri/src/codex_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_limit.rs) — 問い合わせ、知らせ、印の読み書き、起動のときの確認（`Limiter::open`）、再開の指示の打ち込み、記録の書き込み
- [src-tauri/src/codex_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_status.rs) — 見張り（五欄と同じ一本）
