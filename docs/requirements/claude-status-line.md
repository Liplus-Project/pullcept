# Claude Code の席のステータスライン

## 目的

Claude Code の席が何を使って走っているか（モデル・エフォート・5 時間と週次の枠・コンテキスト）を、端末の出力を読まずにアプリへ届ける。値の出所は CLI が構造化して渡すステータスラインの JSON であり、届いた値は参加者パネル（[セッションの値と使用率](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-facts.md)）・「制限中」（[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-3）・`my_usage`（[席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-usage.md)）が使う。

## 要求

- **R-1 起動の行に載せる** — 起動の行の `--settings` に Claude Code の `statusLine` を載せる。コマンドは `<Node.js> <スクリプト> <アドレス>` の三語だけであり、Node.js はサイドカーを走らせるもの（インストール版は同梱の `node.exe`、開発用のフォルダーは `node`）、スクリプトは pullcept が持つ `status.mjs`（インストール版は `sidecar/status.mjs`、開発用のフォルダーは `sidecar/src/status.mjs`）である（#699）。
- **R-2 載せる席** — 種別 `Claude Code` の席にだけ載せる。種別 `CLI（汎用）` の席には載せない。起動オプションに自前の `--settings` があり、[部屋のサーバの登録](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-registration.md) R-9 で行をそのまま使う席にも載せない。
- **R-3 載せられなければ載せない** — Node.js とスクリプトのパスは引用せずに載せる。Windows で行を走らせるのは Git Bash か（無ければ）PowerShell であり、両方が同じに読む引用の形は無いためである。パスは `\` を `/` に直し、ASCII の英数字と `/ : . _ - ~` だけ（`~` は先頭に置かない。`line_word`）で書けるときだけ載せる。書けないパス（空白・`(`・ASCII 外の文字を含む。インストール先の `C:/Program Files/…` やユーザー名の入った `%LOCALAPPDATA%` など）は、Windows の短い名前（8.3 形式、`C:/PROGRA~1/…`）に直して載せる（#699）。アドレスは ASCII の英数字と `/ : . _ -` だけで書ける（`line_safe_word`）ときだけ載せる。短い名前も無いとき、通らない語があるとき、部屋のポートがまだ無いときは、ステータスラインを載せずに起動する。起動は止めない。
- **R-4 アドレス** — アドレスは部屋のポートの `http://127.0.0.1:<港>/hooks/status/<トピック>/<アカウント>` であり、席は起動が名指す。二つの id はパスの区分として置き、`cmd.exe` が反応する文字が出ないよう percent encode する。クエリは持たない。
- **R-5 トークンはヘッダで** — スクリプトは `Authorization: Bearer <部屋のトークン>` を付けて POST する。トークンは起動した子の環境（`PULLCEPT_ROOM_TOKEN`）から読み、行には載せない。トークンの合わない要求は `401` で断り、何も変えない。
- **R-6 今の起動の報告だけを取る** — スクリプトは起動ごとの印（`PULLCEPT_CLAUDE_LAUNCH`）を `X-Pullcept-Claude-Launch` ヘッダで添える。アプリは、印がその席の今の起動のものであり、本文の `session_id` がその席の今の会話（起動の会話か、[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) R-13 で移った先）であるときだけ報告を取る。前の起動の報告は取らない。別の会話を名乗る今の起動の報告は最後の一つだけを控え、その会話へ移ったときに取る（CLI はステータスラインと `SessionStart` の hook を並べて走らせ、ステータスラインが先に着くことがあるため）。控えが無ければ、移った席のコンテキストの欄は次の報告まで「—」になる。
- **R-7 送るのは JSON そのもの** — スクリプトは CLI から stdin で受け取った JSON（1 MiB まで）をそのまま送り、アプリが欄を読む。送るのは 2 秒までで、待たずに端末のバーへ一行を返す。
- **R-8 バーは必ず描く** — スクリプトは、アプリが閉じていても、JSON が読めなくても、端末に一行を返す。一行は届いた値を `·` でつないだもの（モデル、エフォート、`5h N%`、`7d N%`、`ctx N%`）で、無い値は書かず、何も無ければ `pullcept` と書く。
- **R-9 読む欄** — アプリは届いた JSON から次を読む。

  | 欄 | JSON の出所 |
  |---|---|
  | モデル | `model.display_name`。無ければ `model.id` |
  | エフォート | `effort.level` |
  | 5 時間 | `rate_limits.five_hour.used_percentage` |
  | 週次 | `rate_limits.seven_day.used_percentage` |
  | コンテキスト | `context_window.used_percentage` |
  | 5 時間・週次のリセット | `rate_limits.five_hour.resets_at` / `rate_limits.seven_day.resets_at`（Unix 秒。`epoch_seconds`） |

- **R-10 無い欄は無いまま** — 見つからない欄は 0 にせず、無いものとして画面へ渡す。JSON として読めない本文は何も変えず、パネルは前の値のままである。
- **R-11 ログイン欄はファイルから** — パネルの「ログイン」欄は、ステータスラインではなく CLI のログイン情報のファイルから出す。その席の設定ディレクトリ（`CLAUDE_CONFIG_DIR`、アプリの環境、`~/.claude` の順）の `.claude.json` を読み、既定の `~/.claude` だけはホームの `~/.claude.json` を読む。読むのは `oauthAccount` の `accountUuid` と、表示名としてのメールアドレス（`emailAddress`。無ければ `displayName`）だけである。報告が届くたびにファイルの更新時刻を見て、変わったときだけ読み直す。`CLAUDE_CONFIG_DIR` を持たない席どうしは同じファイルを読むので、同じログインとして出る。
- **R-12 更新は席が動いたときだけ** — 値はステータスラインが走ったとき（セッションの開始、アシスタントの発言、`/compact` の完了、許可モードの変更など CLI が決める時点）にだけ変わる。止まっている間とセッションが終わった後は最後の値のまま残す。席の見張りは、端末が走っている間、最後の値を毎秒画面へ送り直し、再読み込みした画面もそれを受け取る。値は起動の端末の id を持ち、画面はその席の今の端末の値だけを採る。
- **R-13 利用者のステータスラインは出ない** — `statusLine` は `--settings` の層が丸ごと勝つため、このアプリから起動した席では利用者が書いたステータスラインは出ない。二つを合成しない。

## 適用範囲

- 種別 `Claude Code` の席。種別 `Codex CLI` の席の同じ値は [Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md) が持つ。値の見せ方は [セッションの値と使用率](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-facts.md) が持つ。
- CLI がステータスラインを走らせる時点と、JSON の欄名は Claude Code の公式 docs による。CLI が欄を改名すれば、その欄は「—」になる。5 時間と週次の欄なら、使用率から読む「制限中」も出なくなる。受け入れた範囲である。
- 自前の `--settings` をそのまま使う席（R-2）では、五つの欄は「—」のままで、使用率から読む「制限中」も出ない。受け入れた範囲である。
- `rate_limits` は claude.ai の Pro / Max の契約でなければ届かず、`effort` はその欄を持たないモデルでは届かない。契約が在っても、最初の API の応答までは `rate_limits` が届かず、セッションの始めは `context_window.used_percentage` が null のことがある。そのときの欄は「—」である。

## 合格条件

- **R-1**・**R-4** — `Claude Code` の起動の行の `--settings` に、`<Node.js> <…>/status.mjs http://127.0.0.1:<港>/hooks/status/<トピック>/<アカウント>` が載る。
- **R-2** — `CLI（汎用）` の起動の行に `statusLine` が載らない。
- **R-3** — 空白や `(` を含むパスは、8.3 形式の語に直して載るか、直せなければステータスラインの無い行で起動する。
- **R-6** — 同じ席を起動し直した後に前の起動から届いた報告は、パネルを変えない。
- **R-8** — アプリが聞いていないとき、JSON でない入力のときも、バーに一行が出る。無い値はバーに書かれない。
- **R-10** — 届いた報告に `effort` が無ければ、エフォートの欄が「—」になる。
- **R-12** — 画面を再読み込みすると、次の報告を待たずに値が戻る。

## 確認方法

- **R-1** — `mcp-config` の `the_status_line_rides_in_settings_and_names_the_script_and_the_seat`、`the_status_line_runs_on_the_node_the_app_ships_written_as_a_line_word`。
- **R-2** — `mcp-config` の `a_kind_naming_no_cli_is_handed_nothing_of_the_apps`、`a_line_left_alone_for_its_own_settings_carries_no_status_line_either`。
- **R-3** — `mcp-config` の `a_script_path_that_cannot_be_written_onto_the_line_carries_no_status_line`、`a_status_line_command_carries_nothing_a_shell_on_the_way_acts_on`、`the_whole_settings_argument_carries_nothing_cmd_exe_acts_on`、`a_line_word_takes_a_tilde_inside_a_path_and_nothing_else_more`。8.3 形式への変換は `src-tauri` の `session::seat_requirements_tests::a_path_with_a_space_goes_on_the_line_as_its_short_name`。
- **R-4** — `mcp-config` の `the_status_hook_address_carries_nothing_a_windows_shell_acts_on`、`the_status_line_names_the_seat_it_was_launched_for`、`a_target_that_is_not_the_status_hook_names_no_seat`。
- **R-5** — `src-tauri` の `claude_requirements_tests::a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings`（トークンが環境にだけ在ること）、`claude_requirements_tests::a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one`（`401`）。
- **R-6** — `mcp-config` の `missing_transcript_preserves_reporters_and_can_be_adopted_later`（印と会話の id の照合）。会話が移ったときは `src-tauri` の `claude_limit::requirements_tests::a_seat_that_goes_on_in_a_copy_is_read_there_and_comes_back_there`。
- **R-7**・**R-8** — `sidecar/test/status-line.test.mjs`「the session's own JSON reaches the seat's address, and one line reaches the bar」「a value the CLI did not send is left out rather than drawn blank」「the bar is drawn even when nothing is listening」「input that is not JSON still goes over, and still draws a line」。
- **R-9** — `mcp-config` の `a_reset_time_is_read_as_unix_seconds`。ほかの欄は `src-tauri` の `claude_requirements_tests::a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one`。
- **R-10** — `src-tauri` の `claude_requirements_tests::a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one`。
- **R-11** — `mcp-config` の `login_file_sits_beside_the_config_directory`、`login_reads_id_and_email_then_display_name`。
- **R-12** — 送り直しは `src-tauri` の `claude_requirements_tests::a_status_report_is_read_field_by_field_kept_and_repeated_until_the_next_one`。受け取る画面の側は `sidecar/test/claude-limit-ui.test.mjs`「reloaded views accept the current PTY snapshot and reject delayed old-launch stats」。
- **R-13** — 合成しないこと（利用者のステータスラインを行へ写さず、ファイルも変えないこと）は `src-tauri` の `claude_requirements_tests::a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings`。`--settings` の層が勝つことは未（CLI の挙動で、CI に CLI は無い）。

## 実現

- [sidecar/src/status.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/status.mjs) — ステータスラインのコマンド
- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — アドレス（`status_hook_url`・`parse_status_hook_target`）、コマンド（`status_line_command`）、載せる条件（`SeatReport`・`settings_launch_args`）
- [crates/mcp-config/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_limit.rs) — 報告の照合（`reporter_matches`）、ログインのファイル（`login_file`・`login`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 受け口と欄の読み取り（`SessionStats::read`）
- [src-tauri/src/claude_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/claude_limit.rs) — 席の見張りと送り直し
