# 共通の Codex 接続

## 目的

スマホ接続を選んだ Codex の席のうち、同じログインで互換な設定のものを、一つの app-server と一件のスマホ登録で共有する。トピックや作業フォルダーが違っても、スマホは一度のペアリングでそれらの席の会話を続けられる。共有しても、部屋の資格・席の会話・席の停止は席ごとに分かれたままにする。

## 要求

- **R-1 共有する単位** — スマホ接続を選んだ席は、認証 HOME（`CODEX_HOME`、無ければ既定の `~/.codex` を実パスに直したもの）ごとに一つの app-server を共有する。共有するには、ログインの識別（R-2）と、server の起動の設定（コマンド・server の行・環境。トークンの digest を除く）が一致していなければならない。トピック・作業フォルダー・アカウントの表示名は共有の鍵にしない。別の認証 HOME は別の server を持つ。
- **R-2 ログインの識別** — 認証 HOME の `auth.json` から、`auth_mode`（無ければ `chatgpt`）、選んだ workspace の `tokens.account_id`（無ければ ID token の `chatgpt_account_id`）、ID token の `chatgpt_user_id`（無ければ `user_id`）だけを読み、メモリの中で一つのハッシュにする。token・更新時刻は識別に使わないので、同じログインの token の更新は共有を妨げない。ほかの欄は値に写さず、ログ・起動の行・エラーに出さない。ID token は署名を検証せず、識別の材料としてだけ読む。
- **R-3 識別できないとき** — `auth.json` が無い・読めない、識別子が欠ける、`auth_mode` が `chatgpt` でない（API キーなど）、keyring だけのログインなど、安全に識別できない席は共有せず、その席だけの app-server で接続する。接続画面に「共通接続を利用できるログイン識別子を確認できないため、従来の席別接続を使っています。keyring のみのログインなどは共通接続の対象外です。」と出す。keyring の秘密を取り出したり、別の保存先へ写したりしない。
- **R-4 合わない設定** — 同じ認証 HOME の server が既にあり、起動の設定が違う席は、黙って最初の設定へ合わせない。
  - その server を使う席が無く、開いたままの会話も無ければ、古い server を止め、終わったのを確かめてから、新しい設定で作り直して起動する。起動の途中の席と、止めて後始末の途中の席も、使っている席に数える。後始末は最大 12 秒、会話が閉じるのは最大 5 秒待つ。
  - ほかの席が使っている、会話が開いたまま（スマホなど）、または会話の有無を確かめられないときは、server を止めずに起動を断る。文面は、何が使っているかと次にすることを言う。環境変数の名前も値も出さない。
  - 部屋の道具での再起動は、ほかの席が同じ server を使っていて設定が合わなければ、今の席を止める前に断る。
  - 同じ認証 HOME でログインが替わっていれば、走っている席を守るため起動を止め、アプリの再起動を促す。使っている席が無くても作り直さない。
- **R-5 保存先** — スマホ接続を選んだ席の app-server には、アプリデータの `codex-seat-sqlite/<SHA-256>` を `sqlite_home` として、server の行の最後の全体設定として渡す。
  - 共有の server では、ハッシュは共有用の名前空間とログインの識別（R-2）と認証 HOME から作る。ログインが替われば別の保存先になり、前のスマホ登録を新しいログインへ引き継がない。最初に共有へ移るときは、スマホの再ペアリングが要る。
  - 共有しない席（R-3）では、ハッシュはトピックの id とアカウントの id から作る。
  - ハッシュは版の印と各 id の長さを含めて作る固定長の 64 桁の小文字の 16 進であり、id の区切りの取り違えや保存先の外への脱出が起きない。
  - 最も長い補助ファイル（`thread_history_1.sqlite-journal`）までの全パスを Windows の UTF-16 の単位で数え、248 単位を超えれば、起動の前に止めてアプリデータの保存先を短くするよう促す。長いユーザー名や ASCII でない root にも同じ数え方をする。
  - 以前の形の保存先（トピック・アカウントごとの旧い DB）は読み替え・移動・削除・併合・失効をしない。新しい保存先では、スマホのペアリングをやり直すことがある。`CODEX_HOME`、既存の rollout、書き手の錠、保存済みの再開の会話 id は変えない。スマホ接続を選んでいない席の保存先と起動は変えない。
