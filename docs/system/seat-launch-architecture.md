# 席の起動の構成

アカウントから席の起動の行を組み立てる部品、Codex の席の二つの起動の経路、起動の行の外に置くもの、各部品の持ち場をまとめる。各機能が何を満たすかは `docs/requirements/` の各ページが持つ。部屋の側の構成は [部屋の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/room-architecture.md) が持つ。

## 起動の行の組み立て

```
アカウント（種別・コマンド・起動オプション・再開コマンド・作業ディレクトリ・キャラクター・環境変数）
  └─ トピックがこのアカウントの id を持つか
       ├─ 持たない → 新規の行 = コマンド + 起動オプション + 種別の作法 + アプリが足すもの
       └─ 持つ     → 再開の行 = 種別の戻り方（または汎用の再開コマンド）+ 起動オプション + アプリが足すもの
  └─ id の差し込み（組み立て終えた行に一度だけ）
  └─ プレビュー（アカウントの窓）と起動は同じ合成を通る
```

| 種別 | アプリが足すもの | 部屋のサーバの登録 |
|---|---|---|
| `Claude Code` | `--session-id`、`--append-system-prompt`（部屋の一文）、`--settings`（承認・兄弟の登録・キャラクター・ステータスライン・hook） | 作業ディレクトリの `.mcp.json` |
| `Codex CLI` | `-c mcp_servers.<自席>={…}`、`-c features.codex_hooks=true`、`--no-alt-screen` | 起動の行だけ（ファイルに書かない） |
| `CLI（汎用）` | `--settings`（承認・兄弟の登録・キャラクター）、起動オプションに書かれた `{session_id}` への id | 作業ディレクトリの `.mcp.json` |

値の秘密（部屋のトークン・セッション操作の capability・app-server のトークン）は起動した子の環境にだけ置き、行・設定・プレビューには変数の名前だけが載る。アカウントの環境変数は、アプリが起動で置く変数（`APP_LAUNCH_ENV`）を上書きできない。

## 部屋のサーバの登録

`Claude Code` と `CLI（汎用）` の席は、作業ディレクトリの `.mcp.json` に（アカウント, トピック）ごとの一本を書き、起動の行の `--settings` で自分の一本を承認し、ほかの一本を止める。

```
起動の組み立て
  1. .mcp.json を読む（壊れていれば何も書かずに拒む）
  2. 止める一覧 = pullcept-room で始まる鍵 − 自分の一本 − 今回の掃除で消える鍵
  3. 自前の --settings とキャラクター・止める一覧が並べば拒む
  4. 登録を書く: 前回の実行のアドレスを持つ pullcept-room のエントリを消し、自分の一本を書く
  5. 行の --settings: enabledMcpjsonServers = [自分の一本]、disabledMcpjsonServers = 止める一覧
  6. 子の環境: PULLCEPT_LAUNCHED_AS（アカウント）・PULLCEPT_LAUNCHED_ROOM（トピック）
CLI が .mcp.json を読み、止められていないサイドカーを起動する
  サイドカー: 受け継いだ LAUNCHED_AS / LAUNCHED_ROOM と、自分のエントリの ACCOUNT_ID / ROOM_ID を比べ、違えば部屋に入らない
```

## Codex の席の二つの経路

| | app-server 方式（標準） | hook 方式（互換） |
|---|---|---|
| 端末で走るもの | `codex resume <会話 id> --remote ws://127.0.0.1:<港> …` | `codex …`（再開は `codex resume <id> …`） |
| 部屋の MCP の定義 | server の行 | CLI の行 |
| 会話 id | `thread/start` の答え | 初回の実会話で `codex-session.mjs` が `/hooks/codex-session` へ知らせる |
| キャラクター | `thread/start`・`thread/resume` の `developerInstructions`（server でだけ style の hook を止める） | Li+ の SessionStart hook が配る（`LI_PLUS_OUTPUT_STYLE` に選択名） |
| 席の様子 | server の知らせ | rollout |

app-server 方式の起動の順序:

