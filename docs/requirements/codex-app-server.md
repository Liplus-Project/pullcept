# Codex の席を app-server 経由で起動する

## 目的

Codex の席を、アプリが立てた app-server の上に本物の TUI を繋ぐ形で起動し、会話 id・キャラクター・席の様子を起動の時点からアプリが持てるようにする。server はその席の物であり、席が閉じれば必ず止まる。

## 要求

- **R-1 標準の方式** — 種別 `Codex CLI` の標準の起動は app-server 方式である。新規のアカウントと、`codex_app_server` を持たない設定では有効になり、明示に保存した `false`（hook 方式）と `true` は保つ。他の種別から `Codex CLI` に変えたときも有効になる。アカウントの窓では種別が `Codex CLI` のときだけ「app-server 方式」の欄が出る。編集・保存・プレビュー・起動は同じ選択を使い、走っている席は切り替えても変わらない。他の種別の起動は変えない。
- **R-2 一つの席に一つの server** — 席ごとに app-server を一つ立て（`app-server --listen ws://127.0.0.1:0`）、待ち受けの港は server が標準出力に書く `listening on:` の行から読む。部屋の MCP の定義と部屋の変数は、[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) R-2・R-3 と同じものを server の行と環境に置く。アプリは server に繋いで `initialize`・`hooks/list`・`thread/start`（再開なら `thread/resume`）を送り、端末では `codex resume <会話 id> --remote ws://127.0.0.1:<港> --remote-auth-token-env PULLCEPT_CODEX_REMOTE_TOKEN` を起動する。TUI は自分で会話を始めない。
- **R-3 認証** — 認証の無い server は立てない。トークンは起動のたびに新しく作り（UUID v4 二つ）、server には sha256 の digest だけを渡す（`--ws-auth capability-token --ws-token-sha256 <digest>`）。トークンは argv・設定・プレビューに載せず、端末には環境変数 `PULLCEPT_CODEX_REMOTE_TOKEN` で渡し、行にはその名前だけが載る。アカウントの環境変数はこの名前を上書きできない。待ち受けは `127.0.0.1` だけである。
- **R-4 キャラクターは会話の引数で** — キャラクターは `thread/start` と毎回の `thread/resume` の `developerInstructions` で渡し、hook では渡さない。file mode では helper の `hook` を hook と同じ入力と環境で一度だけ走らせて本文を受け取り、UTF-8 の長さと sha256 が `resolve` の metadata と合わなければ配らずに起動を止める。二重に配らないため、その席の server でだけ Li+ の output style の SessionStart handler を `-c hooks.state={'<鍵>'={enabled=false}}` で止める（鍵は native の `hooks/list` が返した一つだけ）。会話を作る前に `hooks/list` を読み直し、その鍵が `enabled: false` で並び、`codex-output-style.py` を呼ぶ有効な SessionStart hook が残っていないことを確かめ、残っていれば起動を止める。`hooks.json`・`config.toml` は書き換えない。Li+ の他の hook は止めない。
- **R-5 指示の合成** — `developerInstructions` は、利用者の共通の指示、検証したキャラクターの本文、部屋の一文の順に、間に空行を置いて合成する。共通の指示は [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) R-7 の読み取りで得て、空なら足さず、読み取りに失敗すれば起動・再開を止める。キャラクターの本文の改行と bytes は変えない。照合はキャラクターの本文だけに行う。部屋の一文は Claude Code の席が受け取るものと同じ関数（`room_system_prompt`）で作る。キャラクターの無い席（persona が無効・未選択）でも、共通の指示を先頭に置き、その後に部屋の一文を足す。
- **R-6 会話 id と最初の印** — 会話 id は `thread/start` の答えから取り、その場でトピックに記録する。この席では `codex-session.mjs` を登録せず、server の環境に `PULLCEPT_NATIVE_URL` を置かない。server の環境の `PULLCEPT_LAUNCH_ID` は部屋の MCP の起動の照合のためだけにある（[起動とサイドカーの対応](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sidecar-admission.md)）。新しい会話には `thread/inject_items` で developer の発言を一つ、`Pullcept opened this conversation as a seat in a room. Room posts arrive as user input.` と記録する。`turn/start` は使わない。
- **R-7 起動オプションの行き先** — 起動オプションは行き先のある物だけを受け、行き先の無い物は省かずに起動を止める（プレビューと起動の前に同じ判定）。
  - 会話へ（`thread/start`・`thread/resume` の引数）：`-m`／`--model`、`-a`／`--ask-for-approval`（`untrusted`・`on-request`・`never`）、`-s`／`--sandbox`（`read-only`・`workspace-write`・`danger-full-access`）、`--yolo`（`--dangerously-bypass-approvals-and-sandbox`。承認 `never` と sandbox `danger-full-access`）、`-c model=…`・`-c approval_policy=…`・`-c sandbox_mode=…`・`-c model_reasoning_effort=…`。旗は同じ項目の `-c` より強い。
  - server の行へ：それ以外の `-c`（`tui.*` を除く）、`--enable`、`--disable`。
  - 端末の行へ：`-c tui.*`、`--no-alt-screen`。人が画面の方式を選んでいなければ `--no-alt-screen` を足す。
  - `-C`／`--cd`：作業ディレクトリとして読み、行には載せない。
  - それ以外（`-p`／`--profile`、`--search`、`-i`、`--oss` など）：起動を止める。
