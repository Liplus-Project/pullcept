# webhook の通知

## 目的

GitHub の webhook イベントをアプリ本体が受け、AI の席が居る部屋へ通知として出す。席は通知から書き手を見分け、自分の作業の知らせなら受信箱でその場で処理済みにできる。

## 要求

- **R-1 アプリが受ける** — アプリは同梱した `github-webhook-mcp` のブリッジを、ローカル MCP サーバの一つとして自分のクライアントで起動し、ブリッジが送る `notifications/claude/channel` を受ける。イベント id は `meta.message_id` から読む。id を持たない通知は出さない。ブリッジが無ければ受けないまま部屋は動く。
- **R-2 配る先** — 通知は、その時点で AI の席（画面の人以外の席）が居る部屋すべてに、部屋ごとに別の `message_id` の発言として一件ずつ入れる。AI の席が居る部屋が一つも無ければどこにも入れず、後から着いた席へも遡って配らない。
- **R-3 発言者と配送** — 通知はそのサーバの `mcp` アカウントの発言として、他の発言と同じ配送処理（床・ログ・画面・端末）を通り、札の `role` は `mcp` になる。名前と色は通知が届いた時点のアカウントの値を使う。サーバは席を取らず、名簿にも宛先の候補にも載らない。通知は全員の端末へ入り、誰も飛ばさない。宛先を付けず、床で拒否されない。トピックの最初の発言が通知なら、題はその通知から付く。
- **R-4 処理済みにしない** — アプリはイベントを `mark_processed` しない。処理済みにするのは、そのイベントを扱った席である。
- **R-5 既読を促す一行** — 部屋に流す通知には、必ずちょうど一度 `If this is your own operation, mark it processed now: event_id=<イベントの id>` の一行を付ける。要約の最終行が URL（`https://` か `http://` で始まり空白を含まない行）ならその直前、そうでなければ末尾に置く。
- **R-6 署名を読む** — 本文を今書いた書き込みの通知（`issue_comment`・`pull_request_review_comment`・`discussion_comment` の `comment.body`、`issues` の `issue.body`、`pull_request` の `pull_request.body`、`pull_request_review` の `review.body` で、action が `created`・`opened`・`submitted`）を受けたら、ブリッジの `get_event` で全 payload を読み、本文の最後の空でない行が `— <名前>`（全角ダッシュ・半角スペース一つ・名前）なら、通知の先頭に `署名: <名前>` の一行を足す。それ以外の形は署名ではない。`edited` など他の action の本文は読まない。
- **R-7 読めなければそのまま出す** — `get_event` の失敗、5 秒以内に答えが無いこと、署名の無い本文、ブリッジの終了のいずれでも、通知を目印なしで出す。
- **R-8 順番を保つ** — 通知は届いた順に部屋へ出す。読み待ちの通知の後ろに届いた通知は、それが出るまで待つ（待ちは上の 5 秒で区切られる）。
- **R-9 ブリッジの寿命** — ブリッジはアプリのパイプ（標準入力）が閉じたら終わる。終わったブリッジをアプリは自動で起動し直さない（設定画面・`restart_mcp_server`・アプリの再起動で立て直す）。WebSocket の繋ぎ直しはブリッジ自身が行う。ブリッジは包みの worker の中で動き、標準入力が閉じると、包みが worker ごと WebSocket・タイマー・途中の HTTP を終わらせ、プロセスは自然に終わる。worker の予期しない例外と 0 でない終了は、失敗として終わる。アプリは認可を始めず、ブリッジはトークンファイルが既にあるときだけ接続する。
- **R-10 画面では畳む** — 画面は、行が運ぶアカウントの種別が `mcp` の行を畳んで出し、クリックで開く。同じサーバの連続した行は「〈アカウントの名前〉 N 件」の一つの畳みにまとめる。まとめるのは表示だけで、部屋・ログ・端末では一件ずつ別の発言のままである。畳みの色と見出しはアカウントの今の値を使う。開くと、各件が普通の行として並ぶ。アカウントが削除されて種別を引けない行は畳まない。アカウントを持たない古いログの話し手 `webhook` の行も一つの畳みに入れる。

## 適用範囲

- アプリが起動するローカル MCP サーバのうち、channel の通知を送るもの（既定は同梱の `github-webhook-mcp` のブリッジ）。
- 席が自分の CLI に読み込んだ `github-webhook-mcp`（`.mcp.json` など）はこの仕組みの外であり、変わらず受け続ける。その席には同じイベントがその channel と部屋の通知の二度届く。
- 受ける形はブリッジの `notifications/claude/channel`（Claude Code の experimental な channel の形）であり、その形が変われば受け方を直すことになる。
- 通知は入る部屋の数だけそれぞれのログに残り、各部屋の席が反応すればそのぶん利用枠を使う。
- 既に描いた畳みは、トピックを描き直すまで描いた時点の名前と色のままである。

## 合格条件

