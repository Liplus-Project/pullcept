# Codex CLI の起動と再開

## 目的

種別 `Codex CLI` のアカウントを、部屋の席として起動し、止めた後に同じ会話へ戻せるようにする。利用者の Codex の導入・認証・設定は変えず、部屋に必要なものは起動の行と環境だけで渡す。

## 要求

- **R-1 種別と対応版** — 種別 `Codex CLI` のアカウントは、CLI コマンド（`codex` または実行ファイルの絶対パス）と作業ディレクトリを持つ。対応するのは Codex CLI 0.160.0 以上であり、古い CLI には起動の前に診断を返す。アプリは Codex のインストール・認証・利用者のグローバル設定を変えない。種別を宣言した汎用の `CLI` のアカウントは、コマンドが `codex` でも汎用のままであり、Codex へ移すのは種別を宣言していない旧いアカウントだけである。
- **R-2 部屋の MCP は起動の行で渡す** — 部屋のサーバの定義は、起動の行の `-c mcp_servers.<自席>={…}` に丸ごと載せ（コマンド・引数・`env_vars`・`enabled=true`・道具の承認）、ファイルには書かない。承認する道具は `say_to_room`・`read_room_history`・`list_room_topics`・`search_room_history`・`my_usage`・`status`・`list_account_sessions`・`account_session_status`・`control_account_session`・`mcp_server_status`・`restart_mcp_server` である。席の名前は Claude Code の席と同じアカウント／トピックごとの名前である。行に載るのは自席の定義だけで、他の席の名前は載らない。
- **R-3 値は環境にだけ置く** — 席の属性（部屋 URL・名前・アカウント・部屋 id・色・未読の印）と部屋のトークンは起動した CLI の環境に置き、定義は変数の名前だけを `env_vars` で指す。部屋のトークンとセッション操作の capability は、設定・argv・プレビューに値を残さない。
- **R-4 旧い登録を消す** — 起動する有効 cwd の `.codex/config.toml` に、名前が `pullcept-room` で始まり `env` に `PULLCEPT_ACCOUNT_ID` を持つ欄があれば、その起動で消す（部屋 URL は問わない）。他のキー・欄・コメントは残し、消す欄が無ければファイルを書き直さない。欄を消して `[mcp_servers]` が空になればその表も外し、ファイルそのものは消さない。
- **R-5 作業フォルダーと旗** — `-C パス`・`--cd パス`・`--cd=パス` は元の process cwd に対して解決し、設定の探索・hook の探索・画面の cwd に同じ有効 cwd を使う。短い旗は値と空白で分けたものだけを受け（`-p 名前`・`-C パス`・`-c key=value`）、`-p名前`・`-C=パス` などの連結の形は起動を止める。profile・`-c`・環境変数は実対話へそのまま渡す。app-server は `--profile` を受けないため、探索には選んだ profile の `project_root_markers` だけを渡し、利用者の `-c` をその後に適用する。profile の名前にパスは書けない。profile を読めないとき・TOML が壊れているとき・`project_root_markers` を探索へそのまま渡せないときは起動を止める。remote 接続（`--remote`）・CLI 自身の `--worktree`・`--last`・`--all`・`--session-id`・`--settings`・非対話のサブコマンドは起動を止める。
- **R-6 行へ載せる値の形** — `-c` の値は TOML の Unicode escape で載せ、日本語・改行・引用符・シェルの文字・`%` を保つ。安全に載せられないオプションは省かずに起動を止める。Windows で合成した行が 8191 文字を超えるときも切り詰めずに起動を止める。コマンドは `cmd /C call` で走らせ、空白を含む `.cmd` のパスも保つ。プレビューと起動・再開は同じ合成を通る。プレビューは保存前のコマンドと環境変数も使い、作れなければ理由を出す。
- **R-7 代替画面を使わない** — 新規の行と再開の行の両方に `--no-alt-screen` を足し、端末ペインに履歴を残す。起動オプションが `--no-alt-screen` そのもの、または鍵が `tui.alternate_screen` の `-c`・`--config`（`-c key=value`・`--config=key=value` のどの書き方でも）を持っていれば足さない。`Claude Code` の行には足さない。
- **R-8 初回の会話 id（hook 方式）** — app-server 方式を切った席では、初回の実会話で専用 hook が知らせる `session_id` を、起動の印（nonce）・アカウント・トピック・生きている PTY と照合して索引へ保存する。最初のターンの前は id が無いのが正常である。子のセッション・古い起動・別の席・保存済みの id と異なる知らせは採らない。専用 hook（`codex-session.mjs`）は native の project layer から決めた `hooks.json` に一度だけ足し、他の hook を残す。以前の登録が残した専用 hook（別の Node.js や別の場所の `codex-session.mjs` を呼ぶもの。開発版・インストール版・移したインストール）は、その場所で今の登録に書き換えて積み重ねない。二つ以上あるか、今の登録がすでにあれば、一つだけを残し、余りは末尾なら外し、後ろに他の登録があれば空の登録（`{"hooks":[]}`）にする。以前の登録が無ければ末尾に足し、今の登録だけがあればファイルを書き直さない。hook の信頼は並びの位置に結び付くので、他の hook の位置は変えない（#797）。Node.js のパスを hook の行へ引用なしの語で書けないとき（[インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md) R-6）は、専用 hook を足さずに起動する。そのときの起動のお知らせは「…に登録済み」と言わず、hook が未登録であることと理由（Node.js のパスと、その席の会話 id が記録されないこと）を言い、警告として残す。同じ理由をアプリのログ `logs/codex-session-hook.log` に一行残す。「登録済み」は登録できたときだけ言い、お知らせに出すパスは `\\?\` を外して出す（#731）。初回は診断端末でフォルダーと専用 hook を信頼する。`SessionStart` の一覧で `codex-session.mjs` と、キャラクターの読み込み役があれば `codex-output-style.py` を、それぞれ信頼する。起動は既存の handler と信頼の状態を保ち、信頼の hash を書かず、hook の確認を迂回しない（読み込み役の承認は [アカウントから読み込み役を用意する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-style-setup.md) が持つ）。
- **R-9 再開** — 止めた後は保存した id を `codex resume <id>` に渡し、アカウントの起動オプションを後ろに載せる。`CODEX_HOME` の会話ファイルが正常な探索で見つからないときだけ新規に戻り、権限や I/O のエラーで調べられないときは id を保って再開を試す。会話の過去を端末へ押し込まず、要る履歴は席が道具で引く。
- **R-10 計画ツール** — アカウントの窓の「起動」の「計画ツール」は、起動オプションの `-c tools.update_plan.enabled=true|false` を一つだけ持つように書き換え、他の起動引数を保つ。同じキーが複数あれば最後の値を表示し、保存で重複を除く。未指定は画面では無効と表示する。共有の Codex 設定ファイルは変えず、次の席の起動から効く。保存で走っている席を再起動しない。この操作で起動の方式を切り替えない。
- **R-11 プレビューは画面を止めない** — 種別 `Codex CLI` のアカウントの窓のプレビューは、欄の変更から 250ms 待ってから作り、作る処理は一度に一つだけ走らせる。走っている間に欄が変われば、終わった後に最新の欄でもう一度作る。CLI と読み込み役を呼ぶ探索は画面の処理の外で走らせる。
- **R-12 起動の前に用意する物** — 有効 cwd に `.codex` フォルダーが無ければ、フォルダーだけを作る。`config.toml` は作らない。
- **R-13 専用 hook の場所（hook 方式）** — 専用 hook を足す `hooks.json` は、起動と同じ条件の native `config/read` が返す project layer から決める。Git の外のフォルダー・リポジトリの root・その下のフォルダーに加え、linked worktree では、`.git` の gitdir・commondir・登録された checkout・main の checkout が同じリポジトリの物だと確かめた上で、main の checkout の同じ相対位置を使う。確かめられなければ起動を止める。書く設定と hook の場所が、リンクを辿ると配置先の外になるときも止める。登録の後、フォルダーが信頼済みなら `hooks/list` にその hook が並ぶことを確かめ、並ばなければ起動を止める。信頼していないフォルダーでは、CLI の信頼の画面へ進む。
- **R-14 探索は答えと CLI の終わりだけを待つ** — 起動の前の探索（`codex app-server` への `config/read`・`hooks/list`）と、読み込み役の承認（[アカウントから読み込み役を用意する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-style-setup.md)）は、CLI が終われば、届いた答えを読み切ってすぐ終わる。CLI が残した別のプロセス（プラグインの更新を調べる `git` など）は待たず、止めもしない。

