# 利用上限の構成

席が利用上限で止まったことを読み、部屋に知らせ、解除後に再開を促す経路と、各部品の持ち場をまとめる。どの経路も端末の出力は読まず、CLI が構造化して書くもの（会話の記録・rollout）と、Codex の app-server の答えだけを読む。各機能が何を満たすかは `docs/requirements/` の各ページが持つ。値と様子の経路は [席の報告の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/seat-report-architecture.md) が持つ。

## 二つの席の違い

| | `Claude Code` | `Codex CLI` |
|---|---|---|
| 止まりを読む所 | 親の会話の記録（`projects/<project>/<親 id>.jsonl`）の拒否 | rollout の `task_complete` の `usage_limit_exceeded` |
| 子の止まり | `StopFailure` の http 型 hook（`/hooks/claude-limit/…`） | 扱わない |
| 解除の判断 | 記録の正常な親の応答（回復）。再開の指示は解除予定時刻に打つ | app-server の `account/rateLimits/read` が `ordinaryUsageAllowed: true` と答えたとき |
| 再開の指示を打つ時 | 解除予定の 30 秒後（分からなければ打たない） | 解除を確かめたとき |
| 起動をまたぐ印 | 親の記録に残る答えられていない最後の拒否 | `mailboxes/<トピックの id>.json` |
| 記録 | `logs\claude-resume.log` | `logs\codex-resume.log` |

```
Claude Code の席
  起動の前: 親 id・記録の範囲・起動の時刻・印（PULLCEPT_CLAUDE_LAUNCH）を ClaudeLimits に登録
            起動の前の記録の末尾が拒否なら「制限中」から始め、再開の予定を組み直す
  報告（ステータスライン・hook・StopFailure）: 印と会話の id を確かめ、記録の path を結び付ける
  見張り（1 秒ごと、席を占める起動の端末についてだけ）:
    記録の追記分を読む → 拒否／正常な応答 → 「制限中」・止まりの知らせ・予定
    予定の時刻 → 部屋へ知らせ → 端末へ再開の指示（許可待ちなら預かる）
    session-stats を送り直す

Codex CLI の席
  起動: 印のファイルを読み、印があれば止まった状態から始める（Limiter::open）
  見張り（rollout と同じ 1 秒ごとの一本）:
    rollout の追記分 → ターンの始まり・終わり・解除時刻
    利用上限の終わり → 印を書く → app-server に一度聞く → 部屋へ止まりの知らせ
    予定の時刻 → app-server に聞く（codex app-server を一つ起動、stdio、20 秒）
      true → 部屋へ解除の知らせ → 錠の内で 解放・印を消す・端末へ再開の指示
    session-stats を送り直す（止まっている間の使用率は答えの値）
```

## 知らせ

アプリの知らせはどれも、発言者 `Pullcept（自動通知）`・`role` `app` で、本文の末尾に「（この通知への返信は不要。続きの作業があればそのまま進めてね）」を付け、部屋の床とログを通して配る。その知らせの元になった席の端末へは打たない。再開の指示の札の `message_id` は、打つ直前に部屋へ出した知らせの id であり、席が次の `say_to_room` の `last_seen` に使える。

## 機能と部品の対応

| 機能 | アプリ（src-tauri） | crate | サイドカー・スクリプト | 画面（src） |
|---|---|---|---|---|
| [Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md) | `codex_limit.rs`・`codex_status.rs` | `mcp-config`（`codex::limit`・`codex::status`）・`topic-index`（`mailboxes_path`） | — | `seat-status.ts` |
| [Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) | `claude_limit.rs`・`session.rs`・`room.rs` | `mcp-config`（`claude_limit`・`claude_notice`） | — | `seat-status.ts` |
| [解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md) | `claude_limit.rs`・`hook_activity.rs` | `mcp-config`（`claude_resume`・`claude_notice`・`hook_activity`） | — | — |
| [再開の指示を切る](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-notice.md) | `config.rs`・`config/account.rs`・`claude_limit.rs`・`codex_limit.rs` | — | — | `account-dialog.ts` |
| [利用上限の知らせの移行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/limit-notice-migration.md) | `room.rs`・`session.rs` | `room-floor`・`mcp-config`（`claude_notice`） | `scripts/notify-stop-migration.ps1`・`scripts/install-notify-stop-migration.ps1` | — |

`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る。それ以外の判断で CI で確かめるものは `crates/mcp-config` に置く（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
