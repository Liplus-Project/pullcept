# 発言の配送（端末への入力）

## 目的

部屋で言われたことを、誰が言ったものでも同じ一本の経路で各 AI セッションへ届け、セッションが「誰が・誰に・どの重みで」言ったかを取り違えずに読めるようにする。

## 要求

- **R-1 一本の経路** — 画面の人の発言、セッションの発言、ローカル MCP サーバの通知、アプリ自身の知らせは、どれも同じ配送処理を通る。床の判定・ログへの追記・画面への表示・端末への入力は、発言者の種類で分岐しない。
- **R-2 端末へ打つ** — 発言は、発言者の席を除く、その部屋で走っている各セッションの端末（PTY）へ入力として打つ。部屋は発言をセッションへ別の経路（channel など）で押し届けない。同じアカウントを名乗る接続が複数あっても、一つの端末へは一度だけ打つ。走っているセッションを持たない接続へは何も配らない。
- **R-3 札** — 打つ入力の一行目は部屋の札 `[pullcept] {…}` であり、鍵は `role`・`from`・`message_id`・`at`・`to` の順に並ぶ。`full_name` は話し手の元の名前が呼び名と違うときだけ付く。`to` は宛先があるときだけ、名前の並びとして付く。宛先のある発言では、受け手自身の呼び名と元の名前（`you`・`your_full_name`）を足す。`at` は端末を動かす PC の現地時刻を分まで（秒は切り捨て）時差付きで書き、時刻として読めない発言には付けない。札は JSON であり、名前の中身で鍵を書き足せない。
- **R-4 `role` はアプリが決める** — `role` は発言が部屋へ入った口だけから決め、本文からは決して取らない。画面のコマンドから来た発言だけが `admin`、ローカル MCP サーバの通知は `mcp`、アプリ自身の知らせは `app`、部屋ソケットからの発言はその席が名乗ったアカウントの種別（`claude_code` / `codex_cli` / `cli`）である。名乗りが無い・アプリに無いアカウント・`admin` や `mcp` や `app` を名乗ったソケットの発言は `unknown` とする。
- **R-5 本文** — 札の後ろには言われた本文をそのまま続ける。本文は送信キーを持たない：改行は `\n` にそろえ、タブ以外の制御文字は落とす。本文に札の形の行があっても、それは本文である。
- **R-6 打ち方** — 本文を一回の書き込みで送り、200ms 置いて送信キー `\r` を別の書き込みで送る。一つの端末へ打つ発言は一本の列に並べ、前の発言を打ち終えてから次を打つ。打ち方は端末ペインの貼り付けと Enter と同じであり、ブラケットペーストの印（`ESC[200~`・`ESC[201~`）は付けない。席が応答中かどうかは見ずに打つ。
- **R-7 打ちかけを壊さない** — 人がその端末の入力欄に送信していない文字を残している間は、その端末への発言を保留し、人が送信するか入力を消したら、保留した発言を届いた順に打つ。打ちかけの文字を消して打つことはしない。
  - 待たせるかどうかは打つ瞬間に決める。保留した発言がある間に届いた発言は、その後ろに並ぶ。
  - 打ちかけは、端末ペインが PTY へ送ったキーから読む。`Enter` だけの書き込みは送信、`Ctrl+C`・`Ctrl+U`・二度続けた `Esc` は消去、`Backspace` は一文字、`Ctrl+W` は一語を消したと読む。ほかの制御キー一つとエスケープシーケンス（矢印など）は何も変えない。それ以外は入力された文字であり、一回の書き込みで来た貼り付けは改行を含んでいても文字と読む。
  - アプリが打った送信キーは、その間に人が打った文字も一緒に送るため、送信の後は入力欄を空と読む。
- **R-8 許可待ちの席に打たない** — Claude Code の席が許可の画面で止まっている間、その席への発言は預かり、待ちが終わってから届いた順に一度だけ打つ。
- **R-9 端末の出力は読まない** — アプリは端末へ書くが、部屋に並ぶ発言の出所として端末の出力を読まない。端末ペインのキーは、打ちかけの有無を決めるためだけに読む。

## 適用範囲

- このアプリが部屋（トピック）の席として起動した CLI セッション（Claude Code・Codex CLI・汎用 CLI）。
- このアプリが起動していない接続（外部のクライアントがサイドカーで繋いだもの）には打つ端末が無く、R-2〜R-8 は働かない。それらは過去の発言を読み出しの道具で自分から読む（[トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md) R-7）。
- 部屋から再起動した席へは、立ち上がるまで発言を溜め、一件ずつ渡す。アプリが一つの席にだけ渡す非公開の入力も含め、[再起動の後の受け渡しと最初の挨拶](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/restart-delivery.md) が持つ。
- 応答中に打った発言は捨てられず、CLI の順番待ちに積まれて、道具の結果が返った後に席へ渡る（Claude Code で観測）。
- 端末へ打った入力は、`role` が何であれ CLI の上では利用者の発言と同じ区画に入る。重みの区別は札の読み方の作法（[部屋の作法と署名](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md)）に頼る。
- 端末の出力を読まないため、確認の画面の上に届いた発言は、その画面への入力として読まれうる。
- 打ちかけはキーから読むため、上矢印で呼び戻した履歴は打ちかけと読めず、発言がその行へ連結されうる。確認への答えのキーは打ちかけと読まれ、次の送信か消去まで発言が待つ。

## 合格条件

