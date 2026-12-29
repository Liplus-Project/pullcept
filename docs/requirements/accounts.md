# アカウント

## 目的

起動していなくても誰が居るかを示せるように、席を起こす人と画面の前の人を、一つの同一性（アカウント）として持つ。名前は人が読んで選ぶものとして自由に直せ、直しても誰が誰かを見失わない。

## 要求

- **R-1 同一性は id** — アカウントは一意な id を持ち、それだけが同一性である。名前・ニックネーム・色・作業ディレクトリ・起動オプション・キャラクター・環境変数・画像はすべて属性であり、編集できる。名前が重なっても、改名しても、アカウントは id で区別される。
- **R-2 種別は作成時の宣言** — 種別は `admin`（人間）、`Claude Code`、`Codex CLI`、`CLI（汎用）`、`mcp`（ローカル MCP サーバ）の五つである。`config.json` には `admin`・`claude_code`・`codex_cli`・`cli`・`mcp` と保存する。種別はアカウントを作るときに宣言し、部屋も画面も接続の種類から推測しない。
- **R-3 種別の作法** — CLI ごとの作法（セッション id の渡し方、再開の一行、`--settings` でステータスラインを受け取るか、会話ファイルの在り処、部屋の道具の名の伝え方）は種別が持ち、`crates/mcp-config` の `Cli` の一か所にまとめる。`Claude Code` と `Codex CLI` はその CLI の作法を持つ。`CLI（汎用）` は作法を持たず、起動の行はその人のものであり、アプリは部屋の席が要るもの（自分の登録の承認・兄弟の登録・キャラクター）のほかに何も足さない。
- **R-4 画面の本人** — この画面の前の人は種別 `admin` のアカウントである。どのアカウントが本人かは画面の `localStorage`（`pullcept.local-account`）が持ち、アカウントの属性にはしない。画面は起動時にそのアカウントを探し、`admin` のアカウントが一つも無ければ、`localStorage` に残っていた名前（無ければ `human`）と色で作って保存する。
- **R-5 本人は消せず、人のまま** — 本人のアカウントは削除できず、種別を `admin` から変えられない。
- **R-6 起動しない種別** — 種別 `admin` と `mcp` のアカウントは起動しない。行に開始を出さず、起動の要求（`start_session`）も拒む。
- **R-7 稼働中は種別を変えない** — いずれかのトピックで席を持つアカウントの種別は変えられない。`mcp` のアカウントは、作った後に種別を変えられず、他の種別から `mcp` にもできない。
- **R-8 名前** — 名前が空のままの保存は拒む。新しく作るアカウントの名前の既定は、既存の名前と重ならない番号を付けた「アカウント N」である。

## 適用範囲

- アカウントの同一性と種別。アカウントの一覧での突き合わせと宛先の候補は [アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md)（R-2・R-14）、ニックネームと宛先は [部屋の宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md)、`mcp` のアカウントとエントリの対応は [ローカル MCP サーバ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/local-mcp-servers.md) が持つ。
- 種別ごとの起動の行は [起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md)・[再開コマンド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-command.md)・[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) が持つ。

## 合格条件

- **R-1** — 二つのアカウントに同じ名前を付けても、それぞれの席と行が取り違えられない。改名しても起動の行の承認する名前は変わらない。
- **R-3** — 種別 `Claude Code` の起動の行には `--session-id` が載り、種別 `CLI（汎用）` の行には載らない。
- **R-4** — `admin` のアカウントが無い設定で画面を開くと、`admin` のアカウントが一つ作られ、本人になる。
- **R-5** — 本人のアカウントで「削除」を押すと理由が出て、確認は開かない。本人のアカウントの種別を変えて保存すると拒まれる。
- **R-6** — `admin` と `mcp` の行には開始が出ない。
- **R-7** — 起動中のアカウントの種別を変えて保存すると拒まれる。
- **R-8** — 名前を空にして保存すると拒まれる。「アカウント 2」が在るときに新しく作ると、既定の名前はそれと重ならない。

## 確認方法

- **R-1** — `mcp-config` の `renaming_an_account_leaves_its_registration_where_it_was`、`two_accounts_in_one_directory_keep_separate_entries`。
- **R-2** — `mcp-config`（`tests/account_config.rs`）の `other_account_kinds_and_remote_opt_in_are_preserved`。
- **R-3** — `mcp-config` の `the_claude_code_kind_hands_over_the_session_id_itself`、`a_kind_naming_no_cli_is_handed_nothing_of_the_apps`、`the_transcript_a_kind_names_is_the_layout_of_the_cli_it_names`、`the_resume_line_of_a_kind_names_where_the_id_goes`。
- **R-4** — `tests/account-requirements.browser.test.mjs`「accounts R-4: who is at this screen is the admin localStorage names, else the first, else one made from the name and colour kept there」。
- **R-5**〜**R-7** — `tests/account-requirements.browser.test.mjs`「accounts R-5 to R-7: the person stays and stays admin, an admin and a server have no 開始, and a seated account's kind and any server's kind stand」。R-6 の `start_session` の拒否は `src-tauri` の `claude_requirements_tests::one_seat_per_topic_is_decided_before_anything_is_written_and_freed_by_the_terminals_end`。
- **R-8** — `tests/account-requirements.browser.test.mjs`「accounts R-8 and account-save R-7: ＋ opens a form on a free name and makes nothing until 保存, which refuses an empty one」。

## 実現

- [src-tauri/src/config/account.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config/account.rs) — アカウントと種別（`AccountKind`）
- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 種別の作法（`Cli`）
- [src/screen/participants.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/participants.ts) — 画面の本人のアカウント（`resolveLocalAccount`）
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 名前の既定（`unusedAccountName`）、保存の拒否（名前・種別）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動しない種別の拒否（`start_session`）