- **R-1** — ブリッジが送ったイベントが、その id を持って部屋の発言になる。id の無い通知は部屋に出ない。
- **R-2** — AI の席が居る二つの部屋に、同じイベントが別々の `message_id` で一件ずつ入る。画面の人だけの部屋には入らない。
- **R-3** — 通知の札の `role` が `mcp` で、`to` が無い。アカウントの名前を変えると、サーバを立て直さずに次の通知から新しい名前で出る。
- **R-4** — 通知を部屋へ出した後も、そのイベントは github-webhook-mcp で未処理のまま残る。
- **R-5** — 署名つき・期限切れ・ブリッジ終了時を含むどの通知にも、促しの一行がちょうど一度、URL の行の直前（URL が無ければ末尾）にある。
- **R-6** — 最終行が `— Lin` のコメントの通知は `署名: Lin` で始まる。`edited` のコメント、`-- Lin` や `— Lin`（スペース二つ）の本文は署名にならない。
- **R-7** — `get_event` が 5 秒答えないと、通知は目印なしで出る。
- **R-8** — 読み待ちのコメントの後に届いた push は、コメントの通知より先に出ない。
- **R-9** — アプリを落としてもブリッジのプロセスが残らない。ブリッジが落ちても、アプリは起動し直さず、ログに終わった理由が残る。
- **R-10** — 同じサーバの通知が三件続くと「〈名前〉 3 件」の一つの畳みになり、間に他の発言があれば別の畳みになる。読み戻したログでもライブと同じに畳まれる。

## 確認方法

CI テストは `crates/webhook-bridge` を `cargo test`、`sidecar/test/webhook-bridge.test.mjs` を `node --test`（Node 24 の別ジョブでも）で実行する。

- **R-1** — `webhook-bridge` の `initialize_is_the_request_its_answer_is_matched_against`、`a_published_bridge_push_is_an_event`、`a_push_carrying_only_event_id_is_still_an_event`、`a_push_without_an_id_or_content_is_not_an_event`。`sidecar/test/webhook-bridge.test.mjs`「the bridge declares claude/channel to a client that is not a CLI」「an event on the socket comes out as a channel push carrying its id」。
- **R-2** — `webhook-bridge` の `a_room_with_only_the_screen_in_it_holds_no_session`、`a_room_with_a_session_seated_holds_one`。部屋ごとの投稿は `src-tauri` の `room::notice_requirements_tests::a_notice_is_one_post_in_each_room_with_a_seat_and_is_never_refused`。
- **R-3** — `terminal-input` の `a_notice_is_said_as_an_mcp_account`、`a_notice_reaches_every_session`。`room-floor` の `a_notice_passes_through_with_its_text_as_it_arrived_and_no_addressee`。床で拒否されないこと・`mcp` の役・席を取らないことは `src-tauri` の `room::notice_requirements_tests::a_notice_is_one_post_in_each_room_with_a_seat_and_is_never_refused`。
- **R-4** — `sidecar/test/room-requirements.test.mjs`「webhook-notification R-4: no app source marks an event processed」（アプリのソースが `mark_processed` を呼ばず、ブリッジへ呼ぶ道具が `get_event` だけであること）。
- **R-5** — `webhook-bridge` の `the_mark_line_goes_just_before_the_url`、`without_a_url_the_mark_line_goes_at_the_end`、`every_notice_carries_the_mark_line_once_with_its_own_id`、`a_signed_notice_still_opens_with_the_signature`。
- **R-6** — `webhook-bridge` の `the_signature_is_the_last_line_with_anything_on_it`、`anything_but_the_one_form_on_the_last_line_is_unsigned`、`only_a_freshly_written_body_is_read`、`the_signer_is_read_from_where_each_kind_keeps_its_body`、`no_signer_is_read_where_none_can_be`、`a_signed_notice_opens_with_the_name`、`get_event_is_a_tool_call_on_one_line`、`a_signed_body_marks_its_notice`。
- **R-7** — `webhook-bridge` の `an_answer_is_read_as_success_or_failure`、`a_failed_slow_or_unsigned_read_posts_the_notice_as_it_was`、`what_is_held_when_the_bridge_ends_goes_out_unsigned`、`a_notice_with_no_body_to_read_goes_out_at_once`。
- **R-8** — `webhook-bridge` の `notices_go_out_in_the_order_they_were_pushed`、`an_answer_to_no_request_changes_nothing`。
- **R-9** — `sidecar/test/webhook-bridge.test.mjs`「the receiver ends when its stdin does, with its socket open」「observer EOF cancels a pending HTTP snapshot and closes its connection」「unexpected bridge worker errors and nonzero exits remain failures」。自動で起動し直さないことは `src-tauri` の `app_mcp::requirements_tests::listed_servers_start_without_a_shell_and_an_ended_one_stays_ended`。
- **R-10** — `tests/room-notices.browser.test.mjs`「webhook-notification R-10: notices fold per run of one server, headed by the account as it is now」。削除されたアカウントの行を畳まないことは未。

## 実現

- [crates/webhook-bridge/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/webhook-bridge/src/lib.rs) — ブリッジとの読み書き、配る先の判定、署名、促しの一行、順番の保持（`holds_session`・`wants_signature`・`signer`・`signature`・`prompted`・`Notices`）
- [src-tauri/src/webhook.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/webhook.rs) — ブリッジのプロセスと受信ループ
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 部屋への投稿（`post_notice`）
- [sidecar/src/webhook-bridge.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/webhook-bridge.mjs) — 標準入力の終わりで終わるブリッジの起動
- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — 通知の畳み
