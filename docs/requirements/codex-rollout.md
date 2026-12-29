# Codex の席の rollout

## 目的

ステータスラインのコマンドを持たない Codex CLI の席について、Claude Code の席と同じ値（モデル・エフォート・5 時間と週次の枠・コンテキスト・ログイン）を、端末の出力を読まずにアプリへ届ける。値の出所は CLI が会話記録として書く rollout と、ログインについては CLI の app-server の答えである。

## 要求

- **R-1 rollout から読む** — アプリはその席の rollout（`$CODEX_HOME/sessions/YYYY/MM/DD/rollout-<時刻>-<native id>.jsonl`）を読み、Claude Code の席と同じ `session-stats` として画面へ渡す。起動の行には何も足さない。
- **R-2 読む欄** — 次の行から読む。

  | 欄 | rollout の出所 |
  |---|---|
  | モデル | `turn_context` 行の `payload.model` |
  | エフォート | `turn_context` 行の `payload.effort` |
  | 5 時間 | `event_msg` / `token_count` 行の `payload.rate_limits` のうち `window_minutes` が 300 の窓の `used_percent` |
  | 週次 | 同じく `window_minutes` が 10080 の窓の `used_percent` |
  | 5 時間・週次のリセット | 同じ二つの窓の `resets_at`（Unix 秒。`epoch_seconds`） |
  | コンテキスト | 同じ行の `payload.info.last_token_usage.total_tokens` と `payload.info.model_context_window` から R-4 の式で出す |

- **R-3 置き換え方** — `turn_context` はそのターンの写しとして、モデルとエフォートを二つとも置き換え、欠けた方は無いものにする。`token_count` は `info` と `rate_limits` の片方だけを運ぶことがあり、運ばなかった方は前の値のままにする。`rate_limits` を運んだ行は、二つの窓の使用率とリセットをその行の値で置き換える。5 時間と週次は `primary` / `secondary` の位置ではなく窓の長さで見分け、`limit_id` が `codex` 以外の枠（`limit_id` を持たない枠は `codex` とみなす）の値は採らない。
- **R-4 コンテキストの式** — コンテキストは Codex の `/status` と同じ式で出す。基準量 12000 トークンを使い、上限が 12000 以下なら残りは 0%、それ以外は「有効な上限 = 上限 − 12000」「使用量 = `total_tokens` − 12000（0 未満は 0）」「残り = 有効な上限 − 使用量（0 未満は 0）」として、残り ÷ 有効な上限 × 100 を 0〜100 に収めて整数に丸める。パネルには `100 − 残り％` を使用率として出す。上限が 0 以下か数でないときは無いものとする。
- **R-5 読めない行で止まらない** — JSON でない行・知らない種類の行・欄の欠けた行は、読めない欄を変えないだけで、例外で止まらない。一度も読めていない欄は無いもの（「—」）であり、0 ではない。
- **R-6 追記分だけを読む** — 読んだ位置を持ち、次はそこから読む。改行の届いていない行は次の回まで待つ。64 KiB を超える行は持たずに読み飛ばし、次の行から読む。
- **R-7 再開は起動時点の長さから** — 再開した席は、起動の時点で在った rollout をその時点の長さから読み、前回の実行が書いた値を今回の値として出さない。起動後に別のファイルへ続けば、そちらは先頭から読む。
- **R-8 id とファイルを待つ** — 見張りは起動ごとに一本立ち、1 秒ごとに席の native id と rollout を探し直す。id が無い・ファイルが無い・読めない、はどれも「今回は無し、次の回に探す」であり、起動も会話も止めない。ファイルが 60 回続けて見つからなければ、探すのを 10 回に一度にする。見張りは、その起動が席を離れたか端末が終わった時点で終わり、値は最後のまま残る。
- **R-9 続きのファイル** — 一つの会話の rollout は、`rollout-<時刻>-<native id>_<別の id>.jsonl` という別のファイルに続くことがある。探すときは、名前が `-<native id>.jsonl` で終わるファイルと、`-<native id>_<id の形>.jsonl` で終わり先頭行が同じ native id の `session_meta` であるファイルのうち、名前の `<時刻>`、次に `<別の id>` の順で最後のものを選ぶ。更新時刻やサイズは見ない。空のファイルは数えない。先頭行がまだ書き終わっていないファイルも、まだ数えない。`sessions/` に一つも無いときだけ `archived_sessions/` を見る。
- **R-10 乗り換え** — 読んでいる間も 10 秒ごとに探し直し、新しいファイルが見つかれば、古いファイルの残りを読み切ってから新しいファイルを先頭から読む。古いファイルから読んだ値はそのまま持ち、新しいファイルの値を上に重ねる。ターンの始まり・終わりと利用上限の止まりも、続きのファイルから読む。
- **R-11 送り直し** — 見張りは毎回、変わっていなくても今の値を画面へ送り直し、再読み込みした画面もそれを受け取る。
- **R-12 `CODEX_HOME`** — `CODEX_HOME` は、アカウントの環境変数、アプリの環境変数、`~/.codex` の順で決め、相対パスは作業ディレクトリに対して解決する。会話の実在の判定（[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)）と同じ答えを使う。
- **R-13 ログイン欄は app-server から** — 「ログイン」欄は、利用上限の問い合わせと同じ短命の app-server へ `account/read`（`refreshToken: false`）を聞いて出す。出すのは ChatGPT ログインのメールアドレスで、無ければログインの種類（`ChatGPT` / `API キー` / `Amazon Bedrock`）である。`auth.json` の中身は読まない。この問いに答えが無くても、同じ問い合わせの制限の答えはそのまま使う。
- **R-14 ログイン先が替わったら聞き直す** — 見張りは毎回、席の `$CODEX_HOME/auth.json` の更新時刻だけを見る（起動時の最初の確認を含む）。変わっていれば app-server に一度聞き、名前と使用量を新しくする。制限中の席はその答えを期限の来た問い合わせと同じに扱い、動いている席はこの答えで制限中にしない。