## 適用範囲

- このアプリが起動する種別 `Codex CLI` の席。app-server 方式の起動の順序と option の振り分けは [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md)、キャラクターの届け方は [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) が持つ。
- スマホからの接続は [Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md)、共有の Codex 接続は [共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) が持つ。
- 旧い登録を消すのは、起動した有効 cwd の `config.toml` だけである（R-4）。ほかのフォルダーに残った無効の欄は、そこで席が起動するまで残る。
- 部屋の MCP の定義を載せる分（R-2）、起動の行は長くなる。

## 合格条件

- **R-1** — `codex-cli 0.159.x` を指すアカウントは起動の前に止まり、`0.160.0` 以上は進む。
- **R-2** — 起動の行に自席の `mcp_servers.<自席>` の定義が一つだけあり、`.codex/config.toml` は書かれない。
- **R-4** — 以前の版が残した `pullcept-room…` の欄だけが消え、人が書いた欄とコメントが残る。
- **R-5** — `-C=dir` や `-p=work` を書いたアカウントは起動せず、理由が出る。
- **R-7** — `-c tui.alternate_screen=always` を書いた席の行に `--no-alt-screen` が足されない。
- **R-8** — 別の起動や子のセッションからの id の知らせで、保存済みの id が書き換わらない。専用 hook の場所が変わっても登録は一つのままで、他の hook の中身と位置が変わらない。8.3 名の無いフォルダーに置いた Node.js で起動した席のお知らせは「…を起動しました。フックは未登録（…）。」のまま残り、「登録済み」を言わず、`logs/codex-session-hook.log` に一行増える。
- **R-9** — 会話ファイルを消した席は新規に起動し、ファイルがある席は `codex resume <id>` で戻る。
- **R-10** — 計画ツールを切って保存すると、起動オプションに `tools.update_plan.enabled=false` が一つだけ入り、他の引数が残る。
- **R-11** — 欄を続けて打っている間、プレビューの探索が重なって走らず、打ち終えた後のプレビューは最後の欄の内容である。
- **R-12** — `.codex` の無いフォルダーで起動すると、フォルダーだけができ、`config.toml` はできない。
- **R-13** — linked worktree で起動した席の hook が、main の checkout の同じ相対位置に登録される。別のリポジトリを指す `.git` のフォルダーでは起動しない。
- **R-14** — CLI が答えて終わった後に、CLI の残したプロセスが標準出力を開いたままでも、探索と承認はその終わりを待たずに終わる。

