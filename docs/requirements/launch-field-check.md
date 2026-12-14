# 起動の行に載せられない値

## 目的

人が書いた値（キャラクター・起動オプション・コマンド・再開コマンド）が Windows の起動の行を途中で切ったり、引用の外へはみ出したりしないようにする。載せない値があるときは、落としても起動が成り立つものだけを落とし、そのことを保存の前に言う。

## 要求

- **R-1 判定は二つ** — 判定はアプリが書いた値か人が書いた値かで分ける。キャラクターは `--settings` の JSON の文字列値であり、アプリ自身の値と同じ集合（`line_safe_text`：ASCII の英数字・空白・`/ : . _ -`）で判定する。起動オプション・コマンド・再開コマンドは人が打つコマンドラインであり、`cmd.exe` が反応する文字 `& | < > ^ ( ) "` と制御文字だけを断る（`console_safe`）。判定はアプリの側の一か所が持ち、画面は同じ判定を二つ目として持たない。
- **R-2 落とせるものは落として起動する** — 載せられないキャラクターは宣言されなかったものとして起動し（[Claude Code の席のキャラクター](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-character.md) R-6）、載せられない起動オプションは欄ごと落として起動する（[起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md) R-8）。値の中から文字を抜いて載せることはしない。
- **R-3 コマンドは拒む** — コマンドが載せられなければ、起動そのものを拒み、理由（載せられない文字）を画面に出す。
- **R-4 再開コマンドは拒む** — 再開の行が載せられなければ、その起動を行わない（[再開コマンド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-command.md) R-5）。
- **R-5 窓が保存の前に言う** — アカウントの窓は、起動する種別の欄を書いている最中に、どの欄が起動時にどうなるか（キャラクターは既定で立つ、起動オプションは欄ごと載らない、コマンドは起動できない、再開コマンドでは戻れない）を出す。保存は止めない。拒む側の権限は起動の時の判定にある。

## 適用範囲

- 種別 `Claude Code` と `CLI（汎用）` の起動の行。種別 `Codex CLI` の起動オプションは落とさずに起動を拒む（[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)）。再開コマンドの欄を判定するのは `CLI（汎用）` だけである。

## 合格条件

- **R-1** — `C:\tools\cli.exe --session-id={session_id}` は載り、`--add-dir C:/Program(1)` は載らない。
- **R-3** — コマンドに `&` を含むアカウントは起動を拒まれ、載せられない文字を挙げた理由が画面に出る。
- **R-5** — キャラクター欄に日本語の名前を書くと、窓に既定で立つことが出て、保存はできる。

## 確認方法

- **R-1** — `mcp-config` の `what_the_console_acts_on_is_refused_and_what_it_reads_as_written_is_not`、`a_character_the_line_cannot_carry_is_not_carried_and_the_launch_stands`。
- **R-2** — `mcp-config` の `launch_options_the_line_cannot_carry_are_left_off_whole_and_the_launch_stands`。
- **R-3** — `src-tauri` の `claude_requirements_tests::a_launch_that_cannot_stand_is_refused_by_name_before_the_seat_is_taken`。理由が画面に出ることは `tests/account-panel.browser.test.mjs`「account-panel R-7: the note says （あなた）, 起動中 while the process lives but is not in the roster, 未起動, 終了, or 起動失敗 with its reason until the next 開始, and the seat's activity word once it is in the room」。
- **R-4** — `src-tauri` の `claude_requirements_tests::a_seat_with_no_way_back_starts_fresh_and_one_the_line_cannot_carry_does_not_start`。
- **R-5** — `tests/account-requirements.browser.test.mjs`「launch-field-check R-5: while the fields of a launched kind are written, the form says what a launch would do with each, and saves them」。欄ごとの判定は `src-tauri` の `session::seat_requirements_tests::the_form_is_told_of_the_one_field_the_line_cannot_carry`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 判定（`line_safe_text`・`console_safe`・`carried_launch_options`・`declared_character`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — コマンドと再開コマンドの拒否、窓への答え（`launch_field_report`）
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 窓の知らせ（`refreshDialogNotice`）
