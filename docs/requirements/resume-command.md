# 再開コマンド

## 目的

トピックを開き直したとき、席がそのトピックで持っていたセッションへ、出ていったときと同じ CLI・同じ起動オプションで戻れるようにする。戻れないときに、戻ったつもりで新しいセッションを立てない。

## 要求

- **R-1 一行の形** — 再開コマンドは `{session_id}` を含む一行であり、先頭の語が command になる（例 `claude --resume {session_id}`）。トピックがアカウントごとのセッション id を持ち、再開のときにそこへ差し込む。分け方は起動オプションと同じ規則である。
- **R-2 戻り方はまず種別が持つ** — CLI を名指す種別はその CLI の戻り方を作法として持ち、再開コマンドの欄を出さない。欄を持つのは `CLI（汎用）` であり、アプリが答えを持たない起動はそこで人が書く。
- **R-3 起動オプションを載せる** — CLI を名指す種別では、再開の行にもアカウントの起動オプションを、戻り方の語（`--resume {session_id}`）の後ろに載せる。載せ方は新規の起動と同じ規則であり、載せられない値を持つ起動オプションは欄ごと落ちて、戻り方の語は残る。判定は戻り方の語と合わせる前に起動オプションだけに行う。種別の作法が id を渡すための旗（`--session-id`）は載せない。`CLI（汎用）` では足さない。
- **R-4 空は通常の状態** — 再開の行が無い・トピックに id が無いときは、アカウントは開き直したトピックへ新規のセッションとして着席し、要ることは `read_room_history` で自分から引く。resume を持たない CLI も同じである。
- **R-5 載せられなければ拒む** — 再開の行そのものが Windows の起動の行に載せられない文字（`& | < > ^ ( ) "`）を持つときは、その起動を行わない。起動オプションのように落として起動する形は採らない。

## 適用範囲

- 種別 `Claude Code` と `CLI（汎用）` の再開。種別 `Codex CLI` の再開は [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) R-9 と [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) が持つ。

## 合格条件

- **R-1** — `claude --resume {session_id}` の再開で、トピックが持つ id が `{session_id}` に入る。
- **R-3** — `--dangerously-skip-permissions` を起動オプションに持つ `Claude Code` のアカウントの再開の行に、その旗が `--resume <id>` の後ろに載り、`--session-id` は載らない。載せられない起動オプションを持つアカウントの再開の行は `--resume <id>` だけになる。
- **R-5** — 再開の行に `&` を含む汎用の CLI のアカウントは、新規のセッションを立てずに起動を拒む。

## 確認方法

- **R-1** — `mcp-config` の `the_resume_line_of_a_kind_names_where_the_id_goes`、`a_session_id_is_substituted_wherever_the_account_wrote_it`。
- **R-2** — `mcp-config` の `an_account_with_a_way_back_of_its_own_keeps_it_and_the_generic_kind`、`an_account_with_its_own_way_back_keeps_every_field_it_arrived_with`。
- **R-3** — `mcp-config` の `a_resume_line_carries_the_accounts_launch_options`、`a_resume_line_does_not_carry_the_session_id_flag`、`options_the_line_cannot_carry_cost_the_options_not_the_resume`。
- **R-4** — `src-tauri` の `claude_requirements_tests::a_seat_with_no_way_back_starts_fresh_and_one_the_line_cannot_carry_does_not_start`。
- **R-5** — `src-tauri` の `claude_requirements_tests::a_seat_with_no_way_back_starts_fresh_and_one_the_line_cannot_carry_does_not_start`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 再開の行（`resume_launch_args`）と置換
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 再開か新規かの選択と、載せられない再開の拒否
