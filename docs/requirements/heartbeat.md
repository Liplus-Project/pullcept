# ハートビート

## 目的

指示を待たずに、手の空いている席へ定期的にターンを渡す。起きた席が、今ある仕事の続きをするか、何もせずに終えるかをその場で決める（#683）。アカウントごとに指示文を添えられ、席が毎回することを忘れずに済む（たとえば自分の GitHub の受信箱を見る、#777）。

## 要求

- **R-1 設定の場所** — アカウントの窓の「ハートビート」の項目（[アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) R-5）に「ハートビート」のオン／オフ、「ハートビートの間隔（分）」、「ハートビートを始める時刻」、「指示文」がある。この項目は種別が `Claude Code` と `Codex CLI` のときだけ在る。`config.json` のアカウントの `heartbeat`（真偽値）・`heartbeat_minutes`（分）・`heartbeat_start`（`HH:MM`、この PC の時刻）・`heartbeat_text`（文字列）に保存する。
- **R-2 既定** — 欄の無いアカウントは、切・30 分・07:00・指示文なしとして読み、ファイルは書き換えない。間隔は 5〜1440 分に収め、時刻が `HH:MM` として読めなければ 07:00 とする。指示文は前後の空白を除いて保存する。ほかの種別ではオン／オフを切として保存する。
- **R-3 タイマーは一つ** — アプリにタイマーを一つ置き、15 秒ごとに稼働中の席を見る。席（トピックとアカウントの組）ごとに次に起こす時刻を持ち、その時刻が来た席だけを扱う。
- **R-4 最初の時刻をずらす** — 席の最初の時刻は、その席を初めて見てから間隔ぶん後に、席ごとに決まる 0〜5 分を足した時刻とする。同時に見た席が同時に起きない。設定を変えた席、切った席、起動し直した席は、そこから数え直す。
- **R-5 手の空いている席にだけ渡す** — 時刻が来たとき、席が作業中か利用上限で止まっていれば渡さない。開始時刻より前（この PC の時刻で 0:00 から開始時刻まで）も渡さない。飛ばした分はあとからまとめて渡さず、次の時刻は一間隔後とする。PC が眠っていて時刻を何度か過ぎていても、渡すのは一度である。
  - `Claude Code`：その起動の hook が待機中を言い（`HookSeats::idle`）、親が利用上限で止まっていない。
  - `Codex CLI`：app-server 方式の席で、非公開の入力が一つも途中に無く、会話が待機中であり（`PromptTurns::ready`）、利用上限で止まっていない。hook 方式の席には渡さない。
- **R-6 部屋に出さない** — ハートビートは部屋に投稿せず、部屋のログにも残らない。席の入力にだけ、`role` が `app` で `message_id` の無い非公開の入力として届く（[再起動の後の受け渡しと最初の挨拶](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/restart-delivery.md) R-1、読み方は [部屋の作法と署名](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md) R-4）。`Claude Code` では端末へ打ち、`Codex CLI` では席の会話へ `turn/start` でターンを始める。
- **R-7 文面** — 文面は「ハートビート」の一語で始まる。アカウントに指示文があれば、次の行に続ける。指示文が空（空白だけを含む）なら一語だけを渡す。指示文に何を書くかはアカウントの持ち主が決め、そのほかの指示や説明は足さない。続けるか何もせずに終えるかは席が決める（#777 で、一語だけとした #683 の決まりを改めた）。
- **R-8 毎回読む** — 設定は起動の時点で持たず、タイマーの一回ごとに `config.json` から読む。稼働中の席にも効く。
- **R-9 記録** — 時刻が来た席ごとに、app data の `logs/heartbeat.log` へ一行を書く：時刻・結果（`delivered`／`undelivered`／`skipped busy`／`skipped before_start`）・トピック・アカウント・端末。

## 適用範囲

- 種別 `Claude Code` と、app-server 方式の `Codex CLI` のアカウントの席。
- 席が返す「次は何分後」で間隔を伸び縮みさせる仕組みは持たない（後回し）。

## 合格条件

- **R-1**・**R-2** — 欄の無い旧いアカウントは切・30 分・07:00・指示文なしで開き、入れて保存した値が開き直しても残る。`CLI（汎用）` の窓には「ハートビート」の項目が無い。
- **R-3**〜**R-5** — 入れた席の空いているときに約 30 分おきに一度ずつ届き、作業中・利用上限中・開始時刻前の分は届かず、あとからまとめても届かない。
- **R-6** — 届いたハートビートが部屋のログにも会話面にも出ない。
- **R-7** — 指示文の無いアカウントの席には「ハートビート」の一語だけが届き、指示文のあるアカウントの席にはそのあとに指示文が届く。

## 確認方法

- **R-1**・**R-2** — `sidecar/test/frontend-lifecycle.test.mjs`「heartbeat: legacy accounts are off at 30 minutes from 07:00 with no instruction, values round-trip, saved off for other kinds (#683, #777)」。項目が `Claude Code` と `Codex CLI` にだけ在ることは `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-5: …」。`mcp-config` の `heartbeat_missing_is_off_with_defaults_and_saved_values_survive`、`saved_values_are_read_within_range`。
- **R-3**〜**R-5** — `mcp-config` の `heartbeat::tests`（`a_free_seat_gets_one_heartbeat_per_interval`、`a_busy_seat_is_skipped_and_nothing_is_saved_up`、`nothing_is_handed_before_the_start_of_day`、`off_or_gone_seats_are_forgotten_and_start_over`、`changed_settings_start_the_seat_over`、`seats_seen_together_have_different_first_times`）と、`codex::prompt_turn` の `ready_needs_a_free_line_and_an_idle_thread`。席の空きの読み取りと配送は CI では未。実機では 2026-12-09 に、30 分おきの配送と、作業中・開始時刻前の飛ばしを `logs/heartbeat.log` と席で確かめた（[#683](https://github.com/Liplus-Project/pullcept/issues/683)）。利用上限中の飛ばしは実機でも未。
- **R-7** — `mcp-config` の `heartbeat::tests` の `the_instruction_follows_the_word_and_blank_is_the_word_alone`（文面の組み立て）。席に届く文面は CI では未。実機では、一語だけの文面を 2026-12-17 に（[#683](https://github.com/Liplus-Project/pullcept/issues/683)）、指示文の付いた文面を 2026-12-28 に（[#792](https://github.com/Liplus-Project/pullcept/issues/792)）確かめた。
- **R-6** — CI では未。`Claude Code` の席に `message_id` の無い `app` の入力として届き、部屋の投稿にならないことは、実機で 2026-12-17 に確かめた（同上）。
- **R-8** — 未（実機）。
- **R-9** — CI では未。`delivered`・`skipped busy`・`skipped before_start` の行は実機で確かめた（同上）。

## 実現

- [crates/mcp-config/src/heartbeat.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/heartbeat.rs) — 席ごとの次の時刻、飛ばしと開始時刻、ずらし、文面
- [src-tauri/src/heartbeat.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/heartbeat.rs) — タイマー、設定・指示文と席の空きの読み取り、配送、記録
- [src-tauri/src/session_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session_control.rs) — 非公開の受け渡し（`deliver_private`）
- [src-tauri/src/config/account.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config/account.rs) — 設定と既定
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 項目の表示と保存
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — 「ハートビート」の項目の欄