```
1. キャラクターを解決する（file mode では helper の hook を一度走らせて本文を受け取り、長さと sha256 を照合）
2. server を起動する: codex <server の option> -c mcp_servers.<自席>={…} -c features.codex_hooks=true
     -c hooks.state={'<style hook の鍵>'={enabled=false}} app-server --listen ws://127.0.0.1:0
     --ws-auth capability-token --ws-token-sha256 <digest>
   標準出力の `listening on:` の行から港を読む
3. アプリが server に繋ぐ（Authorization: Bearer）: initialize → hooks/list（style hook が止まったことの確認）
     → thread/start（再開なら thread/resume）→ 新しい会話なら thread/inject_items で印を一つ
4. 端末で TUI を起動する: codex resume <会話 id> --remote ws://127.0.0.1:<港>
     --remote-auth-token-env PULLCEPT_CODEX_REMOTE_TOKEN <端末の option>
```

`-c hooks.state` は値の側に鍵を書く（`{'<鍵>'={enabled=false}}`）。Codex は `-c` の鍵を `.` で区切るため、パスを含む鍵を `-c hooks.state."<鍵>".enabled=false` の形で書くと割れる。`-c` の値は既存の `hooks.state` に再帰的に混ざるので、その hook の信頼（`trusted_hash`）は残る。

server の停止は三重である: 席ごとの見張り（端末の終わり）、`kill_all_ptys` とアプリのイベントループの終わり（`RunEvent::Exit`）、`KILL_ON_JOB_CLOSE` の job object（アプリのプロセスの終わり）。

## Codex のキャラクターの読み込み役

キャラクターの本文を読むのは Li+ の helper（`.codex/hooks/codex-output-style.py`）だけであり、アプリは `resolve` の metadata を検証し、本文そのものは扱わない（app-server 方式の file mode で `hook` の出力を受け取るときを除く）。root は native の `config/read` が返す project layer から選ぶ。読み込み役の設置と承認は、アカウントの保存のときに native の `config/batchWrite`・`hooks/list` を通して行う。

## 機能と部品の対応

| 機能 | アプリ（src-tauri） | crate | サイドカー | 画面（src） |
|---|---|---|---|---|
| [アカウント設定の保存](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-save.md) | `config.rs` | — | — | `account-dialog.ts` |
| [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) | `session.rs` | `mcp-config`（`codex`・`codex::character`） | `codex-session.mjs`・`codex-project.mjs`・`codex-output.mjs` | `account-dialog.ts` |
| [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) | `session.rs` | `mcp-config`（`codex::style_diagnostic`・`codex::instructions_diagnostic`） | `codex-style.mjs`・`codex-character.mjs`・`codex-project.mjs` | `account-dialog.ts` |
| [アカウントから読み込み役を用意する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-style-setup.md) | `session.rs` | `mcp-config`（`codex::style_setup`） | `codex-style-setup.mjs`・`codex-output.mjs` | `account-dialog.ts` |
| [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) | `codex_app_server.rs`・`config/account.rs` | `mcp-config`（`codex::app_server`） | `codex-style.mjs` | `account-dialog.ts` |
| [起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md) | `session.rs` | `mcp-config` | — | `account-dialog.ts` |
| [再開コマンド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-command.md) | `session.rs` | `mcp-config` | — | `account-dialog.ts` |
| [作業ディレクトリ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/working-directory.md) | — | — | — | `session-controller.ts`・`account-dialog.ts` |
| [部屋のサーバの登録](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-registration.md) | `session.rs` | `mcp-config` | — | — |
| [他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md) | `session.rs` | `mcp-config` | `index.ts`（`SEAT_REFUSAL`） | `account-dialog.ts` |
| [起動とサイドカーの対応](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sidecar-admission.md) | `session.rs`・`room.rs` | `mcp-config`（`codex::admission`） | `admission.mjs`・`index.ts` | — |

席が自分の値と様子をアプリへ届ける経路は [席の報告の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/seat-report-architecture.md)、利用上限の経路は [利用上限の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/usage-limit-architecture.md)、スマホ接続の server と関所は [スマホ接続の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/codex-remote-architecture.md) が持つ。

`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る。それ以外の起動の行の判断で CI で確かめるものは `crates/mcp-config` に置く（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