## 適用範囲

- 種別 `Codex CLI` の席（app-server 方式・hook 方式とも）。「制限中」は使用率から読まず、[Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md) が持つ。
- rollout の行の形は Codex の公開仕様ではなく、実際のセッションで観測した形による。基準量 12000 も Codex の内部値であり、版で変わりうる。変われば欄が「—」になるか、パネルと `/status` の値がずれる。受け入れた範囲である。
- ファイルが別のファイルへ続く条件（日付・サイズなど）は仮定しない。

## 合格条件

- **R-2** — 実際の行の形の `turn_context` と `token_count` から五つの値が読める。
- **R-3** — `limit_id` が別の枠の値は採られず、`primary` と `secondary` の並びが逆でも窓の長さで正しく読まれる。
- **R-4** — 上限 258400、使用量 29100 程度の行で、`/status` が `93% left` と出すときパネルは 7% と出す。
- **R-5** — 壊れた行の後の正しい行が読まれ、値の無い欄は 0 ではなく無いものになる。
- **R-6** — 64 KiB を超える行の次の行が読まれる。
- **R-7** — 再開した席は、最初のターンまで前回の値を出さない。
- **R-10** — 会話が別のファイルに続いても、パネルの値が更新され続ける。
- **R-13** — ChatGPT ログインの席はメールアドレス、API キーの席は「API キー」と出る。

## 確認方法

- **R-1** — `src-tauri` の `app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`、`hook_launches_use_new_admission_ids_and_claude_clears_inherited_admission`（両方式の rollout を `session-stats` で受け取る）。
- **R-2** — `mcp-config` の `reads_all_five_from_the_observed_lines`、`each_reset_goes_with_its_own_window`。
- **R-3** — `mcp-config` の `windows_are_told_apart_by_length_and_bucket`、`model_provenance_survives_partial_limits_and_tracks_missing_snapshot_fields`、`context_receipt_tracks_info_without_rate_limits_once`。
- **R-4** — `mcp-config` の `context_matches_codex_status`。
- **R-5** — `mcp-config` の `unreadable_lines_change_nothing_and_never_panic`、`a_field_that_cannot_be_read_is_absent_not_zero`。
- **R-6** — `mcp-config` の `reads_only_what_was_appended_after_the_offset`、`a_line_is_read_only_once_its_newline_arrives`、`an_oversized_line_is_skipped_and_the_next_is_read`、`a_missing_file_is_an_error_to_retry_not_a_panic`。
- **R-7** — `src-tauri` の `resumed_watch_skips_old_values_and_reads_a_continuation_from_byte_zero`。
- **R-8** — `src-tauri` の `missing_rollout_retries_each_round_then_slows_until_the_file_appears`、`hook_launches_use_new_admission_ids_and_claude_clears_inherited_admission`（id とファイルの遅着）、`app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`。
- **R-9** — `mcp-config` の `a_rollout_gone_on_in_another_file_is_found_there`。
- **R-10** — `mcp-config` の `a_rollout_gone_on_in_another_file_is_read_there_from_its_start`。
- **R-11** — `src-tauri` の `app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`（変化が無い回にも同じ値を送る）。`sidecar/test/claude-limit-ui.test.mjs`「reloaded views accept the current PTY snapshot and reject delayed old-launch stats」。
- **R-12** — `src-tauri` の `codex_home_follows_the_seat_environment_and_resolves_relative_paths`、`app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`。
- **R-13** — `mcp-config` の `login_is_the_email_else_the_kind_of_login`。
- **R-14** — `src-tauri` の `changing_the_auth_timestamp_refreshes_panel_and_my_usage_without_stopping_a_running_seat`、`stopped_seat_receives_room_input_and_resumes_after_one_public_notice`。

## 実現

- [crates/mcp-config/src/codex/status.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/status.rs) — 行の読み方（`Status::apply`）、コンテキストの式、追記分の読み取り（`Tail`）
- [crates/mcp-config/src/codex.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex.rs) — rollout の探し方（続きのファイルを含む）
- [crates/mcp-config/src/codex/limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/limit.rs) — `account/read` の問いと答え（`read_login`）
- [src-tauri/src/codex_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_status.rs) — 見張り（探し直しの間隔、乗り換え、送り直し）
- [src-tauri/src/codex_limit.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_limit.rs) — ログイン先の変化の検出と聞き直し
