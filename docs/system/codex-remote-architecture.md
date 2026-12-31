# スマホ接続の構成

Codex の席をスマホから続けるための server・関所・資格の置き場と、各部品の持ち場をまとめる。各機能が何を満たすかは `docs/requirements/` の各ページが持つ。Codex の席の起動の経路は [席の起動の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/seat-launch-architecture.md) が持つ。Claude Code の席のスマホ接続は、起動の行に `--remote-control` を載せるだけで、ここに部品を持たない（[Claude Code の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-remote-control.md)）。

## 席別と共有の二つの形

スマホ接続を選んだ Codex の席は、ログインを識別できれば共有の形、できなければ席別の形で起動する。スマホ接続を選んでいない席は、どちらでもなく [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) のとおりである。

| | 共有の形 | 席別の形 |
|---|---|---|
| server | 認証 HOME ごとに一つ。最初の席で作り、アプリの終了まで残す。使う席も開いた会話も無いときに限り、設定の違う席の起動で作り直す | 席ごとに一つ。席とともに止まる |
| server の作業先 | アプリデータの `codex-shared-runtime` | アカウントの作業ディレクトリ |
| 保存先（`sqlite_home`） | `codex-seat-sqlite/<SHA-256(名前空間, ログインの識別, 認証 HOME)>` | `codex-seat-sqlite/<SHA-256(トピック, アカウント)>` |
| 部屋の MCP と hook の設定 | 会話ごとの設定（`thread/start`・`thread/resume` の `config`） | server の行 |
| 部屋の資格 | 席ごとの一回限りのファイル（パスだけを会話の設定に載せる） | server の環境 |
| 端末の繋ぎ先 | 席ごとの関所 | その席の server |
| スマホ接続の開始 | server を作ったときに一度 | 席の起動のときに一度 |
| 席の停止 | 関所と見張りと資格を失効させ、会話から離れる。server は残す | server を木ごと止める |

```
共有の形
  席の起動
    auth.json から識別 → 鍵（コマンド・server の行・環境）を作る
    Pool.acquire(認証 HOME, 識別, 鍵)
      無ければ server を起動（codex … -c sqlite_home=… app-server --listen ws://127.0.0.1:0 …）
        → 標準エラーを見張る（中継の 409）→ スマホ接続を一度始める
      あれば識別と鍵を照合（識別が違えば止める）
        鍵が違えば: 止めた席の後始末を待つ（〜12 秒）→ 会話が閉じるのを待つ（〜5 秒）
                    → 使う席も開いた会話も無ければ、server を止めてから起動し直す。あれば止める
    アプリが server に繋ぐ
      再開なら: 会話の予約を待つ（〜12 秒）→ loaded でなくなるのを待つ（〜5 秒）
               → まだ loaded なら codex-thread-hold.log に held の行を書いて止める
      thread/start か thread/resume（部屋の MCP・止める hook・ほかの部屋の MCP の無効を会話の設定に）
      サイドカーの起動補助が資格のファイルを読み、.ready の印を書く（〜30 秒待つ）
      会話を予約する
    関所を立てる（127.0.0.1、席のトークン）→ 端末の TUI を関所へ繋ぐ
  席の停止
    関所を閉じる・資格のファイルを消す
    見張り: ターンの中断（答えを〜5 秒）→ 購読の解除（答えを〜5 秒）→ 予約を外す
            → codex-thread-hold.log に left の行
  アプリの終了
    Pool.close で各 server を一度だけ止める（Windows は job object も）
```

## 秘密の置き場

| もの | 置き場 | 載せないところ |
|---|---|---|
| server のトークン | アプリのメモリ（server には sha256 の digest だけ） | 端末・関所の外・ログ |
| 席のトークン | アプリのメモリと、端末の環境の `PULLCEPT_CODEX_REMOTE_TOKEN` | 行・設定・プレビュー |
| 部屋のトークン・投稿先・起動の capability | 共有の形は席ごとの資格のファイル、席別の形は server の環境 | server の行・CLI の設定 |
| ペアリングの QR とコード | 接続画面の描画の間だけ | 保存・ログ・部屋のイベント |
| ログインの識別 | メモリの中のハッシュ | ログ・行・エラー |

## 記録

| ファイル（`%APPDATA%\org.liplus-project.pullcept\logs\`） | 書くとき |
|---|---|
| `codex-thread-hold.log` | 共有の席の再開を開いたままの会話で止めたとき（`held`）、止めた共有の席の見張りが会話から離れたとき（`left`） |

server 自身は保存先のログ DB に接続ごとの要求を記録している。`held` の行の pid と時刻から、その server のプロセスの行を引ける。

引き方（CLI 0.170.0、2026-11-22 に見た形）:

- ログ DB は `sqlite_home` の `logs_2.sqlite` の表 `logs` で、`RUST_LOG` に関係なく書かれる。行の `process_uuid` は `pid:<pid>:` で始まる。
- 接続の相手は span の `app_server.client_name` で分かる。見張りは `pullcept`、TUI は `codex-tui`、子の会話の取り直しは `pullcept-seat-scope`、スマホは `codex_chatgpt_android_remote` などである。スマホの通知用の購読は、要求の id が `__slingshot_backend_notification_thread_resume__:` で始まる。
- 会話を開き直した接続は `app-server request: thread/resume connection_id=ConnectionId(<n>)` の行、閉じた時は `thread <id> has no subscribers and is idle; shutting down` の行で分かる。
- 会話を持たない行はプロセスごとに 1000 行しか残らず、使っている間は十数分で古い行が消える。server が終われば、そのプロセスの行はそれ以上消えない。

## 機能と部品の対応

| 機能 | アプリ（src-tauri） | crate | サイドカー | 画面（src） |
|---|---|---|---|---|
| [Claude Code の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-remote-control.md) | — | — | — | `account-dialog.ts` |
| [Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md) | `codex_remote.rs`・`codex_app_server.rs` | `mcp-config`（`codex::remote`）・`codex-remote`（`Control`） | — | `codex-remote.ts`・`account-dialog.ts`・`screen/participants.ts` |
| [共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) | `session.rs`・`codex_app_server.rs` | `mcp-config`（`codex::remote`・`codex::app_server`）・`codex-remote`（`pool`・`credential`・`detach`） | `shared-seat.mjs` | `codex-remote.ts` |
| [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md) | `codex_app_server.rs` | `codex-remote`（`gateway`） | — | — |

`crates/codex-remote` の試験は CI で走る。固定版の CLI（`@openai/codex@0.162.1`）を使う試験（`tests/native_shared.rs`）は、モデルを呼ばずに `scripts/test-codex-shared.mjs` から走る。`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
