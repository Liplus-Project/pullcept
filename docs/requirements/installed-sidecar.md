# インストール版のサイドカー

## 目的

インストーラーで入れた Pullcept を、開発用のフォルダーも Node.js も無い PC で単体で起動し、席を動かせるようにする（#699）。席の部屋のサーバ、ステータスライン、Codex の補助、webhook のブリッジは、どれもインストーラーが持ち込んだものだけで走る。開発用のフォルダーから `tauri dev` で動かす流れは変えない。

## 要求

- **R-1 Node.js を同梱する** — インストーラーは、版と SHA-256 を固定した Node.js 22（22.12.0 以上）の `node.exe` を、`pullcept.exe` の隣に置く（Tauri の `bundle.externalBin`、`binaries/node`）。`node.exe` はビルドのときに nodejs.org から取り、ハッシュが合わなければビルドを止める。リポジトリには入れない。
- **R-2 サイドカーを JavaScript にまとめて同梱する** — `sidecar/src/index.ts` と、それが使うパッケージを esbuild で一つの `index.mjs` にまとめる。`webhook-bridge.mjs` も `github-webhook-mcp` ごと一つにまとめる。Node.js の組み込みだけを使う補助（`status.mjs`・`claude-session.mjs`・`shared-seat.mjs`・`codex-session.mjs`・`codex-character.mjs`・`codex-project.mjs`・`codex-style.mjs`・`codex-style-setup.mjs`）はそのまま写す。インストーラーはこれらをリソースの `sidecar/` に置く。tsx と `node_modules` は同梱しない。
- **R-3 まとめた束はパッケージの隣を読まない** — `github-webhook-mcp` が自分の版を読む `require("../package.json")` は、まとめるときに版の文字列へ置き換える。置き換えた後の束に `require("../package.json")` が残っていれば、ビルドを止める。
- **R-4 見つける順** — サイドカーは次の順で探す。(1) `PULLCEPT_SIDECAR_ENTRY` と `PULLCEPT_SIDECAR_RUNNER` が両方あればそれ。(2) `pullcept.exe` の隣の `node.exe` と、リソースの `sidecar/index.mjs` が両方あればインストール版（ランナーは無い）。(3) 作業ディレクトリから 4 階層上までの `sidecar/src/index.ts` と `node_modules/tsx`（開発用のフォルダー。Node.js は PATH の `node`）。`PULLCEPT_SIDECAR_NODE` はどの場合も Node.js を差し替える。どれも見つからなければ、入れ直しを促す日本語の文で起動を断る。
- **R-5 すべて同じ Node.js で走らせる** — 見つけた Node.js で、次をすべて起動する：Claude Code の席の `.mcp.json` の部屋のサーバ（`command` が Node.js、`args` がランナーと入口、インストール版は入口だけ）、ステータスライン、Codex の席の部屋のサーバ（起動の行の `-c` と共有接続の `shared-seat.mjs`）、Codex CLI 方式の `SessionStart` hook、Codex の補助（output style・キャラ探索・project discovery・承認設定）、webhook のブリッジ。PATH の `node` を名前で引くのは開発用のフォルダーのときだけである。
- **R-6 シェルを通る行の Node.js** — ステータスラインと Codex の hook はシェル（Git Bash か PowerShell など）を通る。両方のシェルが同じに読む引用の形は無いため、パスは引用せず、ASCII の英数字と `/ : . _ - ~` だけの語（先頭に `~` を置かない）で書く。そのまま書けないパス（空白・`(`・ASCII 外の文字を含む）は Windows の短い名前（8.3 形式、`C:/PROGRA~1/…`）に直して書く。短い名前も無ければ、ステータスラインは載せずに起動し（[ステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md) R-3）、Codex の hook も登録せずに起動する。hook を外したときは、そのことと、その席の会話 id が記録されないことを起動のお知らせで画面に出し、アプリのログにも残す（[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) R-8、#701）。
- **R-7 既にある webhook のブリッジの登録を移す** — `mcp-servers.json` のうち、アプリ自身のブリッジ（Node.js で `sidecar/src/webhook-bridge.mjs` か `sidecar/webhook-bridge.mjs` を一つだけ走らせるもの）は、名前の `node` で走るのにこの実行が自分の Node.js を持つとき、指すファイルが無くなったとき、またはパスが Windows の verbatim の接頭辞（`\\?\`）を持つとき（R-10）、この実行の Node.js とブリッジに書き換える。`env` と他の欄、他のエントリはそのまま残す。動いていて自分の Node.js を名指すエントリは書き換えない。
- **R-8 開発の流れは変えない** — 同梱物の設定は別のファイル（`src-tauri/tauri.bundle.conf.json`）に置き、`npm run tauri:build`（`tauri build --config src-tauri/tauri.bundle.conf.json`）だけが読む。`tauri dev` と `tauri.conf.json` だけのビルドは `node.exe` もまとめた束も要らず、開発用のフォルダーの `sidecar/src` を tsx で走らせる。
- **R-9 ライセンス** — 同梱する Node.js のライセンスと、束に入ったパッケージの表記を `THIRD-PARTY-NOTICES.txt` に載せる（[第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md) R-7）。
- **R-10 外へ渡すパスは verbatim にしない** — Tauri が渡すリソースのディレクトリは Windows の verbatim の形（`\\?\C:\…`）で来る（`canonicalize` を通るため）。Node.js はこの形の入口をドライブからの相対と読んで止まる（`EISDIR: illegal operation on a directory, lstat 'C:'`）。アプリが他のプロセスへ渡すパス——`.mcp.json`、ステータスライン、Codex の部屋のサーバの表と hook、`mcp-servers.json`、子プロセスの起動——は、接頭辞を外した形（`C:\…`、UNC は `\\server\share\…`）で書く（#699、実機で不合格だった 918ef70 の原因）。

## 適用範囲

- Windows の x64 版だけ。Node.js の固定は `x86_64-pc-windows-msvc` と `x86_64-pc-windows-gnu` の二つの名前で置く。
- 使う AI の CLI（Claude Code・Codex CLI）は同梱しない。各自が入れて認証する。
- Codex の output style のフックが使う Python は同梱しない（`codex/style_setup.rs`）。この要求の外である。

## 合格条件

- **R-1**・**R-2** — インストーラー（NSIS と、英語・日本語の MSI）のそれぞれの中に、`pullcept.exe` の隣の `node.exe` と、`sidecar/` の `index.mjs`・`webhook-bridge.mjs`・補助がある。
- **R-2**・**R-5** — 同梱の `node.exe` で `sidecar/index.mjs` を起動すると、stdio の MCP の `initialize` に答える。部屋の往復のテストが、tsx の代わりにまとめた束と同梱の Node.js で通る。
- **R-3** — 同梱の `node.exe` で `sidecar/webhook-bridge.mjs` を起動すると、モジュールが見つからずに落ちることなく、標準入力の終わりで終わる。webhook のブリッジのテストが、まとめた束と同梱の Node.js で通る。
- **R-5** — インストール版の Claude Code の席の `.mcp.json` は、`command` に同梱の Node.js、`args` に `index.mjs` だけを持つ。Codex の部屋のサーバの表も同じ Node.js とランナーの無い引数を持つ。
- **R-6** — 空白を含む Node.js のパスは、ステータスラインにも hook にもそのままは載らない。8.3 形式の語は載る。語にできない Node.js のパスでは、hook は書かれず、起動は止まらない。
- **R-7** — 開発用のフォルダーが書いた `node` のブリッジのエントリは、インストール版を起動すると同梱の Node.js に移り、`env` は残る。verbatim のパスを持つエントリは接頭辞の無いパスに移る。
- **R-8** — `node.exe` を置いていない開発用のフォルダーで `tauri dev` が起動する。
- **R-10** — verbatim のリソースのディレクトリから作った `.mcp.json`・ステータスライン・Codex の表と hook・`mcp-servers.json` に `\\?\` が出ない。
- 完了条件（PR だけでは満たせない）：Node.js が PATH に無い実機に NSIS と MSI を入れ、Claude Code の席・Codex CLI の席・Codex の app-server の席が起動して投稿でき、webhook のブリッジがつながること。

## 確認方法

- **R-1**・**R-2** — CI の `installer` ジョブ（`npm run tauri:build` の後の `scripts/check-bundle.mjs`：二つの MSI をそれぞれ `msiexec /a` で展開して中身を確かめ、NSIS は 7-Zip で一覧する）。`sidecar/test/third-party-notices.test.mjs`「the sidecar bundle's packages and the shipped Node.js carry notices, and the installer carries both (#699)」（`tauri.bundle.conf.json` の `externalBin` と `resources`）。
- **R-2**・**R-3**・**R-5** — CI の `check` ジョブの「Test the bundled sidecar on the Node.js the installer ships」（`PULLCEPT_TEST_NODE`・`PULLCEPT_TEST_SIDECAR_DIR` で `sidecar/test/round-trip.test.mjs` と `sidecar/test/webhook-bridge.test.mjs` を束に向ける）。`scripts/check-bundle.mjs` が二つの MSI のそれぞれから展開した `node.exe` で `index.mjs` の `initialize` と `webhook-bridge.mjs` の起動を確かめる。R-3 の束の検査は `scripts/build-sidecar.mjs` の `checkBundle`。
- **R-5** — `mcp-config` の `an_installed_app_registers_its_own_node_and_the_bundled_entry`、`an_installed_app_runs_the_room_server_on_its_own_node_with_no_runner`。`sidecar/test/shared-seat.test.mjs`「seat bootstrap runs a bundled entry alone, with it as argv[1] (#699)」。
- **R-6** — `mcp-config` の `the_status_line_runs_on_the_node_the_app_ships_written_as_a_line_word`、`a_line_word_takes_a_tilde_inside_a_path_and_nothing_else_more`、`the_session_hook_runs_on_the_node_it_is_given_as_a_line_word`、`a_session_hook_whose_node_has_no_line_word_is_skipped_and_writes_nothing`。8.3 形式への変換そのもの（`session::line_path`）は未。
- **R-7** — `mcp-servers` の `an_installed_app_moves_the_bridge_a_development_tree_wrote_onto_its_own_node`、`a_verbatim_bridge_entry_is_moved_onto_a_plain_path`、`a_bridge_on_a_node_it_names_is_left_unless_its_files_are_gone`、`the_own_bridge_is_recognised_by_shape_only`。
- **R-10** — `mcp-config` の `a_verbatim_path_is_written_without_its_prefix`、`no_generated_launch_carries_a_verbatim_prefix`、`no_codex_launch_or_hook_carries_a_verbatim_prefix`、`the_shared_room_server_carries_no_verbatim_prefix`。`mcp-servers` の `a_verbatim_bridge_entry_is_moved_onto_a_plain_path`。
- **R-4**・**R-8** — 未（手元で `tauri dev` の起動を見た）。

## 実現

- [scripts/build-sidecar.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/build-sidecar.mjs) — 束のまとめ方、`package.json` の置き換え、Node.js の版と SHA-256
- [src-tauri/tauri.bundle.conf.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/tauri.bundle.conf.json) — インストーラーの同梱物（`externalBin`・`resources`）と `beforeBuildCommand`
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 見つける順（`resolve_sidecar`）、シェルを通る行のパス（`line_path`）
- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — `Sidecar`、`.mcp.json` の起動形、ステータスラインの語（`line_word`）
- [crates/mcp-config/src/codex.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex.rs) — Codex の部屋のサーバの表と hook
- [crates/mcp-servers/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-servers/src/lib.rs) — ブリッジの既定と移し替え（`default_file`・`migrate_bridge`）
- [scripts/check-bundle.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/check-bundle.mjs) — インストーラーの中身と起動の検査