- **R-8 答えの照合** — server の答えに入る model・承認・sandbox・effort を渡した値と照らし、違えば起動を止める。
- **R-9 server を必ず止める** — 席の端末が終われば（席ごとの見張りが 500 ms ごとに見る）server を木ごと止める。全端末を閉じるときとアプリのイベントループの終わりに全部の server を止める。server は作った直後に `KILL_ON_JOB_CLOSE` の job object に入り、アプリのプロセスが消えれば OS が木ごと止める（Windows）。起動の途中や端末の起動で失敗したときは、作った会話を `thread/delete` で消してから server を止める。
- **R-10 プレビュー** — アカウントの窓のプレビューは、方式・server の行・端末の行を出す。起動の時に決まるトークンの digest・港・会話 id は `<sha256>`・`<port>`・`<会話 id>` の印で示す。部屋の一文は「部屋のルール（developerInstructions のキャラクターの後）」として本文を出す。
- **R-11 ファイルの無い hook の登録を外す** — 席の起動で、作業ディレクトリの `hooks.json` に以前の hook 方式が残した `codex-session.mjs` の SessionStart の登録があり、指す Node.js かスクリプトのファイルが無ければ、その登録を外す。ファイルがある登録と、指す先を読み取れない登録は残す。残った `codex-session.mjs` は、server の環境に `PULLCEPT_NATIVE_URL` が無いので、何も送らずに終わる。他の hook とその信頼には触れない。信頼は並びの位置に結び付くので、後ろに他の登録があるときは、その場所を空の登録（`{"hooks":[]}`）にして位置を保つ。外す登録が無ければファイルを書き直さず、フォルダーも作らない。`.codex` が `CODEX_HOME` そのもののときは触れない。外せなくても起動は止めない。

## 適用範囲

- app-server 方式を選んだ種別 `Codex CLI` の席の、席ごとの server での起動と再開。スマホからの接続は [Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md)、共有の Codex 接続の所有と認証は [共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) と [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md) が持つ。server の知らせから描く席の様子は [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) が持つ。
- hook 方式で始めた会話を app-server 方式で再開すると（逆も）、前の方式で配った本文が会話の記録に残ったまま、新しい方式の本文が加わる。同じ方式の再開では起きない。記録から前の本文を消す手段が Codex に無いため、受け入れた範囲である。避けるには新しいトピックで始める。
- アプリは席が閉じるまで会話の購読者として server に繋がったままである。承認の問い合わせは購読者全員に届いて最初の答えが勝つが、アプリは答えずに読み流し、答えるのは端末である。server が知らせを送る先は、アプリの接続の分だけ一つ多い。
- server の `cmd.exe` が job object に入る前に CLI を起動していれば、その CLI は job の外にあり、アプリのプロセスが強制終了されたときに OS に止められない。端末の見張りとアプリの終わりの止め方（木ごとの `taskkill`）は job の内外を問わず働く。
- 標準の方式を app-server にしても、Codex のアプリとの共存や登録の競合は解決しない。
- 共通の指示の読み取り（R-5）は、プレビュー・起動・再開のたびに CLI を二回走らせるため、その分だけ待つ。

