# 部屋の構成

部屋の機能を支える部品、その責任分担、部品の間を流れるもの、部屋とサイドカーの間の約束をまとめる。各機能が何を満たすかは `docs/requirements/` の各ページが、今の形を選んだ理由は [部屋の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/room-decisions.md) が持つ。

## 部品

```
Pullcept (Tauri app)  =  部屋の壁
├── UI Layer (WebView)
│   ├── チャットルーム（メッセージ一覧 / 発言者表示 / 入力欄）
│   └── アカウントとセッション制御（作成 / 編集 / 削除 / 起動）
├── App Layer (Rust)
│   ├── PTY 管理（portable-pty: spawn / write / resize / kill）— 対話セッションの保持
│   ├── 部屋の発言を各セッションの端末へ入力（札付き、打ちかけ・許可待ちの間は待たせる）
│   ├── config（アカウント）/ sessions / トピックの索引とログの永続化
│   ├── ローカル MCP サーバ（既定は github-webhook-mcp のブリッジ）を自分のクライアントとして起動
│   └── Tauri IPC（invoke / emit）
├── MCP Server（Node サイドカー、席ごとに CLI が起動）
│   ├── initialize: instructions で部屋の作法と札の読み方を配る
│   ├── tool: say_to_room（エージェント → 部屋。発言する唯一の道具）
│   └── tool: 読み出しと操作（read_room_history / list_room_topics / search_room_history / my_usage / status / update_work_status /
│             list_account_sessions / account_session_status / control_account_session /
│             mcp_server_status / restart_mcp_server）
└── CLI Processes（PTY 経由の対話セッション）
    └── モデル・ツール・認証・MCP 接続は CLI 側が持つ
```

| 所有者 | 持つもの |
|---|---|
| アプリ | 部屋の壁、発言者の識別、会話の並び（床）、ログ、セッションの起動と保持、部屋からエージェントへの入力路（端末への入力と札）、ローカル MCP サーバ |
| MCP サーバ（サイドカー） | エージェントから部屋への出力路と読み出し、部屋の作法（instructions と道具の説明）、拒否された下書き |
| CLI | モデル、ツール、認証、MCP 接続、Li+ の全層 |

## 会話ループ

```
[参加者の発言] → 部屋（床の判定・ログ・画面への room-message）
                  →（発言者以外の各セッションの端末へ入力。一行目は札）
                    [CLI 対話セッション（PTY 保持）]
                         ↓ MCP tool 呼び出し（say_to_room）
                    サイドカー → 部屋 → [メッセージ一覧へ追加＋他のセッションの端末へ入力]
```

人の発言もセッションの発言も通知も、部屋の中では同じ一つの配送処理を通る。違うのは札に載る `role` だけである（[発言の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md)）。アプリは端末へ書くが、端末の出力を会話の情報源として読まない。

## 部屋プロトコル（アプリ ⇔ サイドカー）

- 部屋ソケットは**アプリが host、サイドカーが client** である。CLI がサイドカーを起動するため、アプリからは起動の時点もポートも決められない。往復が成立しないときに最初に疑う箇所である。
- 待ち受けは `127.0.0.1` の OS が割り当てるポートで、接続にはアプリの起動ごとに作る Bearer トークンを要する（同じ PC のほかのプロセスも届くため）。ポート・トークン・部屋（トピック）の id・席の名前などは、起動のたびに CLI へ渡す MCP の登録の env としてサイドカーへ届く。
- フレームは JSON で、1 メッセージ 1 フレームである。プロトコルの版は 13。部屋とサイドカーは同じアプリの同梱物から起動するため版が食い違わず、旧フレームとの互換は持たない。フレームの形が変わり、サイドカーの側が気づく必要があるときに版を上げる。未知の `type` は拒まず無視する。

