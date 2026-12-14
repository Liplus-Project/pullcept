# Claude Code の席の hook

## 目的

Claude Code の席が今していること（ツール・許可待ち・サブエージェント・ターンの区切り）を、端末の文字を読まずにアプリへ届ける。届いた出来事から決める語は [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-6 が、許可待ちに部屋から答えることは [許可の確認](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/permission-prompts.md) が持つ。

## 要求

- **R-1 載せる hook** — 起動の行の `--settings` の `hooks` に、http 型の hook を八つ載せる。`PreToolUse`・`PostToolUse`・`PostToolUseFailure`（ツール）、`PermissionRequest`（許可待ち）、`SubagentStart`・`SubagentStop`（サブエージェント）、`Stop`・`UserPromptSubmit`（ターンの区切り）である。matcher は付けず、すべてのツール・すべての種類のエージェントで発火させる。同じ `hooks` には利用上限の知らせの `StopFailure`（matcher `rate_limit`、`/hooks/claude-limit/<トピック>/<アカウント>` へ送る）も載る。
- **R-2 形** — どれも `type: "http"` で、ヘッダは `Authorization: Bearer ${PULLCEPT_ROOM_TOKEN}` と `X-Pullcept-Claude-Launch: ${PULLCEPT_CLAUDE_LAUNCH}` である。二つの変数は `allowedEnvVars` に挙げ、CLI が子の環境から解決する。行に載るのは変数の名前だけで、値は載らない。
- **R-3 宛先** — 宛先は部屋のポートの `/hooks/activity/<出来事>/<トピック>/<アカウント>` であり、出来事の種類はパスで分ける。席の名指し方と、`cmd.exe` が反応する文字を置かないことは [Claude Code の席のステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md) R-4 と同じである。R-1 の八つ以外の出来事の名前のパスは `404` で答える。
- **R-4 短く待たせる** — CLI は http 型の hook の返事を待つため、timeout は 5 秒とし、アプリは本文を読んで様子を変えたらすぐ `200 {}` を返す。`{}` は何も決めない返事である。様子を変えてから答えるため、一つのツールの始まりと終わりの順は入れ替わらない。
- **R-5 許可待ちだけは長く** — `PermissionRequest` だけは timeout を 190 秒とし、部屋の答えを最長 180 秒待つ（[許可の確認](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/permission-prompts.md)）。
- **R-6 今の起動の出来事だけを数える** — アプリは、ヘッダの印がその席の今の起動のものであり、本文の `session_id` がその起動の会話であるときだけ、出来事を席の様子に数える。JSON として読めない本文は、この確かめを通らず数えない。答え（`200 {}`）はどの場合も返す。
- **R-7 本文から読むもの** — 本文から読むのは `hook_event_name`・`tool_use_id`・`tool_name`・`agent_id`・`agent_type` と、`Stop` の `background_tasks` の各要素の `type`、それに R-6 の `session_id` だけである。`PermissionRequest` ではカードのために `tool_input`・`mcp_server.name`・`permission_suggestions` も読み、画面へ渡して待ちが終われば捨てる。それ以外の中身（`tool_response`・`prompt`・`last_assistant_message` など）は読まず、保存もしない。`hook_event_name` がパスの出来事と違う本文は読まない。
- **R-8 本文は 4 MiB まで** — 本文は 4 MiB（`HOOK_BODY_MAX`）で読み切りをやめ、残りも読んで捨ててから答える。送っている途中の要求を閉じない。
- **R-9 起動ごとの様子** — 席ごとの様子は（トピック, アカウント）を鍵に、その起動の端末の id と一緒に持つ。同じ席を起動し直せば新しい端末の id で空の様子から始め、前の起動の残りを言わない。走っている端末の無い席への hook は持たない。画面に出す語が変わったときだけ `seat-activity` の事象を送る。事象の形は app-server 方式の Codex の席と同じで、`connected` は常に true、`thread_status` は常に null である。
- **R-10 端末に打たれた答えのキー** — hook のほかに一つだけ、人が画面の端末の欄に打ったキーを使う。答えのキー（Enter・Esc・数字・`y` / `n`）が打たれたことだけを読み、打った文字は持たない。部屋の発言をアプリが打ち込む経路は数えない。
- **R-11 載せる席** — 載せる席はステータスラインと同じである（[Claude Code の席のステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md) R-2・R-3）。ステータスラインが載らない行には hook も載らない。
- **R-12 利用者の hooks は消さない** — `hooks` は設定の層をまたいで足し合わされるため、利用者の hooks はそのまま働く。

## 適用範囲

- 種別 `Claude Code` の席。`disableAllHooks` が効く環境では hook が届かず、その席は端末の出力と沈黙から決める語だけを出す（[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-1〜R-3）。受け入れた範囲である。
- `StopFailure` の知らせの扱いは [Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) が持つ。

## 合格条件

- **R-1**・**R-2** — `Claude Code` の起動の行の `hooks` が R-1 の九つの鍵だけを持ち、どれも http 型で、トークンの値を含まない。
- **R-3** — 宣言していない出来事の名前のパスへの POST は `404` を受け、席の様子は変わらない。
- **R-5** — `PermissionRequest` の timeout だけが 190 秒で、他は 5 秒である。
- **R-6** — 同じ席を起動し直した後に前の起動から届いた hook は、席の様子を変えない。
- **R-7** — `PreToolUse` の `tool_input` に書かれたコマンドが、語にも一行にも出ない。
- **R-9** — 起動し直した席の様子が、前の起動のツールを言わない。

## 確認方法

- **R-1**・**R-2**・**R-5** — `mcp-config` の `a_claude_code_line_declares_only_the_activity_http_hooks`。
- **R-3** — `mcp-config` の `the_activity_address_names_the_event_and_the_seat`、`a_target_that_is_not_a_declared_event_names_nothing`。
- **R-4** — `src-tauri` の `claude_requirements_tests::a_hook_is_answered_after_the_state_it_changed_and_a_relaunch_starts_from_nothing`。
- **R-6** — `mcp-config` の `missing_transcript_preserves_reporters_and_can_be_adopted_later`（印と会話の id の照合）。
- **R-7** — `mcp-config` の `a_tool_shows_its_name_and_never_its_input`、`a_body_naming_another_event_is_not_read`。
- **R-8** — `src-tauri` の `claude_requirements_tests::a_hook_is_answered_after_the_state_it_changed_and_a_relaunch_starts_from_nothing`。
- **R-9** — `mcp-config` の `the_reporter_sends_each_change_once_in_the_codex_seats_shape`。起動し直しで空から始めることは `src-tauri` の `claude_requirements_tests::a_hook_is_answered_after_the_state_it_changed_and_a_relaunch_starts_from_nothing`。
- **R-10** — `mcp-config` の `an_answer_typed_into_the_terminal_drops_the_wait_and_claims_nothing`、`moving_in_the_prompt_answers_nothing`。
- **R-11** — `mcp-config` の `a_line_left_alone_for_its_own_settings_carries_no_status_line_either`、`a_kind_naming_no_cli_is_handed_nothing_of_the_apps`。
- **R-12** — 利用者の設定のファイルを変えず、hooks を止める設定を行に載せないことは `src-tauri` の `claude_requirements_tests::a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings`。層をまたいで足し合わされることは未（CLI の挙動で、CI に CLI は無い）。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 載せる hook（`activity_hook_settings`・`ACTIVITY_HOOK_EVENTS`）、宛先（`activity_hook_url`・`parse_activity_hook_target`）
- [crates/mcp-config/src/hook_activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/hook_activity.rs) — 本文の読み方と語の決め方
- [crates/mcp-config/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_limit.rs) — 印と会話の id の照合（`reporter_matches`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 受け口（`read_hook`、`HOOK_BODY_MAX`）
- [src-tauri/src/hook_activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/hook_activity.rs) — 席ごとの様子（`HookSeats`）と `seat-activity` の事象
- [src-tauri/src/pty.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/pty.rs) — 端末に打たれたキー（`write_pty`）
