# 再開の指示を切る

## 目的

利用上限の解除後に Pullcept が席の端末へ再開の指示を打つかどうかを、アカウントごとに選べるようにする。切ったときに変わるのは端末へ打たないことだけで、止まりの判定と知らせは変えない。

## 要求

- **R-1 設定の場所** — アカウントの窓に「利用上限の解除後に再開の指示を打つ」のオン／オフがあり、種別が `Claude Code` と `Codex CLI` のときだけ出る（並びは [アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) R-2）。`config.json` のアカウントの `resume_notice`（真偽値）に保存する。
- **R-2 既定は入** — `resume_notice` の無いアカウントは入として読む。ほかの種別のアカウントには読まれず、保存は入のままにする。
- **R-3 打つ時点で読む** — 設定は起動の時点で持たず、指示を打つ時点で `config.json` から読む。稼働中の席にも次の解除から効く。`Claude Code` では解除予定時刻が来たときと、止まりの知らせを出すときに読み、`Codex CLI` では解除を確かめたときに読む。読めない、またはアカウントが無ければ入として扱う。
- **R-4 `Claude Code` で切ったとき** — 解除予定時刻に再開の指示を打たず、部屋への「再開の指示を打ちます」の知らせも出さない。答えを待たないので「端末を見てください」の知らせも出ない。止まったまま起動し直した席にも、子だけが止まって待っている親にも打たず、子の止まりの知らせに打つ予定を足さない。親の止まりの知らせと解除予定が分かった知らせは、解除予定が分かっていても「このアカウントは再開の指示を打たない設定のため、自動では再開を試しません。端末で手動再開できます。」と言う。打つはずだった時点で `logs\claude-resume.log` に `skipped`（`resume_notice=off`、子の予定なら `subject=child` も）の一行を書き、その予定は捨てる。後で入に戻しても、次の拒否が解除予定を名指すまでは打たない。
- **R-5 `Codex CLI` で切ったとき** — 解除の確認は今までどおり行い、確かめたら席を「制限中」から戻して止まっている印を消す。部屋へは「<名前> の利用上限の解除を確かめました。このアカウントは再開の指示を打たない設定のため、端末へは打ちません。」と知らせる。再開の指示は打たず、答えも待たない。`logs\codex-resume.log` に `skipped`（`resume_notice=off`）の一行を書く。
- **R-6 変わらないもの** — どちらの種別でも、止まりの判定、パネルの「制限中」、止まったときの部屋への知らせ（解除予定を含む）、部屋の発言をその席の端末へ打つこと、子の解除予定時刻の知らせは今までどおりである。解除後は端末で手動再開する。

## 適用範囲

- 種別 `Claude Code` と `Codex CLI` のアカウント。打つときの動作は [解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md) と [Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md) が持つ。

## 合格条件

- **R-1**・**R-2** — `resume_notice` の無い旧いアカウントは入で開き、切って保存すると `false` が残り、開き直しても切ったままである。`CLI（汎用）` の窓にはこの欄が出ない。
- **R-4** — 切った `Claude Code` の席は、解除予定時刻を過ぎても端末に何も打たれず、止まりの知らせが手動再開を言う。
- **R-5** — 切った `Codex CLI` の席は、解除後に「制限中」が消え、端末に何も打たれない。

## 確認方法

- **R-1**・**R-2** — `sidecar/test/frontend-lifecycle.test.mjs`「resume prompt switch: legacy accounts are on, off round-trips, shown only for Claude Code and Codex CLI」。`mcp-config` の `resume_notice_missing_is_on_and_explicit_off_survives_save`。
- **R-3** — `src-tauri` の `claude_limit::requirements_tests::the_resume_switch_is_read_when_the_prompt_is_due_and_stops_the_prompt_alone`（`Claude Code`）、`codex_limit::requirements_tests::a_recovery_with_the_resume_switched_off_frees_the_seat_and_types_nothing`（`Codex CLI`）。
- **R-4** — `mcp-config` の `switched_off_drops_the_due_prompt_without_other_cause`、`switched_off_restored_launch_types_nothing`、`parent_resume_notices_name_the_attempt_and_the_other_cause`。
- **R-5** — `mcp-config` の `the_notices_name_the_seat_and_the_reset_and_hold_nothing`。「制限中」を戻して印を消し、打たず、待たず、ログに書くことは `src-tauri` の `codex_limit::requirements_tests::a_recovery_with_the_resume_switched_off_frees_the_seat_and_types_nothing`。
- **R-6** — `src-tauri` の `claude_limit::requirements_tests::the_resume_switch_is_read_when_the_prompt_is_due_and_stops_the_prompt_alone`（`Claude Code`）、`codex_limit::requirements_tests::a_recovery_with_the_resume_switched_off_frees_the_seat_and_types_nothing`（`Codex CLI`）。

## 実現

- [src-tauri/src/config/account.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config/account.rs) — `resume_notice` と既定
- [src-tauri/src/config.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config.rs) — 打つ時点の読み取り（`resume_notice_enabled`）
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 欄の表示と保存
- [src-tauri/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/claude_limit.rs)・[src-tauri/src/codex_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_limit.rs) — 切ったときの扱い