| 向き | type | フィールド |
|---|---|---|
| サイドカー → 部屋 | `hello` | `protocol` / `name` / `room`（任意） / `hue`（任意） / `account_id`（任意） |
| サイドカー → 部屋 | `post` | `message_id` / `content` / `to`（任意、名前の並び） / `ts` / `last_seen`（任意） |
| 部屋 → サイドカー | `post_result` | `message_id` / `delivered` / `missed`、または `error` |
| サイドカー → 部屋 | `history` | `request_id` / `limit`（任意） / `before`（任意） / `around`（任意） / `topic`（任意） |
| 部屋 → サイドカー | `history_result` | `request_id` / `posts` / `has_more` / `has_newer`（`around` のとき） / `archived_at`（アーカイブ済みのとき）、または `request_id` / `error` |
| サイドカー → 部屋 | `topics` | `request_id` / `include_archived`（任意） |
| 部屋 → サイドカー | `topics_result` | `request_id` / `topics`（一件ごとに `topic_id` / `title` / `last_post_at`（任意） / `post_count`（読めなければ null） / `archived_at`（`include_archived` のとき））、または `request_id` / `error` |
| サイドカー → 部屋 | `search` | `request_id` / `phrase` / `topic`（任意） |
| 部屋 → サイドカー | `search_result` | `request_id` / `result`（`found` / `more_topics` / `more_posts` / `unread` / `more_unread`）、または `request_id` / `error` |
| サイドカー → 部屋 | `usage` | `request_id` |
| 部屋 → サイドカー | `usage_result` | `request_id` / `five_hour`（任意） / `seven_day`（任意） / `received_at`（任意） / `context`（任意） / `context_received_at`（任意）、または `error` |
| サイドカー → 部屋 | `room_status` / `work_status_update` / `session_list` / `session_status` / `session_control` / `mcp_server_status` / `mcp_server_restart` | `request_id` と各要求の引数 |
| 部屋 → サイドカー | `session_result` | `request_id` / `result`、または `request_id` / `error` |
| 部屋 → サイドカー | `identity` | `nickname` / `name`（席の今の呼び名と元の名前） |

- **部屋はサイドカーへ `post` を送らない。** 部屋で言われたことは、アプリが端末へ打って届ける。
- **`speaker` はサイドカーが送らない。** 部屋が、フレームの届いた接続の `hello` の名前から刻む。送り手は他人を騙れない。
- **要求と答えは id で対応させる。** `post_result` は `message_id`、その他は `request_id` で対応を取り、答えは要求した接続にだけ返す。到着の順では決めない。
- **部屋はトピックごとに在り、接続は最初の `hello` が名指した部屋に留まる。** 名指しの無い接続、アプリが持たない部屋を名指した接続は、どの部屋にも着席せず、要求には理由（`error`）を返す。別の部屋を名指す二度目の `hello` は、席の移動にならない。
- **色相は宣言したときだけ送る。** 色を選ばずに参加する接続は `hue` を鍵ごと省き、部屋は名前から色を導く。
- **名簿の同一性は接続に置く。** `account_id` は任意の名乗りであり、同一性には使わない。読むのは、打つ端末、札の `role`、自分の数字を引く席、の三つだけである。自分の発言の抑止は、部屋が接続ごとに振る origin で行い、origin は wire に出ない。
- **画面の人も同じ席の種類で各部屋に座る。** 画面の人は `room_join` で名乗り、アプリがそれを持って、画面が開いた部屋（後から開くものも）のすべてに同じ接続 id で座らせる。名乗り直しもその全部に届く。画面の発言は `room_post` でトピックを名指して送る。画面へは、どの発言も `topic_id` と `own`（この画面の人の発言か）を持つ同じ `room-message` イベントで届き、名簿のイベント（`room-participants`）も部屋を名指す。画面は送った時に自分で行を足さず、届いたイベントで描く。

同じポートは、プロトコルではない POST も受ける（最初のバイトで WebSocket の upgrade と分ける。どれも部屋のトークンを要し、席・床・ログに触れない）。

| パス | 送り手と中身 |
|---|---|
| `/hooks/status/<トピック>/<アカウント>` | Claude Code の席のステータスライン（モデル・エフォート・枠の使用量） |
| `/hooks/activity/<出来事>/<トピック>/<アカウント>` | Claude Code の席の http 型 hook（ツール・許可待ち・サブエージェントの始まりと終わり） |
| `/hooks/claude-limit/<トピック>/<アカウント>` | Claude Code の席の利用上限の知らせ |
| `/hooks/claude-session/<トピック>/<アカウント>` | Claude Code の席の `SessionStart` の会話 id |
| `/hooks/codex-session` | Codex の席の native SessionStart の会話 id |
| `/room/sidecar-admission` | サイドカーの `initialize` 前の起動の照合 |