- **R-6 server の起動と環境** — 共有の server は、部屋を持たないアプリ所有の作業先（アプリデータの `codex-shared-runtime`）で起動する。環境は、Pullcept 自身の環境にアカウントの環境変数を重ね、`PULLCEPT_` で始まる変数とキャラクターの変数を除き、`CODEX_HOME` を認証 HOME にしたものである。
  - 起動オプションの `-c` のうち `hooks`・`tools`・`mcp_servers` に関わるものは server の行に載せず、会話ごとの設定として渡す。model・effort・作業フォルダー・承認と sandbox・指示・計画のツール・止める style hook・部屋の MCP も会話ごとに渡す。
  - 会話ごとの設定では、その席の部屋の MCP だけを有効にし、server の設定にあるほかの Pullcept の部屋の MCP は明示的に無効にする。
  - 購読者の無い待機中の会話を閉じるまでの時間（`thread_unload_delay_secs`）は、利用者が書いていなければ 0 秒にする。
  - 部屋の MCP の定義と Codex の起動の他の要求は [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) と同じである。
- **R-7 部屋の資格は席の寿命に縛る** — 部屋のトークン・投稿先・起動の capability は、server の引数にも設定にも載せない。席ごとに作業先へ一回限りのファイル（`seat-<UUID>.json`）を新しく作り、サイドカーの環境に要る `PULLCEPT_` の値だけを書き、会話の設定にはそのパスだけを載せる。サイドカーの起動補助はファイルを読んで環境に移し、読めたことを `.ready` の印で知らせる。アプリは印を 30 秒まで待ち、来なければ起動を止める。ファイルは席が止まるまで残し、Windows ではアプリのハンドルが閉じれば消える（delete-on-close）ので、正常に終わってもアプリが落ちても残らない。部屋への参加は起動の世代を照合するので、別の起動がファイルを読んで席を取り直すことはできない（[起動とサイドカーの対応](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sidecar-admission.md)）。
- **R-8 接続画面** — 共有の席の接続画面は見出しを「共通の Codex スマホ接続」とし、同じログインと互換な設定の席で共有すること、別のトピック・作業フォルダーでもペアリングが共通であること、最初の移行で再ペアリングが要ること、席を止めても共通接続は残ること、起動の設定を変えると使われていない接続は作り直すこと、スマホで会話を開いたままだと席を再開できない場合があることを示す。「共有接続を停止」を押すと全席とスマホへの影響を示して止めず、二度目の「全席の共有接続を停止する」で初めて止める。アプリの側も確認の無い停止を断る。ブラウザの確認の窓は使わない。
- **R-9 寿命** — 共有の server は最初に使う席の起動で作り、最後の席が閉じても、アプリが終わるまで残す。例外は、設定の違う席の起動で作り直すとき（R-4）だけである。作りかけが失敗すれば次の席が作り直せる。スマホ接続は server を作ったときに一度だけ始め、席を足しても、server を作り直しても、人の止めた接続を始め直さない。アプリの終了で各 server を一度だけ止め、Windows ではアプリが落ちても job object が server の木を止める。server が自分で終われば、その席は切断として知らせ、以後の起動は「共有 Codex 接続が終了しました。Pullcept を起動し直してください。」で止める。アプリが勝手に起動し直したり、繋ぎ直し続けたりしない。
- **R-10 席の停止は部屋から離れること** — 共有の席を止めるのは、その席が部屋から離れることであり、共有の接続の停止ではない。その席の関所・端末・見張り・資格のファイルと部屋への参加を失効させる。見張りは、走っているターンがあれば中断を送ってその答え（ターンの終わり）を最大 5 秒待ち、次に会話の購読をやめてその答えを最大 5 秒待ってから接続を閉じる。会話の予約はこの後始末が終わってから外す。ほかの席と server は止めない。スマホが会話を購読していれば、server は会話と書き手を持ち続け、スマホからの会話は続けられるが、止めた席の部屋の道具は使えない。書き手が解放されたとは表示しない。
- **R-11 再開と開いたままの会話** — 一つの会話は一つの席だけが予約し、ほかの席は「この会話は別の席で利用中です。」で断る。共有の席の再開は、止めている途中の席の予約が外れるのを最大 12 秒待ち、その会話が server に開いたまま（loaded）でなくなるのを最大 5 秒待つ。開いたままの会話への再開では CLI が部屋の設定の上書きを無視するので、それでも開いたままなら再開を止め、会話の状態で文面を分ける。
  - 実行中（`active`）なら「この会話はまだ処理を続けています（前の作業が終わっていないか、ほかの端末やアプリで実行中です）。…」
  - それ以外なら「この会話はほかの端末やアプリ（スマホ・デスクトップアプリなど）でまだ開かれています。…」

  どちらも原因をスマホに限らず、閉じて少し待ってから再試行するよう促し、履歴を保つことを言う。部屋の設定を会話へ適用できたと確かめられなかったときも、成功として扱わず止める。会話を archive・削除・巻き戻しして強制的に閉じることはしない。
