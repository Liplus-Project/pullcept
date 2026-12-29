# 席の様子

## 目的

走っている AI の席について、発話がまだ終わっていないか、終わったかを見えるようにする。語が出ている間はまだ終わっていない、語が消えたら終わった——これが読む側の受け取るものであり、改善の向きは語の粒度ではなく終わりの見えやすさである。観測していない状態を語にしない。

## 要求

- **R-1 端末の出力から言う語** — 席の様子の語は、端末の出力の中身を読まずに、届いたという事実と沈黙と宛先だけから決める。
  - 「出力中」：端末に出力が届いている。宛先にはされていない。
  - 「考え中…」：その名前が部屋で宛先にされ、まだ発言を返していない。かつ端末に出力が届いている。
  - 「待機」：セッションが走っていて、端末が 1 秒以上黙っている。
- **R-2 出力の語は出力の間だけ** — 「考え中…」「出力中」は、端末が 1 秒黙れば消えて「待機」に替わる。宛先にされたことだけを根拠に語を出さない。端末を繋いでから最初の 1 秒は何も出さず、沈黙の時計は繋いだ時点から回す。
- **R-3 「制限中」** — そのセッションがステータスラインで知らせた 5 時間または週次の使用率のどちらかが 100% 以上（`>=`）なら「制限中」を出す。CLI が寄越さなかった欄は 0% とみなさない。最後に届いた報告だけを読み、使用率が下がれば消える。Codex CLI の席は使用率から読まず、アプリが利用上限での停止を見つけてから解除を確かめるまで（`session-stats` の `limited`）を「制限中」とする。リセット時刻は添えない。
- **R-4 宛先の記録** — 宛先の記録は、この画面が開いている間に届いた投稿だけから作る。宛先は呼び名で突き合わせ、同じ呼び名の二人は両方が宛先である。宛先が複数あればそれぞれを記録する。誰も名乗っていない名前は記録しない。改名・切断した呼び名の記録は落とす。
- **R-5 席が知らせる語（Codex の app-server 方式）** — app-server 方式の Codex の席は、server の構造化した知らせから語を足す。端末の文字は読まない。

  | 札 | 長い形（会話面の下の一行・札の title） | 出所 |
  |---|---|---|
  | 許可待ち | 許可待ち | `thread/status/changed` の `activeFlags` に `waitingOnApproval` |
  | 答え待ち | 答え待ち | 同じく `waitingOnUserInput` |
  | 実行中 | コマンド実行中 | `item/started` の `commandExecution` |
  | 編集中 | ファイル変更中 | `fileChange` |
  | ツール | ツール使用中（server/tool） | `mcpToolCall`（`server`/`tool`）、`dynamicToolCall`（`namespace`/`tool`） |
  | 検索中 | Web 検索中 | `webSearch` |
  | 要約中 | 要約中 | `contextCompaction` |
  | 画像生成 | 画像生成中 | `imageGeneration` |
  | 画像参照 | 画像参照中 | `imageView` |
  | 委任中 | サブエージェント実行中（tool） | `collabAgentToolCall` の `item/started` から `item/completed` まで（`tool` は `spawnAgent`・`wait` などの操作名） |
  | 様子不明 | 様子不明（app-server との接続が切れた） | 席の server との接続が切れた |

  - 待ちは仕事より優先し、二つの flag が同時に立てば「許可待ち」を出す。仕事は item の id ごとの集合で持ち、札は最後に始まったものを言い、一行は残りを「ほか N 件」で足す。メッセージ・推論・計画の item は語にしない。サブエージェント自身のスレッドの知らせはこの席のものとして読まない。
  - スレッドの様子（`idle`／`active`／不明）を別に持つ。`thread/status/changed` と、起動・再開の答えの `thread.status`、`turn/started`（`active`）、`turn/completed`（`idle`）から読む。語が無いことは `idle` ではない（推論や答えを書いている間も語は無い）。接続中でスレッドが `idle` なら、端末に文字が届いていても「待機」（利用上限なら「制限中」）とする。起動・再開の答えの `idle` とターン前の `idle` の知らせも、受け取ったときにそのまま使う。`systemError`・`notLoaded` は不明に戻し、`thread/closed` で不明に戻す。
  - ターンの始まりと終わり、スレッドが active でなくなったこと、閉じたことで仕事と flag を消す。接続が切れたら仕事と flag とスレッドの様子を消し、「様子不明」を出す（「待機」には戻さない）。
  - 知らせは起動の端末の id を持ち、画面はその席の今の端末と違う起動のものを当てない。
  - 承認には答えない。承認は端末（TUI）で行う。
  - 起動・再開の答えを待つ間に届いた知らせも捨てずに同じ様子へ渡す。新しいスレッドの id が分かる前に届いた知らせは 256 件まで持っておき、id が決まってから席のスレッドのものだけを読む。