`/hooks/status` は [Claude Code の席のステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md)、`/hooks/activity` と `/hooks/claude-session` は [Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) が扱いを述べ、経路の全体は [席の報告の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/seat-report-architecture.md) が持つ。`/hooks/claude-limit` は [Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md)、`/hooks/codex-session` は [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)、`/room/sidecar-admission` は [起動とサイドカーの対応](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sidecar-admission.md) が扱いを述べ、利用上限の経路の全体は [利用上限の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/usage-limit-architecture.md) が持つ。

## サイドカーの起動形

MCP の登録に書く起動コマンドは絶対パスだけで組み、名前による解決を含めない。サイドカーを起動するのは CLI であり、その作業ディレクトリはユーザーのプロジェクトであるため、名前で引くものはそこで引かれてしまう。

インストール版は同梱の Node.js でまとめた束を走らせる（`command` = `<pullcept>/node.exe`、`args` = [`<pullcept>/sidecar/index.mjs`]）。開発用のフォルダーは tsx で TypeScript を走らせる（`command` = `node`、`args` = [`<pullcept>/node_modules/tsx/dist/cli.mjs`, `<pullcept>/sidecar/src/index.ts`]）。どちらを使うかと見つける順は [インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md) が持つ（#699）。

## MCP サーバの実装方式

サイドカーは Node のプロセスとして同梱する。Rust へ移してアプリに内蔵する形より、実証済みの参照実装をそのまま使え、MCP の仕様への追随が軽い。代わりにプロセスが一つ増える。Node.js そのものもインストーラーに同梱し（#699、マスター判断 2026-12-09）、使う人が Node.js を入れなくても席が動くようにする。

## 再利用の範囲

PTY 層と config 層は liplus-desktop から移植して使う。CLI の出力を解析して会話の情報源とする部品（`stream_parser.rs`、`spawn_stream_pty` / `spawn_stream_pipe`）は引き継がない。

## 機能と部品の対応

| 機能 | アプリ（src-tauri） | crate | サイドカー | 画面（src） |
|---|---|---|---|---|
| [発言の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md) | `room.rs`・`pty.rs` | `terminal-input`・`mcp-config`（`prompt_hold`） | 作法 | — |
| [再起動の後の受け渡しと最初の挨拶](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/restart-delivery.md) | `session_control.rs`・`room.rs`・`codex_app_server.rs` | `mcp-config`（`prompt_hold`・`session_control`・`codex::prompt_turn`）・`terminal-input` | 作法 | — |
| [添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-attachments.md) | `room_log.rs` | `topic-index` | — | `screen/composer.ts`・`screen/messages.ts` |
| [宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md) | `room.rs` | `room-floor` | `say_to_room` の `to` | `main.ts`・`screen/messages.ts` |
| [床](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-floor.md) | `room.rs` | `room-floor` | `say_to_room`・下書き | `main.ts`・`screen/messages.ts` |
| [部屋の作法と署名](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md) | — | `terminal-input`（札の綴り） | `instructions`・道具の説明 | — |
| [部屋のログ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-log.md) | `room_log.rs`・`room.rs` | `topic-index` | — | — |
| [トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md) | `session.rs`・`room.rs`・`room_log.rs` | `topic-index`・`mcp-config` | `read_room_history` | `screen/topics.ts` |
| [席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-usage.md) | `room.rs`・`claude_limit.rs`・`codex_status.rs` | `mcp-config`（`usage`） | `my_usage` | — |
| [webhook の通知](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/webhook-notification.md) | `webhook.rs`・`room.rs` | `webhook-bridge` | `webhook-bridge.mjs` | `screen/messages.ts` |
| [ローカル MCP サーバ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/local-mcp-servers.md) | `app_mcp.rs` | `mcp-servers` | `mcp_server_status`・`restart_mcp_server` | `account-dialog.ts` |
| [AI からのセッション操作](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-control.md) | `session_control.rs` | `mcp-config`（`session_control`） | セッション操作の道具・`admission.mjs` | — |
| [参加者と状態の読み出し](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-status.md) | `room_status.rs` | `mcp-config`（`room_status`） | `status` | — |
| [作業記録と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/work-status.md) | `work_status.rs`・`webhook.rs` | `mcp-config`（`work_status`・`status_projection`・`mcp_observer`） | `update_work_status`・`status` | — |
| [設定メニューと表示の寸法](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/display-settings.md) | — | — | — | `display-settings.ts` |

`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る。それ以外の判断で CI で確かめたいものは tauri に依らない crate に置く（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