## 合格条件

- **R-1** — `codex_app_server` を持たない旧いアカウントは app-server 方式で起動し、`false` を保存したアカウントは hook 方式で起動する。
- **R-3** — server の行・端末の行・プレビューにトークンの値が無い。
- **R-4** — キャラクターを変えた後の再開が新しい本文で始まる。止めたはずの style hook が有効のままなら起動しない。
- **R-5** — キャラクターの無い席でも、その人の共通の指示が消えない。
- **R-7** — `--search` を書いた席は起動せず、理由が出る。`-c tui.alternate_screen=always` は端末の行にだけ載る。
- **R-8** — server が別の model を答えたら起動が止まる。
- **R-9** — 席の端末を閉じると、その席の server のプロセスが残らない。
- **R-11** — 指すファイルの無い登録だけが消え、他の hook の中身と位置が変わらない。

## 確認方法

- **R-1** — `sidecar/test/codex-account-default.test.mjs` の各テスト。`mcp-config` の `codex_transport_missing_and_explicit_choices_survive_save`、`other_account_kinds_and_remote_opt_in_are_preserved`。
- **R-2**・**R-3** — `mcp-config` の `server_line_carries_room_hooks_and_auth_but_never_the_token`、`the_bound_port_is_read_from_the_banner`。`src-tauri` の `app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`（トークンの無い接続の拒否）。
- **R-4** — `mcp-config` の `requests_carry_the_character_every_time`、`hooks_list_must_show_the_style_hook_off_and_no_other_style_handler_on`。`sidecar/test/codex-style.test.mjs`「body mode returns the loader」。
- **R-5** — `mcp-config` の `the_room_text_follows_the_character_and_never_changes_it`、`file_seats_keep_common_character_and_room_on_start_and_resume`、`characterless_seat_keeps_the_effective_instructions`。`sidecar/test/codex-delivery-native.test.mjs`「native common instructions reach file-mode start and resume without a model (#303)」。
- **R-6** — `src-tauri` の `app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`（会話 id の記録、developer の印、hook と server 環境）。
- **R-7** — `mcp-config` の `options_with_no_place_are_refused_not_dropped`、`yolo_effort_and_model_reach_the_thread_and_flags_beat_config`、`terminal_options_stay_on_the_terminal_and_inline_is_kept`。
- **R-8** — `mcp-config` の `answers_are_checked_against_what_was_asked`。
- **R-9** — `src-tauri` の `app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`（端末終了）、`abandoned_launch_removes_its_thread_before_stopping_the_native_server`（失敗時の後始末）、`windows_job_stops_the_server_when_its_app_process_exits`（Windows の job object）。
- **R-10** — `src-tauri` の `app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`（行の生成）。`tests/account-dialog.browser.test.mjs`「app-server preview displays the mode and both placeholder command lines」。
- **R-11** — `mcp-config` の `codex_app_server_r11_` で始まる各テスト、`codex_directory_link_cannot_redirect_config_or_hook_outside_the_boundary`（配置先の外へ書かない）。外せなくても起動が続くことは、`launch_codex_app_server` が結果を捨てることをコードで確かめる。

## 実現

- [crates/mcp-config/src/codex.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex.rs) — ファイルの無い hook の登録を外す（`remove_stale_session_hook`）
- [crates/mcp-config/src/codex/app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/app_server.rs) — option の振り分け（`plan`）、server と端末の行、要求の中身、答えの照合、港の読み取り
- [src-tauri/src/codex_app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_app_server.rs) — server の起動・接続・会話の用意・見張り・停止
- [sidecar/src/codex-style.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-style.mjs) — file mode の本文の受け取り
- [src-tauri/src/config/account.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config/account.rs) — `codex_app_server` の既定
