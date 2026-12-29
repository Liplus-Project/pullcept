# 部屋のサーバの登録

## 目的

席の CLI が部屋のサイドカーを起動できるように、作業ディレクトリの `.mcp.json` へ部屋のサーバを登録する。同じディレクトリを指す複数のアカウント、複数のトピックの席が、互いの識別を書き換えずに並べるようにし、起動の前に CLI の確認で止まらないようにする。

## 要求

- **R-1 登録の鍵** — 登録の鍵は `pullcept-room-<slug>-<hash>` であり、アカウント id と部屋（トピック）の id だけから決まる。slug はアカウント id を ASCII の小文字英数字と `-` に落としたもの（24 文字まで）で、読みやすさのためだけにある。hash は二つの id の組から作る 8 桁の 16 進で、一意性を担う。slug が空なら `pullcept-room-<hash>` とする。名前は鍵に使わない。
- **R-2 鍵は起動ごとに増えない** — 同じトピックで同じアカウントを立て直したときは同じエントリを書き直す。一つのアカウントが二つのトピックに居れば、エントリは二つ並び、互いを書き換えない。改名しても鍵は動かない。
- **R-3 エントリの中身** — エントリはサイドカーを絶対パスで起動する形（インストール版は `command` が同梱の Node.js、`args` がまとめたサイドカーの入口だけ。開発用のフォルダーは `command` が `node`、`args` が tsx の起動口とサイドカーの入口。[インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md) R-4・R-5）を持ち、`env` に `PULLCEPT_ROOM_URL`・`PULLCEPT_ROOM_TOKEN`・`PULLCEPT_AGENT_NAME`・`PULLCEPT_ACCOUNT_ID`・`PULLCEPT_ROOM_ID` を置く。色相（`PULLCEPT_AGENT_HUE`）は宣言したときだけ、`PULLCEPT_UNSEEN_HISTORY` はその席が読んでいない過去を持つときだけ置く。どのアカウント・どの部屋のエントリかは、鍵ではなくこの `env` から読む。
- **R-4 他は触らない** — 書き換えるのは自分の一本だけであり、他のサーバの登録と `.mcp.json` の他の最上位の鍵はそのまま残す。JSON として読めない `.mcp.json`、`mcpServers` がオブジェクトでない `.mcp.json` は書き換えずに、理由を示して起動を拒む。
- **R-5 前回の実行の残りを消す** — 登録のたびに、鍵が `pullcept-room` で始まり、`env` の `PULLCEPT_ROOM_URL` が今の部屋のアドレスと異なるエントリを消す。今のアドレスを持つエントリ（同じ実行の別の席）は残す。`PULLCEPT_ROOM_URL` を持たないエントリは、名前が前方一致しても消さない。
- **R-6 自分の一本を承認する** — 起動の行の `--settings` に `enabledMcpjsonServers` を載せ、この起動自身の一本（このアカウントのこの部屋のエントリ）を承認する。新規の行にも再開の行にも載る。承認は `--dangerously-skip-permissions` の有無に依らない。
- **R-7 承認をファイルに書かない** — 承認はその起動にだけ効くインラインの値であり、作業ディレクトリの `settings.local.json` に書かない。
- **R-8 拒否は覆さない** — 利用者が CLI の確認で拒んだ名前（`settings.local.json` の `disabledMcpjsonServers`）は、行に承認を載せても覆らない。その席は部屋に繋がらない。そのファイルはアプリが書き換えない。
- **R-9 自前の `--settings` の行** — 起動オプションに自前の `--settings` があり、ほかに載せるもの（キャラクター・止める登録）が無い行には承認を載せず、そのまま使う。承認のために二つの `--settings` の拒否（[起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md) R-4）を広げない。

## 適用範囲

- 種別 `Claude Code` と `CLI（汎用）` の席。種別 `Codex CLI` の席は部屋のサーバを起動の行にだけ持ち、`.mcp.json` に書かない（[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)）。
- 同じディレクトリに並ぶ他の部屋の登録を起動しないことは [他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md) が持つ。

## 合格条件

- **R-1** — 同じアカウント id と部屋の id からは同じ鍵が、どちらかが違えば違う鍵ができる。
- **R-2** — 一つのアカウントを二つのトピックで起動すると、`.mcp.json` に二つのエントリが残る。名前を変えて起動し直しても鍵は変わらない。
- **R-4** — 利用者が書いた別のサーバの登録が起動の後もそのまま残る。壊れた `.mcp.json` は書き換えられない。
- **R-5** — 前回の実行のアドレスを持つエントリが消え、`PULLCEPT_ROOM_URL` の無い `pullcept-room…` のエントリは残る。
- **R-6** — 起動の行の `--settings` の `enabledMcpjsonServers` に、`.mcp.json` に書いた鍵と同じ一つの名前が載る。
- **R-9** — 自前の `--settings` を持ち、キャラクターも止める登録も無いアカウントの行は、起動オプションのとおりである。

## 確認方法

- **R-1** — `mcp-config` の `a_server_name_is_a_function_of_the_account_and_the_room`。
- **R-2** — `mcp-config` の `re_registering_the_same_account_replaces_its_own_entry`、`one_account_in_two_rooms_keeps_both_entries`、`two_accounts_in_one_directory_keep_separate_entries`、`renaming_an_account_leaves_its_registration_where_it_was`。
- **R-3** — `mcp-config` の `registers_the_room_server_when_no_config_exists`、`an_installed_app_registers_its_own_node_and_the_bundled_entry`、`the_unseen_history_flag_is_written_only_for_a_seat_that_has_one`。
- **R-4** — `mcp-config` の `leaves_everything_else_in_the_config_alone`、`refuses_to_overwrite_a_config_it_cannot_parse`。
- **R-5** — `mcp-config` の `entries_from_a_previous_run_go_and_foreign_ones_stay`。
- **R-6** — `mcp-config` の `the_launch_approves_its_own_room_server`、`the_launch_approves_the_server_the_config_registers`。
- **R-7** — `mcp-config` の `the_approval_rides_the_line_and_no_settings_file_is_written`。
- **R-8** — `mcp-config` の `a_rejection_the_person_wrote_is_left_in_their_file`（アプリがファイルを書き換えないこと）。拒否が承認に勝つことは CLI の挙動であり CI では見ない。
- **R-9** — `mcp-config` の `a_line_with_its_own_settings_and_nothing_else_to_declare_is_left_alone`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 鍵（`server_name_for`）、登録（`register_sidecar`）、残りの判定（`survives_registration`）、承認（`settings_launch_args`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動の前の登録
