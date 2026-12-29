# 許可の確認

## 目的

Claude Code の席が許可の画面で止まったとき、画面の人が部屋からその場で答えられるようにする。許可の画面が出ている端末へ、部屋の発言が既定の選択肢を選ばせないようにする。

## 要求

- **R-1 カードを出す** — Claude Code の席の `PermissionRequest` の hook を受けると、アプリはすぐには答えず接続を開けたまま待ち（`permission_prompt::HOLD_SECS`、180 秒）、部屋にカードを出す。この hook の timeout は待つ時間より長い 190 秒、ほかの hook は 5 秒である。端末の許可の画面はそのまま出ており、どちらからでも答えられる。
- **R-2 カードが言うこと** — 席の名前と丸印、「許可の確認」（サブエージェントのものは「許可の確認・サブエージェント（種類）」）、ツール、ツールの入力（`tool_input`）の各項目を出す。MCP のツールはサーバ名とツール名に分け、「サーバ / **ツール** を使ってよいですか？」と言う。サーバ名は本文の `mcp_server.name` があればそれで切り、無ければ `mcp__` の後の最初の `__` で切る。入力は項目ごとに 2000 文字、24 項目までで切り、切ったことを書く。制御文字は改行とタブのほかは落とす。
- **R-3 中身はカードにだけ** — カードは部屋の発言ではなく、床にもトピックの記録にも載らず、どの席の端末にも打ち込まれない。画面の事象（`permission-request`）として届くだけであり、トピックを開き直したときは待っているものだけを記録の後ろに置き直す。
- **R-4 三つのボタン** — 「拒否」は `decision.behavior: "deny"` に、AI へ部屋から拒否されたと伝える `message` を付けて返す（`interrupt` は付けない）。「一度だけ許可」は `behavior: "allow"`。「常に許可」は `behavior: "allow"` に、要求の `permission_suggestions` のうち `type: "addRules"`・`behavior: "allow"` のものをそのまま `updatedPermissions` として返す。モードを変える提案は返さない。足す規則と書き込み先はカードに書く。そうした提案が無い要求には「常に許可」を出さない。
- **R-5 押せるのは画面の人だけ** — 答えはウェブビューのコマンド（`permission_answer`）でしか届かず、セッションはそれを呼べない。部屋の発言の「許可」という文字も答えとして読まない。要求の鍵はアプリが付ける id で、席（トピック・アカウント）・起動（端末）・エージェントと一緒に持つ。答えは一度だけ届き、届いた時点で待ちから外れる。
- **R-6 ほかで片付いたら押せなくなる** — 次のどれかで、アプリは hook に `{}` を返して待ちをやめ、カードはボタンを外して終わり方を言う：その席の端末に答えのキー（Enter・Esc・数字・`y` / `n`）が打たれた（その席の待ちを全部やめる）、そのエージェントの許可待ちが終わった、同じ席が起動し直された、CLI が接続を閉じた、待つ時間が過ぎた。部屋から返した答えも「部屋から〜を返しました」と言うだけで、採られたとは言わない。
- **R-7 待たないもの** — 本文が読めない要求（4 MiB で切れた、JSON でない、`tool_name` が無い）と、許可待ちとして数えていないエージェントの要求は、カードを出さずにすぐ `{}` を返す。Pullcept が落ちていれば hook は接続に失敗し、端末の許可の流れが続く。
- **R-8 終わり方を記録する** — 待った要求がどう終わったかを、アプリのデータの `logs\permission-requests.log` に一行ずつ書く：カードの id、席、ツール、エージェント、終わり方（`answered`・`elsewhere`・`closed`・`timeout`）、押したボタン、押し方（ポインタの種類か `key`、クリックの回数（キーなら 0）、ブラウザが作った出来事か）、ほかで片付いたときの合図（`wait-ended`・`terminal-key`・`relaunch`）、出した時刻と終わった時刻、待った長さ、答えを接続へ書けたか。
- **R-9 許可待ちの席には投稿を打たない** — 本体かサブエージェントのどれか一つでも許可待ちである間（待ちの始まりと終わりは [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-6）、部屋の発言をその席の端末へ打たず、アプリが預かる。預かるかどうかは発言を端末の列へ渡すときに決める。列で順番を待っている間に許可の画面が出た発言は、そのまま打たれる。
- **R-10 終わってから少し待って、順に一度だけ** — 待ちの終わりを聞いてから 1.5 秒（`prompt_hold::RELEASE_GRACE`）待ち、まだどのエージェントも待っていなければ渡し始める。渡している途中で待ちが始まれば止め、残りは次の待ちの終わりまで預かる。預かっている発言があるか渡している途中の間は、新しい発言はその後ろへ並ぶ。端末が受け付けなかった発言は列の先頭へ戻し、捨てない。
- **R-11 起動し直し** — 席を起動し直したときは、預かった発言を新しい起動へ持ち越す。ただし利用上限の解除後の再開の指示は、その起動にだけ渡し、別の起動へは持ち越さない。利用上限で止まっている席への発言と再開の指示も、許可待ちであればこの列で預かる。
- **R-12 預かりの記録と範囲** — 預かった発言と渡したときの行き先（`typed`・`refused`）を同じログに一行ずつ書く（本文は書かず `message_id` だけ）。預かるのは部屋がアプリから打ち込む発言だけで、人が端末の欄に打つキーは今までどおり届く。預かりはメモリの中だけであり、席を閉じたまま起動し直さなかったときと、アプリが落ちたときは、端末へは届かない。発言そのものはトピックの記録にあり、`read_room_history` で読める。

## 適用範囲

- Claude Code の席の許可の確認。app-server 方式の Codex の席の承認に部屋から答えることは対象外である。
- R-9〜R-12 は [発言の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md) R-8 の詳細である。
- 待ちの終わりは hook と端末のキーから読むので、終わりの知らせが届かなければ、次の知らせかキーが来るまで、部屋の発言は預かったままになる。時間では放さない。

## 合格条件

- **R-1** — Claude Code の席が `Bash` の許可で止まると、部屋にカードが出て、端末にも許可の画面が出る。
- **R-2** — MCP のツールのカードが「サーバ / ツール を使ってよいですか？」と言う。長い入力が切られ、切ったことが書かれる。
- **R-3** — カードはトピックのログに残らず、他の席の端末に打たれない。
- **R-4** — 「拒否」を押すと AI のターンは止まらず、ツールだけが拒否される。
- **R-6** — 端末で Enter を押すとカードのボタンが外れる。
- **R-9** — 許可の画面が出ている間に送った発言が、画面の選択肢を選ばず、待ちの後に一度だけ届く。
- **R-10** — 待ちの後に届いた発言が、預かっていた発言を追い越さない。

## 確認方法

- **R-1** — `mcp-config` の `permission_prompt` の `the_hold_ends_before_the_hook_times_out`。
- **R-2** — `mcp-config` の `permission_prompt` の `a_bash_request_shows_its_command_and_offers_always`、`an_mcp_tool_is_split_into_server_and_tool`、`the_server_name_settles_a_server_with_underscores`、`a_subagent_request_names_the_agent`、`long_values_and_many_fields_are_cut`、`control_characters_are_dropped_but_lines_kept`、`the_card_carries_what_the_screen_draws`。
- **R-3** — `src-tauri` の `claude_requirements_tests::a_permission_request_waits_for_the_screens_one_answer_and_is_shown_nowhere_else`。画面は `tests/seat-requirements.browser.test.mjs`「permission-prompts R-3 and R-6: a card is drawn as no post, loses its buttons and says how it ended, and a topic opened again shows after its log only those still held」。
- **R-4** — `mcp-config` の `permission_prompt` の `only_allow_rule_suggestions_are_offered_as_always`、`the_answers_follow_the_decision_control_shape`、`the_buttons_words_round_trip`。
- **R-5** — `src-tauri` の `claude_requirements_tests::a_permission_request_waits_for_the_screens_one_answer_and_is_shown_nowhere_else`。
- **R-6** — `src-tauri` の `claude_requirements_tests::a_permission_request_waits_for_the_screens_one_answer_and_is_shown_nowhere_else`。画面は `tests/seat-requirements.browser.test.mjs`「permission-prompts R-3 and R-6: a card is drawn as no post, loses its buttons and says how it ended, and a topic opened again shows after its log only those still held」。待つ時間（180 秒）が過ぎてアプリが待ちをやめることは未（CI で待つには長い）。
- **R-7** — `mcp-config` の `permission_prompt` の `an_unreadable_or_foreign_body_gets_no_card`。
- **R-8** — `mcp-config` の `permission_prompt` の `a_pressed_card_is_logged_with_its_decision_and_how_it_was_pressed`、`a_card_let_go_elsewhere_says_which_sign_and_names_no_press`。
- **R-9** — `mcp-config` の `hook_activity` の `waiting_follows_each_agents_own_prompt`、`any_waiting_covers_the_main_agent_and_every_subagent`。`prompt_hold` の `a_free_seat_is_typed_into_at_once`、`a_waiting_seat_keeps_posts_and_gets_each_once_in_order_after_the_wait`。
- **R-10** — `mcp-config` の `prompt_hold` の `a_post_after_the_wait_does_not_overtake_what_was_kept`、`a_wait_beginning_mid_hand_over_stops_it_and_the_rest_waits`、`one_hand_over_at_a_time`、`a_refused_item_goes_back_to_the_front_and_nothing_is_lost`。
- **R-11** — `mcp-config` の `prompt_hold` の `a_relaunch_carries_what_was_kept_and_ends_the_old_hand_over`、`an_item_of_an_earlier_launch_goes_first_without_ending_a_hand_over`、`a_resume_kept_for_a_wait_is_typed_after_it`、`a_resume_is_not_carried_to_another_launch`。
- **R-12** — `mcp-config` の `prompt_hold` の `the_log_line_is_one_line_of_key_values`。

## 実現

- [crates/mcp-config/src/permission_prompt.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/permission_prompt.rs) — カードの中身、答えの形、記録の一行
- [crates/mcp-config/src/prompt_hold.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/prompt_hold.rs) — 預かりの列
- [src-tauri/src/hook_activity.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/hook_activity.rs)・[src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — hook の待ちと答え、預かりの配線
- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — カードの描画