- **R-6 席が知らせる語（Claude Code の hook）** — Claude Code の席は、起動の `--settings` に載せた http 型の hook の知らせから語を足す。

  | 札 | 長い形 | 出所 |
  |---|---|---|
  | 許可待ち | 許可待ち（ツール名）。サブエージェントのものは 許可待ち（種類：ツール名） | `PermissionRequest` |
  | ツール | ツール使用中（ツール名） | 本体の `PreToolUse` から `PostToolUse` / `PostToolUseFailure` まで |
  | 委任中 | サブエージェント実行中（種類）。ツールが動いていれば（種類：ツール名） | `SubagentStart` から `SubagentStop` まで |

  - 優先は 許可待ち＞ツール＞委任中 であり、どれも無く、ターンが動いていないと分かるときは idle として「待機」（利用上限なら「制限中」）を出し、分からないときは R-1〜R-3 の語に任せる。この席は「様子不明」にならない。
  - ターンが動いていないと分かるのは、起動の `SessionStart` が届いてから最初のターンが始まるまで（まだ何も入力していない席を含む）と、`Stop` から次のターンが始まるまでである。ターンの始まりは `UserPromptSubmit` で読む。`UserPromptSubmit` を伴わずに続くターン（ほかの `Stop` hook が終わりを止めたとき）があるため、本体の `PreToolUse` と `PermissionRequest` もターンが動いている印とする。中断したターンは `Stop` が来ないため、次の `Stop` まで R-1〜R-3 の語に任せる。`SessionStart` が届かない起動は、最初の `Stop` まで idle と言わない。
  - この idle は表示だけに使う。自動再開とハートビートの待機の判断（[解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md)）は、一度もターンを聞いていない起動を待機とみなさない。
  - ツールは `tool_use_id` ごと、サブエージェントは `agent_id` ごとの集合で持ち、それぞれ 64 までで古いものから捨てる。`agent_id` の付いたツールはそのサブエージェントの側に数え、`Agent`（旧名 `Task`）ツールそのものはツールとして数えない。`agent_type` が空のサブエージェントと、始まりを数えていない `agent_id` のツールと許可は数えない。
  - 許可待ちは `PermissionRequest` から、人が答えのキーを打つまで（本体の待ちだけ）、同じエージェントの次の `PreToolUse`（拒否と読み、同じ名前のツールも消す）、同じツール名の `PostToolUse` / `PostToolUseFailure` までである。答えのキーは Enter・Esc・数字・`y` / `n`（大文字も）で、人が画面の端末の欄に打ったもの（`write_pty`）だけを数える。矢印などカーソルを動かすキー、ほかのエスケープ列（フォーカスやカーソル位置の報告を含む）、貼り付け、ほかの文字は数えない。キーで閉じたときは「ツール」にせず、待ちとそのツールの呼び出しを外して R-1〜R-3 の語に任せる。サブエージェントの許可も待ちとして出し、キーでは閉じず、`SubagentStop` でも終わる。
  - `Stop` と `UserPromptSubmit` で本体のツールと許可待ちを全部消す。サブエージェントはターンの区切りでは消さず、`Stop` の `background_tasks` に `type` が `subagent` のものが一つも無いときだけ全部消す。`background_tasks` の無い `Stop` では消さない。中断したターンの残りは次の `UserPromptSubmit` で消え、時間切れでは消さない。
  - 本文が JSON として読めない `PostToolUse` / `PostToolUseFailure` は、その席の動いているツールと許可待ちを全部消す（サブエージェントそのものは残す）。`Stop` と `UserPromptSubmit` は本文が読めなくても片付ける。それ以外の読めない出来事と、`hook_event_name` がパスと違う本文は数えない。どの本文も、その席の今の起動と会話のものと確かめられたときだけ数える（[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) R-6）。
