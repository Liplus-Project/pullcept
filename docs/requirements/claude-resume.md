# 解除予定時刻の再開の指示

## 目的

利用上限で止まった Claude Code の席を、人が端末に打ち込むまで止めたままにしない。解除予定時刻を過ぎたら Pullcept がその席の端末へ再開の指示を一度打ち、席が自分で作業に戻れるようにする。親が止まった場合と、子だけが止まって親が待ち続けている場合の二つを扱う。止まりと回復の判定は [Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) が持ち、ここでは変えない。

## 要求

- **R-1 何を打つか** — 「利用上限の解除予定時刻を過ぎました。中断していた作業を再開してください。中断していた作業がなければ、そのまま待機してください。」を、部屋の札（発言者 `Pullcept（自動通知）`、`role` は `app`）を付けて一回の打ち込みで打つ。札の `message_id` は、打つ直前に部屋へ出す知らせの id である。その知らせは本人の端末へは打たない。許可待ちの席では待ちが終わるまで預かり（[許可の確認](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/permission-prompts.md) R-11）、人が端末の欄に打ちかけのときは欄が空くまで待つ。預かった指示は別の起動へ持ち越さない。
- **R-2 どこへ打つか** — 打つのは、その時刻に席を占めている起動の端末である。止まった時の起動と同じかどうかは照合しない。見張りはその席でいま走っている起動の端末についてだけ回る。
- **R-3 親：いつ打つか** — 親の拒否が解除予定を名指していれば、その 30 秒後に一度打つ。その 30 秒後がもう過ぎていれば 1 分後に打つ。解除予定が分からなければ打たない。部屋へは「<名前> の親セッションの解除予定時刻を過ぎたため、端末へ再開の指示を打ちます。」と知らせる。
- **R-4 親：打った後** — 正常な親の応答が返れば回復であり、それ以上は打たない。部屋への知らせも出さない。指示より後の時刻の親の拒否を読めば、まだ解けていないだけとして、もう一度打つ。新しい拒否が名指す解除予定の 30 秒後が今から 1 分より先ならその時刻に、そうでなければ 1 分・2 分・5 分・10 分・15 分と空け、以後は 15 分ごとに打つ。打ち直すときの知らせは「<名前> の親セッションはまだ利用上限で止まっていたため、端末へ再開の指示をもう一度打ちます。」である。指示より前に書かれた拒否は答えに数えない。
- **R-5 親：答えが無いとき** — 指示から 120 秒たっても拒否も正常な応答も読めなければ、利用上限以外の理由（起動時の選択画面、ログイン切れ、信頼の確認など）で止まっているとみなす。部屋へ「端末を見てください」と一度だけ知らせ、打ち直さない。次の拒否が解除予定を名指せば、また R-3 から始まる。その席の親が後で正常に応答したら（同じ起動でも、起動し直した後でも）、「<名前> の親セッションは再開しました（正常な応答を確認）。先の「端末を見てください」は解消しています。」と一度だけ知らせる。知らせたかどうかは席（トピック, アカウント）ごとにアプリのメモリにだけ持つ。
- **R-6 端末がいないとき** — 解除予定に席の端末がいなければ打たず、部屋にも何も出さない。打つ予定は起動ごとのメモリにだけあり、起動をまたぐ印は親の記録に残る答えられていない最後の拒否である。
- **R-7 起動し直した席** — 起動の前の親の記録で最後の出来事が拒否であれば（[Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) R-9）、予定を組み直す。解除予定がまだ先ならその 30 秒後に一度、もう過ぎていれば起動直後に一度打つ。そのあとは R-4・R-5 と同じである。解除予定の分からない拒否、親の記録の無い起動（新しい会話での起動）は何も組み直さない。読むのは起動する席自身の親の記録だけである。
- **R-8 子：いつ予定するか** — 子の止まり（[Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) R-13）を受けたとき、親が止まっていなければ予定する。親が止まっていれば親の側が受け持つ。解除予定は、子の記録が名指していればそれ、無ければ席のステータスラインが知らせた 5 時間枠と週の枠の解除予定（`five_hour_resets_at` / `seven_day_resets_at`）のうち、まだ来ていないものの早いほうである。どちらも分からなければ予定しない。同じ起動で子がまた止まり、より遅い解除予定が分かれば、遅いほうを待つ。
- **R-9 子：いつ打つか** — 解除予定の 30 秒後から、親が待機しているときに一度だけ打つ。待機とは、その起動の hook で親のターンの終わり（`UserPromptSubmit` の後の `Stop`）が聞こえていて、親の道具・許可待ち・走っているサブエージェントが無いことである。その起動でターンの区切りがまだ聞こえていなければ待機とは読まない。動いている間は待つ。利用上限で止まった子は、`SubagentStop` が来なくても、その止まりで走っているサブエージェントから外す。部屋へは「<名前> のサブエージェントが利用上限で止まったあと、解除予定時刻を過ぎても親セッションが待機したままのため、端末へ再開の指示を打ちます。」と知らせる。子の側からは打ち直さない。
- **R-10 子：打たずに終わるとき** — 解除予定より後の時刻の正常な親の応答を読めば打たない（親が自分で、または人や部屋の発言で戻った）。解除予定より前の正常な応答では取り消さない。親の拒否を読めば打たず、親の側に任せる。起動が終われば予定は捨て、次の起動へ持ち越さない。
- **R-11 子：知らせ** — 予定したときは、子の止まりの知らせの末尾に「親セッションが待機したままなら、<時刻> を過ぎたところで Pullcept が端末へ再開の指示を一度打ちます。」を足す。
- **R-12 判断ごとに一行を記録する** — `%APPDATA%\org.liplus-project.pullcept\logs\claude-resume.log` に、`[claude-resume] <action> room=<トピック id> account=<アカウント id> at=<時刻> <詳細>` の一行を書く。会話の本文は書かない。項目は空白と制御文字を `_` に替えて 120 文字で切る。書き込めなければ捨て、動作は止めない。
  - `typed` / `refused`：打った／端末が受け付けなかった（`retry=`、`pty=`）。
  - `pending`：打たずに予定を残した。起動が親の記録から組み直したとき（`restored=launch` と `type_at=`、または `reset=unknown not_typed`）、予定を残したまま端末がいなくなったとき（`terminal_left=launch`）、子の予定を立てたとき（`reset=child` / `reset=account` と `type_at=`、または `reset=unknown not_typed`）。
  - `still-limited`：指示の後に拒否を読んだ（`next=`）。
  - `recovered`：止まっていた親が正常に応答した（指示の後なら `after=prompt`、ほかの入力の後なら `after=other_input`）、「端末を見てください」を知らせた席が戻った（`told=back_after_other_cause`）。
  - `other-cause`：指示から 120 秒、応答が無かった。
  - `skipped`：アカウントの設定で打たなかった（`resume_notice=off`、[再開の指示を切る](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-notice.md)）。
  - `dropped`：子の予定を打たずに捨てた（`after=parent_rejected`、`terminal_left=launch`）。会話が移ったために予定を捨てた（`after=moved`。親なら `subject=parent`。[Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) R-18）。
  - `moved`：席の会話が移った（`from=`・`to=` は会話 id）。

  子の予定についての行には `subject=child` を付ける。

