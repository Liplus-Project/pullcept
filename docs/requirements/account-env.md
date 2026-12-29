# アカウントの環境変数

## 目的

アカウントごとに、起動する CLI へ渡す環境変数（ログインの置き場やトークンなど）を持てるようにする。秘密の値を画面・起動の行・ログ・保存ファイルに平文で出さず、開けない値のまま別人として起動させない。

## 要求

- **R-1 書き方** — 欄は一つで、普通の値と秘密の値を区別しない。`名前=値` を一行ずつ書き、最初の `=` で分ける（値は `=` を含んでよい）。空行は読み飛ばし、名前と値の前後の空白は落とす。`=` の無い行、名前の無い行、名前に空白を含む行、同じ名前の二度書き（大文字小文字を区別しない）は、行の番号を名指して保存を止める。変数の名前はアプリが固定しない。
- **R-2 プロセスの環境で渡す** — 値は起動した CLI のプロセスの環境変数として渡し、CLI とその子のすべてへ届く。起動の行・プレビュー・`--settings`・ログには載せない。作業ディレクトリにファイルを書き出さない。
- **R-3 保存は暗号化して** — 値は保存の前にアプリの側で Windows の DPAPI（現在のユーザーのスコープ、アプリ固有の entropy を混ぜる）で暗号化する。`config.json` には名前が平文で、値が `dpapi:` に続く 16 進の暗号文で残る。Windows の資格情報マネージャーは使わない。
- **R-4 Windows 以外** — DPAPI の無い環境では暗号化せず、値のある欄の保存を理由を示して止め、保存済みの値は開けない。平文で保存する代わりの形は採らない。
- **R-5 画面は値を持たない** — 欄に描くのはアプリの側が作った `名前=<隠し表示>` の行だけである。隠し表示は値の先頭（最大 10 文字）と末尾（最大 4 文字）を見せ、間を `...` で置く。先頭と末尾はそれぞれ値の 4 分の 1 を超えず、4 文字未満の値は `...` だけになる。数えるのは文字であり、バイトではない。
- **R-6 出たままの行は元の値** — 名前がそのままで、値がその変数の隠し表示と同じ行は、保存済みの暗号文をそのまま使う。それ以外の行は打たれた値として暗号化して保存する。消した行の変数は消える。欄に触れていなければ暗号化の往復は起きない。欄の表示に失敗したときは欄を読み取り専用のまま残し、保存しても保存済みの変数を変えない。
- **R-7 両端の引用符** — 同じ種類の引用符（`"` か `'`）一組で囲まれた値は、その一組を外して保存する。片方の端にしか無い引用符や、両端で種類の違う引用符は、行と名前を名指して保存を止める。出たままの行の判定は外す前の値で行う。引用符で終わる値は、もう一方の種類の引用符で囲めば書ける（`"abc'"` は `abc'` になる）。
- **R-8 隠し表示の書き換えを拒む** — 保存済みの名前（大文字小文字を区別しない）の行の値が、その隠し表示を書き換えたものに見えるとき（引用符を足した・外した、先頭と末尾を保ったまま `...` の周りを打ち直した）は、保存を止め、隠し表示をそのまま残すか本当の値を貼り直すよう促す。打ち直したと見るのは、長さが隠し表示より 4 文字を超えて長くないときだけである。隠し表示が `...` だけの短い値では、`...` そのもの（引用符付きを含む）だけを書き換えとみなす。新しい変数の値や、`...` を含むだけの値は普通の値として保存する。
- **R-9 値を出さない** — 拒否もエラーもログも、行の番号と変数の名前だけを名指し、値を名指さない。
- **R-10 開けない値** — 開けない値（別のユーザーや別の機械で暗号化されたもの、壊れたもの）は `（復号できません）` と描き、行は残す。そのままなら元の暗号文を保つ。そのアカウントの起動は、席を取る前に、変数の名前を名指して拒む。
- **R-11 アプリの変数は書けない** — アプリが起動で置く変数（`crates/mcp-config` の `APP_LAUNCH_ENV` の一覧）を欄に書けば、保存を止める。起動ではアカウントの変数を先に、アプリの変数を後に置き、アプリの値が勝つ。
- **R-12 子の実行ファイルは PATH から** — Windows では、アプリは起動の最初に自分のプロセスへ `NoDefaultCurrentDirectoryInExePath=1` を置き、すべての子がそれを継ぐ。名前だけのコマンドは作業ディレクトリより先に探さず、PATH だけから探す。コマンドが絶対パスのアカウントは変わらない。この名前も `APP_LAUNCH_ENV` に在り、予約より前に保存された値は子へ届けず、継いだ値を上書きも削除もしない。
- **R-13 起動の識別** — 起動した CLI のプロセスには、どのアカウント（`PULLCEPT_LAUNCHED_AS`）としてどの部屋（`PULLCEPT_ROOM_ID` と `PULLCEPT_LAUNCHED_ROOM`、どちらもトピックの id）で起動したかを載せる。サイドカーはこのうち `PULLCEPT_LAUNCHED_AS` と `PULLCEPT_LAUNCHED_ROOM` で起動した者を確かめる（[他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md) R-7）。部屋の id は、その起動が書いた登録の `env` の同じ名前の値と同じである。プロセスの環境しか読めない外部の hook は、アカウントと部屋の id の二つで自分の登録を選べる。
- **R-14 Claude Code の計画ツール** — 種別 `Claude Code` の窓の「起動」の「計画ツール」は、この欄の `CLAUDE_CODE_ENABLE_TODO_TOOLS` の行をそのまま映す。オンにすると `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` の行を足し、オフにするとその名前の行を取り除く。欄に打ち込んだときも、その行の有無から決める。保存する項目は別に持たず、欄がまだ描かれていない間は操作できない。次の席の起動から効く。