## 確認方法

- **R-1** — `mcp-config` の `version_floor_and_interactive_options_are_explicit`、`declared_codex_accounts_round_trip_and_generic_accounts_stay_generic`。
- **R-2**・**R-3** — `mcp-config` の `runtime_table_replaces_stale_env_and_carries_only_current_launch_names`、`launch_writes_no_room_registration_and_removes_what_old_builds_left`。
- **R-4** — `mcp-config` の `launch_writes_no_room_registration_and_removes_what_old_builds_left`、`invalid_foreign_toml_never_returns_source_values_in_diagnostics`。
- **R-5** — `mcp-config` の `cd_values_resolve_from_initial_cwd_and_preserve_option_values`、`profile_discovery_uses_selected_home_and_dotted_name_before_user_overrides`、`native_layers_select_only_a_real_ancestor_and_io_errors_are_unknown`。`sidecar/test/codex-runtime.test.mjs`「real Codex 0.160 discovers standalone cwd, Git root, nested cwd and profile project markers without a model」。
- **R-6** — `mcp-config` の `text_round_trips_through_toml_without_shell_expansion`、`long_windows_lines_are_refused_and_resume_keeps_config_options`。
- **R-7** — `mcp-config` の `every_line_runs_inline_unless_the_person_chose_the_screen_mode`。
- **R-8** — `mcp-config` の `native_capture_requires_the_current_root_launch_and_never_rebinds`、`hook_registration_is_idempotent_and_preserves_other_hooks`、`hook_registration_replaces_an_earlier_pullcept_handler_only`、`codex_launch_r8_a_replaced_session_hook_moves_no_other_hook`、`codex_launch_r8_a_current_session_hook_alone_leaves_the_file_unwritten`、`a_session_hook_whose_node_has_no_line_word_is_skipped_and_writes_nothing`、`a_skipped_session_hook_names_its_node_without_the_verbatim_prefix_and_logs_one_line`。`tests/account-panel.browser.test.mjs`「codex-launch R-8: a seat launched without its session-id hook says the hook is not registered with the reason, never 登録済み; a registered one names the file」。`sidecar/test/codex-session.test.mjs`「root hook carries correlated native ID, retries startup race, and ignores parent thread env」。
- **R-9** — `mcp-config` の `explicit_native_resume_and_missing_transcript`、`a_rollout_gone_on_in_another_file_is_found_there`。
- **R-10** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-11** — `tests/account-dialog.browser.test.mjs`「Codex preview debounces edits and renders only the newest queued result」。処理中に予約が入った後の再編集でも 250 ms 待つことは同ファイルの「codex-launch R-11: an edit after a queued preview waits its own 250 ms」。
- **R-12** — `mcp-config` の `launch_writes_no_room_registration_and_removes_what_old_builds_left`。
- **R-13** — `mcp-config` の `linked_worktree_maps_only_the_verified_repository_and_relative_directory`、`codex_directory_link_cannot_redirect_config_or_hook_outside_the_boundary`、`native_layers_select_only_a_real_ancestor_and_io_errors_are_unknown`。登録の後の `hooks/list` の確かめは `src-tauri` の `hook_launches_use_new_admission_ids_and_claude_clears_inherited_admission`（並ぶ場合）。
- **R-14** — `sidecar/test/codex-output.test.mjs` の各テスト。

## 実現

- [crates/mcp-config/src/codex.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex.rs) — 部屋の定義（`room_server_definition`）、有効 cwd、旧い登録の削除、`--no-alt-screen`、会話 id の照合と会話ファイルの探索
- [crates/mcp-config/src/codex/character.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/character.rs) — 行へ載せる値の符号化（`transport_options`）と長さの判定
- [sidecar/src/codex-output.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-output.mjs) — CLI の終わりと、届いた答えの読み切り
- [sidecar/src/codex-session.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-session.mjs) — hook 方式の会話 id の知らせ
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動・再開・プレビューの合成
- [src/session-controller.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/session-controller.ts) — 起動のお知らせ（登録先、または hook が未登録である理由）
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 計画ツールの欄、プレビューの待ちと一件ずつの実行