- **R-1** — 画面・セッション・通知・アプリの知らせのどの発言も、同じ形でログに一行入り、画面に一行出て、端末へ札付きで打たれる。
- **R-2** — 発言者自身の端末には打たれない。同じアカウントの二つの接続がある部屋では、その端末に一度だけ打たれる。走るセッションを持たない接続が居ても、どこにも打たれず、配送は失敗しない。
- **R-3** — 札は一行で、鍵の順が上のとおりである。宛先の無い発言の札に `to`・`you`・`your_full_name` が無い。名前に `"` や `]` を含めても、札に別の鍵が増えない。
- **R-4** — ソケットから `admin` のアカウント id を名乗って送っても、札の `role` は `admin` にならない。
- **R-5** — 本文中の `\r` やタブ以外の制御文字は端末へ届かず、送信キーは最後の一つだけである。
- **R-6** — 二つの発言が同時に届いても、片方の本文がもう片方の本文と送信キーの間に入らない。
- **R-7** — 打ちかけの間に届いた発言は人の文字と連結されず、送信または消去の後に届いた順で打たれる。人の打った文字は失われない。
  - 読めない場合: 上矢印で呼び戻した履歴は打ちかけと見えず、その行へ発言が連結されうる。確認画面への答えのキーは文字の入力に見え、次の送信か消去まで発言が待つ（受容した制約）。
- **R-8** — 許可待ちの間に届いた発言は許可の画面に送信キーを渡さず、待ちが終わってから順に一度ずつ打たれる。
- **R-9** — 端末に何が出ても、部屋の発言一覧は変わらない。

## 確認方法

CI テストは `crates/*` を `cargo test`、`sidecar/test/` を `node --test` で実行する（`.github/workflows/ci.yml`）。

- **R-1** — `src-tauri` の `room::floor_log_requirements_tests::every_kind_of_speaker_goes_through_the_one_delivery`（四種の発言が同じ床・ログ・画面へのイベントに同じ順で載ること）。端末への入力が同じであることは未（CI に走るセッションの端末が無い）。
- **R-2** — `terminal-input` の `the_screen_has_no_terminal_and_every_session_gets_its_post`、`a_session_is_never_typed_its_own_post`、`a_notice_reaches_every_session`、`a_seat_with_no_running_terminal_is_not_a_target`、`one_terminal_is_typed_into_once`。端末へ実際に打たれることは未（CI に走るセッションの端末が無い）。
- **R-3** — `terminal-input` の `the_label_reads_role_from_message_id_at_to_in_that_order`、`several_addressees_are_one_list_in_the_order_they_were_named`、`an_unaddressed_post_has_no_to_key`、`recipient_identity_is_only_added_to_addressed_terminal_posts`、`at_is_the_local_minute_with_its_offset`、`seconds_are_dropped_not_rounded`、`a_post_whose_time_could_not_be_read_has_no_at_key`、`a_name_cannot_write_a_key_of_its_own`、`an_addressee_cannot_close_the_list_and_write_a_key_of_its_own`、`full_name_is_metadata_and_nickname_is_address`。札の綴りとサイドカーの作法の一致は `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。
- **R-4** — `terminal-input` の `admin_comes_from_the_screen_alone`、`a_session_carries_the_kind_it_was_launched_as`、`a_notice_is_said_as_an_mcp_account`、`the_app_speaks_as_app_and_the_socket_cannot`。
- **R-5** — `terminal-input` の `the_body_follows_the_label_as_it_was_said`、`nothing_typed_is_the_submit_key`、`a_label_written_in_the_body_is_body`、`a_control_character_is_not_typed_but_a_tab_is`。
- **R-6** — 未。200ms の値は計測していない。運用では実機の端末で一つの入力にまとまることで観測する。
- **R-7** — `terminal-input` の `a_box_nobody_typed_in_is_empty`、`typed_and_not_sent_is_waiting`、`enter_sends_it`、`a_paste_is_text_even_with_line_endings_in_it`、`erasing_every_character_empties_it`、`ctrl_c_and_ctrl_u_empty_it`、`ctrl_w_takes_one_word`、`esc_twice_empties_it_and_once_does_not`、`an_arrow_or_a_lone_control_key_changes_nothing`、`a_submit_the_room_typed_takes_the_box_with_it`。保留と再開の列は `src-tauri` の `pty::hold_requirements_tests::posts_wait_behind_unsent_text_and_come_out_in_order`。
- **R-8** — `mcp-config` の `prompt_hold` のテスト（`a_free_seat_is_typed_into_at_once`、`a_waiting_seat_keeps_posts_and_gets_each_once_in_order_after_the_wait`、`a_post_after_the_wait_does_not_overtake_what_was_kept`、`one_hand_over_at_a_time`、`a_refused_item_goes_back_to_the_front_and_nothing_is_lost`）。
- **R-9** — 未（読まないことは振る舞いとして観測できず、コードの読みでしか確かめられない）。

## 実現

- [crates/terminal-input/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/terminal-input/src/lib.rs) — 札と本文の組み立て、`role` の決定、打つ先の選択、打ちかけの判定
- [crates/mcp-config/src/prompt_hold.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/prompt_hold.rs) — 許可待ちの間の預かりと引き渡し
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 配送処理 `deliver()`、席の台帳、打ち込みの列
- [src-tauri/src/pty.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/pty.rs) — PTY への書き込み
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — 札の読み方を述べる作法
