# ハートビート

## 目的

指示を待たずに、手の空いている席へ定期的にターンを渡す。ハートビートは何も指示しない。起きた席が、今ある仕事の続きをするか、何もせずに終えるかをその場で決める（#683）。

## 要求

- **R-1 設定の場所** — アカウントの窓の「起動」に「ハートビート」のオン／オフ、「ハートビートの間隔（分）」、「ハートビートを始める時刻」があり、種別が `Claude Code` と `Codex CLI` のときだけ出る。`config.json` のアカウントの `heartbeat`（真偽値）・`heartbeat_minutes`（分）・`heartbeat_start`（`HH:MM`、この PC の時刻）に保存する。
- **R-2 既定** — 欄の無いアカウントは、切・30 分・07:00 として読む。間隔は 5〜1440 分に収め、時刻が `HH:MM` として読めなければ 07:00 とする。ほかの種別では切として保存する。
- **R-3 タイマーは一つ** — アプリにタイマーを一つ置き、15 秒ごとに稼働中の席を見る。席（トピックとアカウントの組）ごとに次に起こす時刻を持ち、その時刻が来た席だけを扱う。
- **R-4 最初の時刻をずらす** — 席の最初の時刻は、その席を初めて見てから間隔ぶん後に、席ごとに決まる 0〜5 分を足した時刻とする。同時に見た席が同時に起きない。設定を変えた席、切った席、起動し直した席は、そこから数え直す。
- **R-5 手の空いている席にだけ渡す** — 時刻が来たとき、席が作業中か利用上限で止まっていれば渡さない。開始時刻より前（この PC の時刻で 0:00 から開始時刻まで）も渡さない。飛ばした分はあとからまとめて渡さず、次の時刻は一間隔後とする。PC が眠っていて時刻を何度か過ぎていても、渡すのは一度である。
  - `Claude Code`：その起動の hook が待機中を言い（`HookSeats::idle`）、親が利用上限で止まっていない。
  - `Codex CLI`：app-server 方式の席で、非公開の入力が一つも途中に無く、会話が待機中であり（`PromptTurns::ready`）、利用上限で止まっていない。hook 方式の席には渡さない。
- **R-6 部屋に出さない** — ハートビートは部屋に投稿せず、部屋のログにも残らない。席の入力にだけ、`role` が `app` で `message_id` の無い非公開の入力として届く（再起動の保留と同じ経路、[部屋の作法と署名](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md)）。`Claude Code` では端末へ打ち、`Codex CLI` では席の会話へ `turn/start` でターンを始める。
- **R-7 文面** — 指示を含めない。続けたい仕事があれば続け、無ければ何もせずに終えてよいこと、部屋への発言は要らないことだけを言う。
- **R-8 毎回読む** — 設定は起動の時点で持たず、タイマーの一回ごとに `config.json` から読む。稼働中の席にも効く。
- **R-9 記録** — 時刻が来た席ごとに、app data の `logs/heartbeat.log` へ一行を書く：時刻・結果（`delivered`／`undelivered`／`skipped busy`／`skipped before_start`）・トピック・アカウント・端末。

## 適用範囲

- 種別 `Claude Code` と、app-server 方式の `Codex CLI` のアカウントの席。
- 席が返す「次は何分後」で間隔を伸び縮みさせる仕組みは持たない（後回し）。

## 合格条件

- **R-1**・**R-2** — 欄の無い旧いアカウントは切・30 分・07:00 で開き、入れて保存した値が開き直しても残る。`CLI（汎用）` の窓にはこの欄が出ない。
- **R-3**〜**R-5** — 入れた席の空いているときに約 30 分おきに一度ずつ届き、作業中・利用上限中・開始時刻前の分は届かず、あとからまとめても届かない。
- **R-6** — 届いたハートビートが部屋のログにも会話面にも出ない。

## 確認方法

- **R-1**・**R-2** — `sidecar/test/frontend-lifecycle.test.mjs`「heartbeat: legacy accounts are off at 30 minutes from 07:00, values round-trip, shown only for Claude Code and Codex CLI (#683)」。`mcp-config` の `heartbeat_missing_is_off_with_defaults_and_saved_values_survive`、`saved_values_are_read_within_range`。
- **R-3**〜**R-5** — `mcp-config` の `heartbeat::tests`（`a_free_seat_gets_one_heartbeat_per_interval`、`a_busy_seat_is_skipped_and_nothing_is_saved_up`、`nothing_is_handed_before_the_start_of_day`、`off_or_gone_seats_are_forgotten_and_start_over`、`changed_settings_start_the_seat_over`、`seats_seen_together_have_different_first_times`）と、`codex::prompt_turn` の `ready_needs_a_free_line_and_an_idle_thread`。席の空きの読み取りと配送は未（実機で `logs/heartbeat.log` を見る）。
- **R-6**〜**R-9** — 未（実機）。

## 実現

- [crates/mcp-config/src/heartbeat.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/heartbeat.rs) — 席ごとの次の時刻、飛ばしと開始時刻、ずらし、文面
- [src-tauri/src/heartbeat.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/heartbeat.rs) — タイマー、設定と席の空きの読み取り、配送、記録
- [src-tauri/src/session_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session_control.rs) — 非公開の受け渡し（`deliver_private`）
- [src-tauri/src/config/account.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config/account.rs) — 設定と既定
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 欄の表示と保存
