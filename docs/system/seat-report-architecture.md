# 席の報告の構成

走っている席が自分の値（モデル・エフォート・枠の使用率・コンテキスト・ログイン）と今していることをアプリへ届ける経路と、各部品の持ち場をまとめる。どの経路も端末の出力は読まず、CLI が構造化して渡すものだけを読む。各機能が何を満たすかは `docs/requirements/` の各ページが持つ。部屋のポートと、同じポートが受ける POST の一覧は [部屋の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/room-architecture.md) が持つ。

## 経路

| 席 | 値（`session-stats`） | 今していること（`seat-activity`） |
|---|---|---|
| `Claude Code` | ステータスラインのコマンド（`status.mjs`）が `/hooks/status/<トピック>/<アカウント>` へ JSON を送る。ログインは `.claude.json` | http 型の hook が `/hooks/activity/<出来事>/<トピック>/<アカウント>` へ送る |
| `Codex CLI`（app-server 方式） | 見張りが rollout を読む。ログインは短命の app-server の `account/read` | server の構造化した知らせ |
| `Codex CLI`（hook 方式） | 同上 | 無い（端末の出力と沈黙から決める語だけ） |
| `CLI（汎用）` | 無い（「—」） | 無い（同上） |

```
Claude Code の席
  CLI ──statusLine──> node status.mjs <アドレス> ──POST（Bearer・起動の印）──> 部屋のポート
  CLI ──http hook──────────────────────────────POST（Bearer・起動の印）──> 部屋のポート
  CLI ──SessionStart──> node claude-session.mjs <アドレス> ──POST（Bearer・起動の印）──> 部屋のポート
      会話 id が変わっていれば、席の会話・再開の記録・見張る記録をそちらへ移す（claude_limit）
      → HookSeats::started → seat-activity（起動した席は idle）
      部屋のポート: トークンを確かめる → 起動の印と会話の id を確かめる（claude_limit）
        → SessionStats::read → session-stats（と UsageBook）
        → HookSeats::hear   → seat-activity
  席の見張り（1 秒ごと）: 最後の session-stats を送り直す

Codex CLI の席
  見張り（1 秒ごと）: native id → rollout を探す → 追記分を読む（codex::status）→ session-stats
                      auth.json の更新時刻 → 変われば app-server に account/read → ログイン
```

## 起動の行に載るもの

`Claude Code` の席の `--settings` には、承認（`enabledMcpjsonServers`）・止める登録（`disabledMcpjsonServers`）・キャラクター（`outputStyle`）と並んで、`statusLine` と `hooks` が一つの値（`SeatReport`）として載る。二つは同じ条件で一緒に載り、一緒に落ちる。秘密（部屋のトークン・起動の印）は子の環境にだけ置き、行には変数の名前だけが載る。

## 機能と部品の対応

| 機能 | アプリ（src-tauri） | crate | サイドカー | 画面（src） |
|---|---|---|---|---|
| [Claude Code の席のステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md) | `room.rs`・`claude_limit.rs` | `mcp-config`（`SeatReport`・`claude_limit`） | `status.mjs` | `session-controller.ts` |
| [Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) | `room.rs`・`hook_activity.rs`・`claude_limit.rs`・`pty.rs` | `mcp-config`（`hook_activity`・`claude_limit`） | `claude-session.mjs` | `seat-status.ts` |
| [Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md) | `codex_status.rs`・`codex_limit.rs` | `mcp-config`（`codex::status`・`codex::limit`） | — | `session-controller.ts` |

`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る。それ以外の経路の判断で CI で確かめるものは `crates/mcp-config` に置く（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