## 適用範囲

- 種別 `Claude Code` の席。Codex の席の再開の指示は [Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md) が持つ。
- 子の解除予定にアカウントの窓の解除予定を使うのは、子と親が同じアカウントの窓を使うためである。それが早すぎれば親の要求が拒否され、その拒否が名指す解除予定で親の側が続きを受け持つ。
- 実機で、子だけが止まった後の解除予定時刻に親が再開されることは、合成試験とは別に確かめる。
- 再開の指示は会話の一ターンとして記録に残り、まだ止まっていれば試すたびに一つ増える。Claude Code には、会話を使わずに解除を聞く手段が無い。答えの無かった席は、人が端末を見るまで止まったままである（R-5）。解除予定を過ぎてからその席を起動し直すと、起動直後にもう一度だけ指示を打つ（R-7）。
- 起動し直した席が読むのは、起動の前の親の記録の末尾 4 MiB までである（[Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) R-9）。最後の拒否がそれより前にしか無い席は、自動では試さない。

## 合格条件

- **R-3** — 解除予定が分かっている親は、その 30 秒後に一度だけ打たれる。解除予定が分からない親には打たれない。
- **R-4** — 指示の後にまた拒否された親は、間を空けてもう一度打たれ、知らせは「もう一度打ちます」になる。
- **R-5** — 指示の後 120 秒何も起きない席について、部屋に「端末を見てください」が一度だけ出て、指示は打ち直されない。その後に正常に応答すると、解消の知らせが一度だけ出る。
- **R-7** — 止まったまま起動し直した席に、解除予定を過ぎていれば起動直後に、まだ先ならその 30 秒後に一度打たれる。
- **R-9** — 子だけが止まり親が待機している席に、解除予定の 30 秒後に一度打たれる。親が動いている間は打たれない。
- **R-10** — 解除予定の後に親が自分で応答した席には打たれない。