- **R-12 開いたままの会話の手がかりを残す** — 再開を R-11 で止めたとき、`%APPDATA%\org.liplus-project.pullcept\logs\codex-thread-hold.log` に `[codex-thread-hold] held thread=<会話 id> at=<UTC 時刻> status=<会話の状態か -> pid=<共有の server の pid> gateway=<その会話の関所が server へ開いたままの接続の数> sqlite_home=<保存先の JSON 文字列か ->` の一行を書く。共有の席の見張りが会話から離れたときは `[codex-thread-hold] left thread=<会話 id> at=<UTC 時刻> turn=<ターン id か -> turn_ended=<yes|no|-> unsubscribed=<yes|no|->` を書く（`-` は送っていない）。項目は空白と制御文字を `_` に替えて 120 文字で切る。書くのは id・時刻・数・パスだけで、トークンや会話の本文は書かない。離れたときの行は予約を外した後に書く。開けない・書けないときは捨て、起動と停止の判断と待ちは変えない。

## 適用範囲

- スマホ接続を選んだ種別 `Codex CLI` の席（[Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md) R-1）。スマホ接続を選んでいない席、hook 方式の席、Claude Code の席、人、ローカル MCP サーバの経路は変えない。
- 席から共有の server への通り道は [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md) が持つ。
- server の API は会話の購読者を返さないので、R-11 で再開を止めた時点では保持者を名指せない。保持者は R-12 の行の pid と時刻から、保存先の CLI 自身のログ DB を引いて後から読む。ログ DB の会話を持たない行は server のプロセスごとに一定の数しか残らず、使っている間は古い行から消える。
- 作り直し（R-4）は、開いたままの会話が無いのを見た直後に server を止める。その一瞬にスマホが会話を開けば、その接続は切れる。server には、新しい接続を断ってから止める手段が無い。会話の履歴は残る。
- 合成の試験は起動の組み立て・答えの対応・秘密の除外・画面の寿命を扱う。実機での共有、分けた後の既存の会話の再開と書き手の錠、複数の端末の表示と送り先、承認、切断と再接続、長時間の共存、保存先の DB を作り直した時の会話の一覧への影響は、別に実機で確かめる。接続済みの表示や CI の成功を、これらの実証とは扱わない。スマホ側で会話を閉じたときに購読が外れるかは確かめていない。

## 合格条件

- **R-1** — 別のトピック・別の作業フォルダーの二つの席が、同じログインなら一つの server を共有し、server の起動は一度だけである。
- **R-2** — token が更新されただけの `auth.json` は同じ識別になり、workspace かユーザーが替わると別の識別になる。
- **R-3** — 識別できないログインの席は席ごとの接続で起動し、接続画面にその理由が出る。
- **R-4** — 使っている席も開いたままの会話も無ければ、設定の違う席は新しい server で起動し、古い server は先に終わっている。席か会話があれば起動が止まり、server は替わらない。ほかの席があるときの再起動は、今の席を止めずに断られる。
- **R-5** — 248 単位を超える保存先では、CLI を起動する前に止まる。旧い保存先が残る。
- **R-7** — 席の資格のファイルが、席の終わりとともに消え、消えた後の起動補助は部屋に入らない。
- **R-8** — 一度目の「共有接続を停止」では止まらず、二度目で止まる。
- **R-9** — アプリの終了で server は一度だけ止まる。作りかけに失敗した後の席が作り直せる。人が止めたスマホ接続は、server を作り直した後も止まっている。
- **R-10** — 実行中のターンのある席を止めると、ターンが中断され、会話が閉じる。
- **R-11** — 止めている途中の席の会話は、その席が離れた後に再開でき、別の席が持っている会話は断られる。
- **R-12** — 行に会話の本文もトークンも無い。

## 確認方法

