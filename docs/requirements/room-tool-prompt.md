# 部屋の道具の名を起動時に渡す

## 目的

部屋の発言だけで動き出した席が、道具の一覧や部屋の作法がまだ届いていなくても、部屋へ返す手段を知っているようにする。端末に返事を書いて部屋には何も届かない状態を、最初のターンの前に防ぐ。

## 要求

- **R-1 一文の中身** — 席に渡す一文は、部屋へ発言する道具の完全名（`mcp__<登録の名前>__say_to_room`）、端末への出力が部屋に届かないこと、道具の一覧が届く前でもその名前で呼ぶこと、部屋の詳しい作法は部屋の MCP サーバ（`mcp__<登録の名前>`）の instructions に在り届いたらそれに従うこと、だけである。会話の作法そのものは写さない。
- **R-2 経路に依らない文面** — 文面は部屋の入力の経路（channel など）を前提にしない。ASCII の英語で書く。
- **R-3 Claude Code の席** — 種別 `Claude Code` の起動の行に `--append-system-prompt` で載せる。新規の起動の行と再開の行の両方である。
- **R-4 Codex の席** — 種別 `Codex CLI` の app-server 方式の席には、同じ関数（`Cli::room_system_prompt`）で作った同じ文面を `developerInstructions` で渡す（[Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) R-5）。hook 方式の席の起動の行には載せない。その席は部屋の作法をサイドカーの `instructions` だけで受け取る。
- **R-5 汎用の CLI には載せない** — 種別 `CLI（汎用）` の起動の行には載せない。
- **R-6 自分で書いた行には足さない** — 起動オプションに `--append-system-prompt` か `--append-system-prompt-file` が既に在る行には足さない。拒まずに、その行をそのまま使う。
- **R-7 載せられなければ載せない** — 文面が起動の行に載せられる文字（`line_safe_text`：ASCII の英数字・空白・`/ : . _ -`）に収まらなければ、一文を載せずに起動する。起動は止めない。

## 適用範囲

- 起動の時点で席に渡す一文。部屋の作法の本文は [部屋の作法](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md) が持つ。
- 既に在る会話の再開では、行に載せても効かないことがある。Claude Code は system prompt を会話ごとに一度記録し、`/compact` までその記録を送り続ける（CLI の文字列、2.1.273。実機では見ていない）。

## 合格条件

- **R-1** — `Claude Code` の起動の行に、そのアカウントとトピックの登録の名前を含む `mcp__…__say_to_room` が載る。
- **R-4** — `Codex CLI` の席に渡す文面が、同じ登録の名前で `Claude Code` の席の文面と一致する。
- **R-5** — `CLI（汎用）` の起動の行に `--append-system-prompt` が載らない。
- **R-6** — 起動オプションに `--append-system-prompt "be brief"` を書いたアカウントの行に、二つ目は足されない。
- **R-7** — 登録の名前が長くても、文面には `cmd.exe` が反応する文字が無い。

## 確認方法

- **R-1**・**R-3**・**R-4** — `mcp-config` の `a_seat_is_told_the_full_name_of_the_tool_the_room_is_spoken_to_through`。
- **R-2**・**R-7** — `mcp-config` の `what_a_seat_is_told_carries_nothing_a_shell_on_the_way_acts_on`。
- **R-5** — `mcp-config` の `a_kind_naming_no_cli_is_handed_nothing_of_the_apps`。
- **R-6** — `mcp-config` の `a_line_that_already_appends_a_system_prompt_is_not_given_a_second_one`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 文面（`Cli::room_system_prompt`）、行への足し方（`system_prompt_launch_args`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — Codex の席への受け渡し