## 確認方法

- **R-1** — `mcp-config` の `the_prompt_asks_to_resume_without_claiming_recovery`。打ち込みは `src-tauri` の `claude_limit::requirements_tests::a_stopped_seat_is_still_typed_posts_and_then_one_labelled_resume`、預かりは `claude_limit::requirements_tests::a_resume_waits_for_the_prompt_and_the_persons_draft_and_ends_with_its_launch`。
- **R-2** — `src-tauri` の `claude_limit::requirements_tests::a_resume_is_typed_by_whichever_launch_holds_the_seat_and_by_none_when_none_does`。
- **R-3** — `mcp-config` の `known_reset_arms_one_prompt_a_little_after_it`、`unknown_reset_never_types_into_the_seat`、`parent_resume_notices_name_the_attempt_and_the_other_cause`。
- **R-4** — `mcp-config` の `rejection_after_the_prompt_is_still_limited_and_retypes_later`、`backoff_is_capped_at_its_last_step`、`recovery_clears_the_schedule_and_the_outstanding_prompt`、`only_the_seats_answer_recovers_it_never_the_prompt`。
- **R-5** — `mcp-config` の `no_answer_is_another_cause_and_nothing_is_retyped_until_a_rejection`、`a_seat_told_of_another_cause_hears_once_that_it_is_back`。
- **R-6** — `src-tauri` の `claude_limit::requirements_tests::a_resume_is_typed_by_whichever_launch_holds_the_seat_and_by_none_when_none_does`。
- **R-7** — `mcp-config` の `a_launch_after_the_reset_types_the_pending_resume_once_right_away`、`a_launch_before_the_reset_types_once_at_the_reset`、`a_launch_with_an_unknown_reset_never_types`、`restart_reads_the_parents_last_rejection_and_its_reset`。
- **R-8** — `mcp-config` の `a_child_stop_takes_its_own_reset_else_the_earliest_window_ahead`、`a_later_child_stop_waits_for_the_later_reset`。
- **R-9** — `mcp-config` の `a_waiting_parent_is_typed_once_after_the_childs_reset_and_only_when_idle`、`idle_is_a_heard_turn_end_with_nothing_running`。
- **R-10** — `mcp-config` の `a_parent_back_after_the_reset_is_not_typed`。
- **R-11** — `mcp-config` の `a_waiting_parents_resume_is_told_without_claiming_the_parent_stopped`。
- **R-12** — `mcp-config` の `the_log_line_is_one_line_of_key_values`。

## 実現

- [crates/mcp-config/src/claude_resume.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_resume.rs) — 親の予定と打ち直し（`Resume`）、起動し直した席の組み直し（`Resume::restored`）、子の予定（`Child`）、「端末を見てください」の記憶（`Stalled`）、記録の行
- [crates/mcp-config/src/claude_notice.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_notice.rs) — 知らせの文面
- [crates/mcp-config/src/hook_activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/hook_activity.rs) — 待機の判断（`Activity::idle`）、止まった子を外す（`Activity::child_stopped`）
- [src-tauri/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/claude_limit.rs) — 見張りの一秒ごとの巡回、組み直し（`configure`）、打ち込み、知らせと記録の書き込み