- **R-1** — `codex-remote` の `first_start_race_last_lease_and_app_shutdown_have_one_owner`。`mcp-config` の `randomized_listener_keys_are_not_process_configuration`。
- **R-2** — `mcp-config` の `identity_ignores_refresh_but_detects_workspace_and_user_switch`。
- **R-3** — `sidecar/test/codex-remote-ui.test.mjs`「unknown shared identity displays dedicated-connection fallback notice」。`tests/codex-remote.browser.test.mjs`「shared remote dialog confirms global stop in the app without native confirm」（席別接続の案内）。
- **R-4** — `codex-remote` の `login_and_configuration_mismatch_do_not_replace_a_server_in_use`、`unused_server_with_other_settings_is_stopped_before_its_replacement_starts`、`a_seat_that_stays_refuses_the_replacement_at_once`、`a_leaving_seat_is_waited_for_and_still_counts_until_it_has_left`、`an_open_or_unreadable_conversation_keeps_the_server`、`an_ended_or_unstoppable_server_is_not_followed_by_a_second`、`a_start_during_the_replacement_waits_and_never_joins_the_old_server`、`restart_is_refused_before_its_stop_only_while_another_seat_stays`、`open_threads_reads_every_page_and_an_unreadable_answer_is_not_empty`、`open_conversation_keeps_the_server_and_its_close_lets_it_be_replaced`（固定版の CLI）。`src-tauri` の `changed_settings_replace_an_unused_shared_server_and_keep_the_persons_stop`、`restart_with_changed_settings_is_refused_while_another_seat_is_on_the_server`。
- **R-5** — `mcp-config` の `stable_seat_paths_do_not_share_registration_or_escape`、`digest_is_fixed_safe_unambiguous_and_stable_for_utf8_identifiers`、`windows_uuid_paths_budget_the_database_and_every_auxiliary_suffix`、`long_and_non_ascii_roots_are_checked_in_utf16_before_launch`、`shared_enrollment_follows_login_context_without_touching_old_paths`、`override_is_last_global_setting_and_auth_listener_is_unchanged`。
- **R-6** — `codex-remote` の `native_shared_threads_gateway_phone_detach_cold_resume_and_real_tui`（固定版の CLI での会話ごとの部屋の設定）。`src-tauri` の `shared_thread_disables_other_room_mcps_and_keeps_the_own_and_non_room_servers`。
- **R-7** — `codex-remote` の `active_file_can_be_read_and_owner_drop_revokes_bootstrap`。`sidecar/test/shared-seat.test.mjs`「seat bootstrap stays reusable during its lease and fails closed after revocation」。
- **R-8** — `sidecar/test/codex-remote-ui.test.mjs`「shared connection names its scope and requires a second explicit stop click」。`tests/codex-remote.browser.test.mjs`「shared remote dialog confirms global stop in the app without native confirm」。
- **R-9** — `codex-remote` の `first_start_race_last_lease_and_app_shutdown_have_one_owner`、`failed_start_can_retry_and_failed_claim_cannot_release_another_seat`、`a_replacement_keeps_the_persons_stop_and_nothing_else`、`a_failed_replacement_hands_the_stopped_server_to_the_next_start`。`src-tauri` の `changed_settings_replace_an_unused_shared_server_and_keep_the_persons_stop`。
- **R-10** — `codex-remote` の `unsubscribe_is_sent_only_after_the_interrupt_is_answered`、`turn_completed_for_this_thread_ends_the_interrupt_wait`、`an_earlier_turns_completion_does_not_end_the_interrupt_wait`、`no_turn_means_only_unsubscribe`、`a_silent_native_is_left_within_the_bounds`、`stopped_seat_interrupts_its_running_turn_and_the_thread_unloads`。
- **R-11** — `codex-remote` の `claim_within_waits_for_the_leaving_seat_and_still_refuses_a_held_one`、`native_shared_threads_gateway_phone_detach_cold_resume_and_real_tui`。`mcp-config` の `held_message_tells_a_running_turn_from_an_open_client_and_names_no_single_cause`。
- **R-12** — `mcp-config` の `hold_lines_pin_the_native_log_rows_and_carry_no_free_text`。

## 実現

- [crates/mcp-config/src/codex/remote.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/remote.rs) — ログインの識別（`auth_identity`）、設定の鍵（`process_key`）、保存先（`sqlite_home`・`shared_sqlite_home`・`isolate`）
- [crates/mcp-config/src/codex/app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/app_server.rs) — 会話ごとの設定の振り分け（`shared_options`）、server の行（`shared_server_args`）、部屋の MCP（`shared_room_config`）、再開を止めたときの文面と記録の行
- [crates/codex-remote/src/pool.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/codex-remote/src/pool.rs) — 共有の server の持ち主（`Pool`）、作り直しの判断、server を使う席の数（`Use`）、会話の予約（`ThreadLease`）
- [crates/codex-remote/src/credential.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/codex-remote/src/credential.rs) — 席の資格のファイル
- [crates/codex-remote/src/detach.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/codex-remote/src/detach.rs) — 止めた席の見張りが会話から離れる手順
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 共有するかの判断、環境と保存先の組み立て（`shared_process`）、再起動の前の照合（`preflight_shared`）
- [src-tauri/src/codex_app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_app_server.rs) — 共有の server の起動（`start_shared`）、再開の待ち、停止
- [sidecar/src/shared-seat.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/shared-seat.mjs) — 資格のファイルを読む起動補助
- [src/codex-remote.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/codex-remote.ts) — 共有の表示と二段の停止