- **R-7 言うのは種類と名前まで** — 名前は制御文字を落とし、48 文字で切る。コマンドの全文、道具の引数と結果、プロンプト、発言は語にも一行にも出さない。MCP のツールは `mcp__<server>__<tool>` の名前のまま出す。
- **R-8 全体の優先** — 一つの席の語は次の順に決める：アプリが止まりを見つけた「制限中」（Claude の親の拒否、Codex の席の利用上限）＞席が知らせる語（待ち＞仕事）＞席が idle と分かっているとき（R-5 のスレッド、R-6 のターン）の「制限中」「待機」＞「考え中…」「出力中」＞使用率の「制限中」＞「様子不明」＞沈黙の「待機」。
- **R-9 札の長さ** — 札の語は四文字までにする。長い形は札の `title` と会話面の下の一行（[動き](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/motion.md) R-3）が持つ。同じ一つの関数（`rowActivity`）から札の語と長い形を読む。
- **R-10 色** — 「考え中…」「出力中」と仕事の語は `--ok` の札で明滅し、「許可待ち」「答え待ち」は同じ色で明滅しない。「待機」「制限中」「様子不明」は地の色（`--muted`）である。
- **R-11 再読み込みを越えないもの** — 知らせは変わったときだけ届くため、再読み込みで拾い直した画面は次の変化まで席の様子を知らない。宛先の記録も同じである。使用率と、アプリが止まりを見つけて立てる「制限中」は、席の見張りが毎秒送り直すため再読み込みを越える（[Claude Code の席のステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md) R-12、[Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md) R-11）。同じ席を起動し直せば、新しい端末の席として空の様子から始める。
- **R-12 描き直しは語が変わるときだけ** — 出力のバーストごとに描き直すのは、出力が始まった時と 1 秒の沈黙で消える時だけである。
- **R-13 届いた知らせの種類の記録（Codex の app-server 方式）** — 席のスレッドに届いた知らせ（`id` を持たないもの）ごとに、`[codex-activity-probe] <method> room=<トピック id> account=<アカウント id> thread=<params.status.type か -> at=<UTC 時刻>` の一行を `%APPDATA%\org.liplus-project.pullcept\logs\codex-activity-probe.log` に追記する。書くのは method 名と `params.status.type` だけで（制御文字と空白を落とし 80 文字まで）、本文・コマンド・引数・文章は書かない。起動・再開の間に届いたものは 1024 件まで持っておき、端末を繋いだ時点で席のスレッドのものだけを先に書く。追記で 10 MiB を超えるときは中身を消してから新しい行を書き、既に超えているファイルも次の書き込みで縮む。同じ方式の書き手はファイルのロックで協調し、ロックを取れない・書けないときはその行を捨てて、様子の表示を妨げない。標準エラーには出さない。

## 適用範囲

