# 起動オプション

## 目的

アカウントの起動オプションに、その人が CLI に足したいものだけを書けるようにし、アプリが足すものと合わせて実際に走る行を、書いている欄の隣で見せる。

## 要求

- **R-1 アカウントの属性** — 起動オプションはアカウントの属性であり、アカウントの窓で編集し、保存するまで保存しない。
- **R-2 人が足すものだけを書く** — 起動オプションは、その人が足したいものだけを書く欄である。CLI ごとの作法は種別が持ち、セッション id の渡し方もその一つである（種別 `Claude Code` の席には `--session-id {session_id}` が種別の側から載る）。
- **R-3 アプリが足すもの** — `Claude Code` と `CLI（汎用）` の起動の行へアプリが足すのは `--settings` の JSON 文字列である。部屋のサーバの承認（`enabledMcpjsonServers`）、起動しない兄弟の登録（`disabledMcpjsonServers`）、アカウントのキャラクターがそこに載る（`Claude Code` ではステータスラインと hook も載る）。承認するサーバの名前はアカウントとトピックの組ごとに異なり、`.mcp.json` の登録の鍵と同じ一つの値である（[部屋のサーバの登録](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-registration.md)、[他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md)）。アプリは channel のエントリを足さない。利用者が自分で書いた `--dangerously-load-development-channels` や `--channels` は、拒まず、書かれたまま載る。
- **R-4 二つ目の `--settings` を作らない** — 起動オプションに自分の `--settings` があり、アプリが足すもの（キャラクター・兄弟の登録）が無ければ、その行をそのまま使う。アプリが `--settings` を足す必要がある行に人の `--settings` があるときは、二つを並べずに起動を拒む。
- **R-5 走る行を見せる** — 実際に起動する行を、アカウントの窓の起動オプションの欄の隣に出す。表示は省略記号で切らずに折り返す。名前の欄を変えても表示は動かない（承認する名前はアカウント id から決まる）。表示は見出し「起動コマンドの詳細」の折りたたみに入れ、窓を開くたびに閉じた状態から始める。開けば全文が出る（#779）。
- **R-6 汎用の CLI と id** — 種別 `CLI（汎用）` にはセッション id の作法が無い。起動オプションに `{session_id}` を書けば、新しいセッションを始めるときにアプリが決めた UUID がそこへ入り、書かなければ id は配られない。
- **R-7 差し込みは一度だけ** — id の差し込みは行を組み立て終えてから一度だけ行う。種別が載せた置換子と人が書いた置換子は同じ一つの置換子である。既に id の置き場を持つ行（再開の行、自分でフラグを書いた行）へ、種別の側から二本目を足さない。
- **R-8 載せられない欄は落とす** — `cmd.exe` が反応する文字を持つ引数が一つでもあれば、起動オプションの欄ごと載せずに起動する。起動は止めない。アプリが足すもの（`--settings`・`--session-id`）は残る。落ちた欄にだけ `{session_id}` が在った起動には id を配らず、トピックにも記録しない。
- **R-9 端末を読まなくするフラグは拒む** — 起動の行に `--print`・`--input-format`・`--output-format` のどれかがあれば（`--output-format=…` の形も）、フラグを名指して起動を止める。種別 `Claude Code` の行では、`--print` の短い形の `-p` と、`-c` とまとめた形（`-cp`・`-pc`）も同じに拒む。`-dp` は `p` が `-d` の値なので拒まない。`Codex CLI` の `-p` は `--profile` であり、`CLI（汎用）` の `-p` は意味が分からないので、どちらも拒まない（#814）。黙って外さない。部屋の発言は端末へ打たれるので、端末の入力を読まない起動には何も届かない（[発言の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md) R-2）。

## 適用範囲

- 種別 `Claude Code` と `CLI（汎用）` の起動オプション。種別 `Codex CLI` の起動オプションの扱いは [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) と [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) が持つ。再開の行は [再開コマンド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-command.md) が持つ。
- 欄ごと落ちた起動（R-8）は、落ちたフラグの分だけ動きが変わる。`--dangerously-skip-permissions` を書いていた席は、その起動だけ許可の確認で止まる。

## 合格条件

- **R-2** — 種別 `Claude Code` のアカウントの起動の行に `--session-id <UUID>` が一つだけ載る。
- **R-3** — 人が書いた channel の旗はそのまま行に残り、アプリの channel は足されない。
- **R-4** — キャラクターを持つアカウントの起動オプションに `--settings` を書くと、起動が拒まれる。
- **R-6** — `CLI（汎用）` の起動オプションに `--session-id={session_id}` と書くと、そこに UUID が入る。
- **R-8** — `--add-dir C:/Program(1)` を書いたアカウントは起動し、行にはその人のオプションが無く、`--settings` と `--session-id` は残る。
- **R-9** — 起動オプションに `--print` を書いたアカウントの起動と、`-p` を書いた種別 `Claude Code` のアカウントの起動が、フラグの名前を出して止まる。

## 確認方法

- **R-2** — `mcp-config` の `the_claude_code_kind_hands_over_the_session_id_itself`、`a_kind_naming_no_cli_is_handed_nothing_of_the_apps`、`the_conventions_take_their_own_argument_back_out_of_the_options`。
- **R-3** — `mcp-config` の `the_launch_approves_its_own_room_server`、`a_sibling_registration_is_named_as_one_this_launch_does_not_start`、`a_declared_character_rides_in_settings_json`、`one_line_carries_the_room_and_the_character_together`、`a_channel_flag_is_the_persons_own_and_is_neither_refused_nor_added`。
- **R-4** — `mcp-config` の `a_line_with_its_own_settings_and_nothing_else_to_declare_is_left_alone`、`settings_written_by_hand_is_visible_to_the_caller`。
- **R-5** — `tests/account-requirements.browser.test.mjs`「launch-options R-5: the line that would run stands under the options, folded under 起動コマンドの詳細, whole and wrapped when opened, and holds still while the name is edited」。出す行が実際の起動の行と同じことは `src-tauri` の `claude_requirements_tests::a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings`。
- **R-6** — `mcp-config` の `a_session_id_is_substituted_wherever_the_account_wrote_it`、`a_session_id_is_substituted_inside_one_argument_too`、`options_with_no_placeholder_declare_no_session_id`、`options_naming_the_placeholder_declare_a_session_id`。
- **R-7** — `mcp-config` の `a_line_that_already_names_the_flag_is_not_given_a_second_one`。
- **R-8** — `mcp-config` の `launch_options_the_line_cannot_carry_are_left_off_whole_and_the_launch_stands`、`what_the_console_acts_on_is_refused_and_what_it_reads_as_written_is_not`。
- **R-9** — `mcp-config` の `rejects_flags_that_stop_the_terminal_being_read`、`rejects_an_incompatible_flag_written_with_an_equals_sign`、`rejects_the_short_print_flag_on_a_claude_code_line_only`、`accepts_arguments_that_do_not_touch_that_axis`。種別 `Claude Code` の席の起動が `-p` で止まることは `src-tauri` の `claude_requirements_tests::a_launch_that_cannot_stand_is_refused_by_name_before_the_seat_is_taken`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 行の組み立て（`launch_args`・`settings_launch_args`）、id の差し込み（`substitute_session_id`）、載せられる形の判定（`carried_launch_options`・`console_safe`）、拒む旗（`reject_incompatible_flags`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動とプレビュー
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 起動オプションの欄と走る行の表示
