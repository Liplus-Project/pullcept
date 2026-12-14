# 既存設定からの移行

## 目的

以前の形で保存された `config.json` を、人が書いた値（作業ディレクトリ・起動オプション・再開の行）を失わずに今の形で読む。読み込みのたびに答えが変わる推測を、移行の外へ持ち出さない。

## 要求

- **R-1 古いアカウントの一覧** — アカウントの一覧が `accounts` に無く `tabs` に在る設定は、`tabs` を一覧として読む。id・名前・起動コマンド・起動オプション・作業ディレクトリはそのまま持ち越し、読み手の居ない欄（`cli_kind` など）は落ちる。次の保存で `accounts` として書き戻す。
- **R-2 種別は起動コマンドから** — 種別の無いアカウントと、種別が当時の一種類（`ai`）であるアカウントだけを、起動コマンドのファイル名（拡張子を除き、大文字小文字を区別しない）から読み直す。`claude` は `Claude Code`、`codex` は `Codex CLI`、それ以外は `CLI（汎用）` である。宣言済みの種別には触れない。判定は読み込んだ JSON の上で、型の付いた設定になる前に行う。
- **R-3 再開の行** — 再開の行が種別の戻り方と同じなら捨てる。違う再開の行を持つアカウントは、その行を残して種別を `CLI（汎用）` にする。
- **R-4 起動オプションの `--session-id`** — CLI を名指す種別へ移したアカウントの起動オプションからは、その CLI の作法が足す `--session-id` を取り除く。
- **R-5 読めない形は残す** — オブジェクトでないアカウントは書き換えない。起動オプションに文字列でない値を持つアカウントは、種別だけを移して起動オプションは書き換えず、型の付いた読み込みに断らせる。
- **R-6 人の種別の旧名** — 人の種別の旧名 `user` は `admin` として読み、保存では `admin` で書き戻す。
- **R-7 欠けた欄** — キャラクター・再開の行・パネルの開閉・画像を持たない設定は、それぞれ宣言なし・再開の行なし・両方開いている・画像なしとして読む。
- **R-8 MCP サーバのアカウント** — 種別の移行の後、同じ読み込みの中で、`mcp-servers.json` のエントリのうちアカウントを持たないものに種別 `mcp` のアカウントを一つずつ足す（[ローカル MCP サーバ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/local-mcp-servers.md) R-2）。書き戻すのは次の保存であり、それまでは読むたびに同じ id のアカウントが作られる。`config.json` が無いときは、既定のアカウントにそれを足したものを返す。
- **R-9 本人のアカウントは画面で作る** — 画面の本人のアカウントは設定の側では移行しない。画面が起動時に作る（[アカウント](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/accounts.md) R-4）。

## 適用範囲

- アプリのデータ置き場の `config.json` の読み込み。部屋のログと発言の記録の移行はこのページの外である。

## 合格条件

- **R-2** — 種別の無い `claude.exe` のアカウントは `Claude Code`、`C:/tools/codex` は `Codex CLI`、`claudette` は `CLI（汎用）` として読まれる。
- **R-3** — `claude --resume {session_id}` を持つ `claude` のアカウントは `Claude Code` になって再開の行が消え、`claude -r {session_id}` を持つアカウントは `CLI（汎用）` のまま行が残る。
- **R-4** — 起動オプションに `--session-id {session_id}` を持つ `claude` のアカウントを読むと、そのフラグが起動オプションから消える。
- **R-6** — 種別 `user` のアカウントが `admin` として読まれる。
- **R-8** — `mcp-servers.json` に手でエントリを足すと、次の読み込みでそのアカウントが一覧に出る。

## 確認方法

- **R-1** — `mcp-config` の `the_account_list_is_found_under_the_name_it_was_saved_with`。
- **R-2** — `mcp-config` の `a_launch_command_names_the_cli_it_is`、`an_account_saved_before_the_split_moves_onto_the_kind_of_its_command`、`only_the_accounts_that_declared_no_kind_of_their_own_are_moved`。
- **R-3** — `mcp-config` の `an_account_with_a_way_back_of_its_own_keeps_it_and_the_generic_kind`、`an_account_with_its_own_way_back_keeps_every_field_it_arrived_with`。
- **R-4** — `mcp-config` の `the_conventions_take_their_own_argument_back_out_of_the_options`。
- **R-5** — `mcp-config` の `an_argument_that_is_not_a_string_is_left_where_it_is`。
- **R-6** — `src-tauri` の `config::requirements_tests::an_old_config_reads_its_missing_fields_at_their_defaults_and_its_person_as_admin`。
- **R-7** — `src-tauri` の `config::requirements_tests::an_old_config_reads_its_missing_fields_at_their_defaults_and_its_person_as_admin`。
- **R-8** — `mcp-servers` の `a_listed_server_with_no_account_is_given_one`、`a_server_that_has_its_account_is_not_given_a_second`、`an_account_whose_entry_has_gone_stays`、`an_id_already_in_use_is_not_given_twice`、`the_older_name_of_the_list_is_read_and_a_missing_list_is_made`。
- **R-9** — `src-tauri` の `config::requirements_tests::an_old_config_reads_its_missing_fields_at_their_defaults_and_its_person_as_admin`。画面が作ることは `tests/account-requirements.browser.test.mjs`「accounts R-4: who is at this screen is the admin localStorage names, else the first, else one made from the name and colour kept there」。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 種別の移行（`migrate_account_kinds`・`Cli::of_command`）
- [crates/mcp-servers/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-servers/src/lib.rs) — MCP サーバのアカウントの補い（`migrate_accounts`）
- [src-tauri/src/config.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config.rs) — 読み込みの順序（`read_config`・`read_saved`）
- [src-tauri/src/config/account.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config/account.rs) — 旧名 `user` の読み替え、欠けた欄の既定