- 走っている AI の席の語（アカウントの一覧の札、会話面の下の一行）。起動前後の語（未起動・起動中・終了・起動失敗）は [アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) が持つ。
- 「出力中」は部屋へ発言が来ることを主張しない。「待機」は入力待ちと確認の画面での停止を区別しない。どちらも受け入れた範囲である。「制限中」が言うのはそのアカウントの枠が埋まっていることであり、セッションが走れなくなったことではない。
- Claude Code の席は、次の間、動いていても「待機」と出る。hook から見分けられず、受け入れた範囲である：ほかの `Stop` hook が終わりを止めた後、最初のツールを使うまで。ターンの外で打った `/compact` の要約の間。`SessionStart` の hook だけが届き http 型の hook が届かない設定（`allowedHttpHookUrls`）の席。
- 「制限中」の札に解除の時刻を添えない。時刻は「状態」の欄（[セッションの値と使用率](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-facts.md) R-5）が出す。
- 使用率から読む「制限中」（R-3）は、ステータスラインの報告が届いた時にだけ変わる。報告の無いまま上限に達しても次の報告まで出ず、枠が戻っても次の報告まで残る。受け入れた範囲である。

## 合格条件

- **R-1** — 宛先にした AI が出力している間「考え中…」、宛先にしていない AI は「出力中」と出る。
- **R-2** — 確認の画面で止まった AI は 1 秒後に「待機」になり、「考え中…」が残り続けない。
- **R-3** — 5 時間の使用率が 100% に届いた席は、週に余りがあっても「制限中」になる。
- **R-5** — Codex の席が長いコマンドを走らせている間、端末が黙っていても「実行中」と出る。接続が切れたら「様子不明」と出る。何もしていない Codex の席が TUI の描き直しで「出力中」に残らない。
- **R-6** — Claude Code の席が許可の画面で止まると「許可待ち」と出て、端末で Enter を押すと消える。サブエージェントが背景で動く間、ターンが終わっても「委任中」が残る。結果が 4 MiB を超えるツールが終わると「ツール」が消える。起動してまだ何も入力していない席と、ターンが終わった席は、端末が描き直しを続けていても「待機」と出る。
- **R-8** — 利用上限で止まった Codex の席は、TUI が描き直していても「制限中」と出る。

## 確認方法