## 適用範囲

- 起動する種別（`Claude Code`・`Codex CLI`・`CLI（汎用）`）のアカウントの「環境変数」の項目。人（`admin`）のアカウントは環境変数を持たない。項目の見た目は [アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) R-7 が持つ。

## 合格条件

- **R-1** — `A=1` と `a=2` を並べて保存すると、行を名指して止まる。`URL=x=y` は値 `x=y` として残る。
- **R-2** — `GH_TOKEN` を持つアカウントの起動の行のプレビューにトークンが出ない。
- **R-3** — 保存した `config.json` の値が `dpapi:` で始まる。
- **R-5** — 長いトークンが先頭 10 文字と末尾 4 文字だけ見え、3 文字の値は `...` だけになる。
- **R-6** — 他の欄だけを直して保存しても、トークンが変わらない。
- **R-7** — `GH_TOKEN="abc"` は `abc` として保存され、`GH_TOKEN="abc` は止まる。
- **R-8** — 隠し表示から先頭の `"` だけを消して保存すると止まり、元の値が残る。
- **R-10** — 別の機械で暗号化された値を持つアカウントは起動を拒まれ、理由に変数の名前だけが出る。
- **R-11** — `PULLCEPT_ROOM_TOKEN=x` を書いて保存すると止まる。
- **R-14** — 「計画ツール」をオンにすると欄に `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` が入り、オフにすると消える。欄にその行を打つとオンになる。

## 確認方法

- **R-1** — `account-env` の `parse_reads_name_value_lines_in_order`、`parse_splits_at_the_first_equals_only`、`parse_keeps_an_empty_value`、`parse_of_nothing_is_nothing`、`parse_refuses_malformed_lines`、`parse_refuses_a_name_written_twice_in_any_case`。
- **R-2** — `src-tauri` の `claude_requirements_tests::a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings`。
- **R-3** — `account-env` の `hex_round_trips`、`seal_and_open_round_trip`、`a_tampered_seal_does_not_open`。
- **R-4** — 未（CI は Windows で走る）。
- **R-5** — `account-env` の `mask_shows_ten_head_and_four_tail_of_a_long_value`、`mask_never_shows_more_than_half_of_a_short_value`、`mask_counts_characters_not_bytes`。
- **R-6** — `account-env` の `settle_drops_a_line_that_is_gone`、`settle_seals_new_lines_and_keeps_untouched_ones`、`a_renamed_line_is_sealed_again_from_what_it_says`。`sidecar/test/frontend-lifecycle.test.mjs`「account cancellation rejects a pending environment read and leaves stored account unchanged」。
- **R-7** — `account-env` の `unquote_takes_off_one_matching_pair_only`、`unquote_refuses_a_quote_at_one_end_only`、`settle_takes_off_matching_surrounding_quotes`。
- **R-8** — `account-env` の `a_damaged_mask_is_told_from_an_ordinary_value`、`the_incident_mask_edit_is_refused_and_the_value_survives`、`edited_masks_of_a_stored_name_are_refused`、`values_holding_an_ellipsis_are_ordinary_values`。
- **R-9** — `account-env` の `settle_refuses_a_lone_quote_naming_the_line_and_not_the_value`。
- **R-10** — `account-env` の `open_refuses_an_unknown_scheme_or_damaged_value`、`an_unreadable_value_is_drawn_and_kept_as_it_was`、`settle_refuses_an_edited_unreadable_marker`。起動の拒否は `src-tauri` の `claude_requirements_tests::a_launch_that_cannot_stand_is_refused_by_name_before_the_seat_is_taken`。
- **R-11** — `account-env` の `settle_refuses_a_name_the_app_sets_itself`。`mcp-config` の `optional_nickname_has_no_original_name_alias`（一覧に在る名前）。
- **R-12** — `mcp-config` の `optional_nickname_has_no_original_name_alias`（`NO_CWD_EXE_ENV` が一覧に在ること）。子が継ぐこと、保存された値を届けないこと、作業ディレクトリから探さないことは `src-tauri` の `claude_requirements_tests::a_bare_command_is_found_on_path_and_not_in_the_working_directory`。アプリが起動の最初に自分のプロセスへ置くことは未（`run` は窓を開くため、CI では走らない）。
- **R-13** — `mcp-config` の `registers_the_room_server_when_no_config_exists`（登録の `PULLCEPT_ROOM_ID` と一覧の名前）。
- **R-14** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。欄が描かれるまで操作できないことは `src/account-dialog.ts` の `drawDialogEnv` をコードで確かめる。

## 実現

- [crates/account-env/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/account-env/src/lib.rs) — 読み方（`parse`）、隠し表示（`mask`）、保存（`settle`）、暗号化（`seal`・`open`）
- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — アプリの変数の一覧（`APP_LAUNCH_ENV`）、`NO_CWD_EXE_ENV`、`ROOM_ID_ENV`
- [src-tauri/src/config.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config.rs) — 窓との受け渡し（`account_env_text`・`seal_account_env`）、起動で開く（`open_account_env`）
- [src-tauri/src/pty.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/pty.rs) — 子のプロセスの環境（`spawn_pty_with_env`）
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 「環境変数」の欄、「計画ツール」のスイッチ（書き換えは [src/codex-plan.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/codex-plan.ts)）