- **R-1**・**R-2** — `tests/seat-requirements.browser.test.mjs`「seat-activity R-1, R-2 and R-12: the word is read off bytes arriving, a second's silence and who was addressed, never off what was printed, and the list is drawn again only when it changes」。
- **R-3** — `sidecar/test/claude-limit-ui.test.mjs`「confirmed Claude parent rejection outranks stale delegation and terminal repaint without removing it」「a Codex seat stopped at its limit outranks leftover work and terminal repaint (#372)」。使用率からの判定は `tests/seat-requirements.browser.test.mjs`「seat-activity R-3, R-9 and R-10: 制限中 at 100% of either window and gone with the next lower report; badges of four characters with the longer form on their title and under the room; work pulses in --ok, waits do not pulse, the rest are muted」。
- **R-4** — `sidecar/test/nickname-ui.test.mjs`「awaiting replies follows addressing nickname and drops renamed/disconnected call-names」、`sidecar/test/claude-limit-ui.test.mjs`「room addressing is explicit and never inferred from history」。
- **R-5** — `mcp-config` の `codex::activity` のテスト（`notifications_before_the_thread_is_known_are_not_lost`、`early_notifications_of_another_thread_are_dropped_on_replay`、`requests_and_answers_are_not_read`、`a_command_shows_its_kind_and_never_its_text`、`approval_flag_outranks_an_item_started_before_approval`、`user_input_flag_says_waiting_for_an_answer`、`parallel_items_are_a_set`、`messages_and_reasoning_are_not_shown`、`a_sub_agent_call_says_delegating_until_it_completes`、`a_child_threads_sub_agent_call_is_not_this_seats`、`turn_completion_clears_items_and_flags`、`disconnect_is_unknown_and_stays_so`、`idle_from_a_status_before_any_turn_says_idle`、`the_start_answers_status_is_told_at_once`、`errors_unloaded_and_closed_threads_are_not_idle`、`a_disconnect_forgets_the_thread_status` ほか）。
- **R-6** — `mcp-config` の `hook_activity` のテスト（`a_permission_wait_outranks_tools_and_its_tools_end_also_ends_it`、`an_answer_typed_into_the_terminal_drops_the_wait_and_claims_nothing`、`moving_in_the_prompt_answers_nothing`、`a_typed_answer_leaves_a_subagents_wait_alone`、`a_denied_tool_goes_with_its_wait_at_the_next_call`、`stop_and_a_new_prompt_clear_the_turn`、`stop_and_a_new_prompt_clear_even_when_their_body_is_unreadable`、`a_truncated_post_drops_every_running_tool_and_wait`、`other_unreadable_events_are_not_counted`、`a_body_naming_another_event_is_not_read`、`a_subagent_shows_until_it_stops_and_its_tools_stay_its_own`、`internal_agents_are_not_counted`、`a_subagents_permission_prompt_is_a_wait`、`a_turns_end_keeps_background_subagents`、`what_is_held_is_bounded`、`a_seat_rests_from_its_launch_and_from_each_turns_end`、`a_turn_going_on_past_a_stop_does_not_rest_once_it_uses_a_tool`、待機の判断が変わらないことは `idle_is_a_heard_turn_end_with_nothing_running`）。起動の `SessionStart` で idle を送ることは `src-tauri` の `claude_requirements_tests::a_launch_is_told_idle_at_its_session_start_and_again_after_each_turn`、画面の語は `tests/seat-requirements.browser.test.mjs`「seat-activity R-6 and R-8: a seat told idle says 待機, or 制限中 at its limit, while its terminal keeps printing and the room waits on it」。雪の降る起動画面で「待機」になることは CI では未（CI に CLI は無い。実機では 2026-12-25 に確かめた。[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)「席の様子」）。4 MiB を超えた本文で片付くことは `src-tauri` の `claude_requirements_tests::a_cut_body_clears_the_seat_only_when_it_names_the_seats_own_conversation`。
- **R-7** — `mcp-config` の `hook_activity` の `a_tool_shows_its_name_and_never_its_input`、`names_are_cleaned_and_cut`。`codex::activity` の `a_tool_name_is_cleaned_and_cut`。
- **R-8** — `sidecar/test/claude-limit-ui.test.mjs`「confirmed Claude parent rejection outranks stale delegation and terminal repaint without removing it」「a Codex seat stopped at its limit outranks leftover work and terminal repaint (#372)」。idle が端末の語に勝つことは `tests/seat-requirements.browser.test.mjs`「seat-activity R-6 and R-8: a seat told idle says 待機, or 制限中 at its limit, while its terminal keeps printing and the room waits on it」。
- **R-9**・**R-10** — `tests/seat-requirements.browser.test.mjs`「seat-activity R-3, R-9 and R-10: 制限中 at 100% of either window and gone with the next lower report; badges of four characters with the longer form on their title and under the room; work pulses in --ok, waits do not pulse, the rest are muted」。
- **R-11** — `sidecar/test/claude-limit-ui.test.mjs`「reloaded views accept the current PTY snapshot and reject delayed old-launch stats」。
- **R-12** — `tests/seat-requirements.browser.test.mjs`「seat-activity R-1, R-2 and R-12: the word is read off bytes arriving, a second's silence and who was addressed, never off what was printed, and the list is drawn again only when it changes」。
- **R-13** — `mcp-config` の `the_probe_keeps_the_method_and_status_only`。10 MiB の上限とロックは `src-tauri/src/activity_probe.rs` のテスト（CI の「Test activity probe bounds and process locking」）。

## 実現

- [src/seat-status.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/seat-status.ts) — 語の優先（`activityNote`）、`limitedByUsage`
- [src/session-controller.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/session-controller.ts) — 出力と沈黙の観測（1 秒）
- [crates/mcp-config/src/codex/activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/activity.rs) — Codex の席の知らせの読み方
- [crates/mcp-config/src/hook_activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/hook_activity.rs) — Claude Code の席の hook の読み方
- [src-tauri/src/hook_activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/hook_activity.rs)・[src-tauri/src/codex_app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_app_server.rs) — 知らせの受け口と `seat-activity` の事象
- [src-tauri/src/activity_probe.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/activity_probe.rs) — 知らせの種類の記録の上限とロック
