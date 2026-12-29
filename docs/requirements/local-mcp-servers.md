# ローカル MCP サーバ

## 目的

アプリ本体が自分のクライアントとして起動する MCP サーバ（既定は webhook のブリッジ）を、人が画面から、部屋の AI が道具から、確かめて立て直せるようにする。各サーバは部屋で話すアカウントとして見える。

## 要求

- **R-1 設定ファイル** — サーバの設定は `app_data_dir()/mcp-servers.json` に、Claude Desktop の `mcpServers` と同じ形（名前 → `command`・`args`・`env`）で持つ。ファイルが無いときは、同梱のブリッジ一件（名前 `github-webhook-mcp`、`command` はサイドカーを走らせる Node.js——インストール版は同梱の `node.exe`、開発用のフォルダーは `node`——、`args` は探索で見つけた `webhook-bridge.mjs` の絶対パス、`env` は空）を書き出す。探索がスクリプトを見つけられなければ書かない。既にあるファイルのアプリ自身のブリッジは、[インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md) R-7 のときだけ書き換える。
- **R-2 サーバはアカウント** — 各エントリは種別 `mcp` のアカウント一つに対応する。何を走らせるかはエントリが、誰として話すか（id・名前・色）は `config.json` のアカウントが持ち、互いに写しを持たない。エントリにアカウントが無ければ、config を読むときに id `mcp-<エントリの名前>`・エントリの名前・宣言の無い色で作り、既存のアカウントの名前と色には触れない。
- **R-3 作成** — アカウントの窓で種別 `MCP サーバ` を選んで作ると、エントリを書き、アカウントを保存してから、サーバを起動する。エントリの名前はアカウントの名前の空白を `-` にしたもの（空なら `mcp-server`）で、ファイルのエントリ・既存の `mcp` アカウントの `server`・既存のアカウント id と重なれば `-2`・`-3` と数える。起動に失敗してもアカウントは残る。作る窓に出るのはコマンド・引数・環境変数の欄だけで、状態・再起動・ログは出さない。欄を拒んだときは何も書かずに、窓に理由を出す。種別は作った後に変えられない。
- **R-4 削除** — `mcp` アカウントを確認のダイアログで削除すると、ファイルからそのエントリだけを外し、走っているサーバを止めて状態とログを捨て、その後にアカウントを消す。ファイルを書けなければアカウントも消さずに理由を出す。手でエントリを消したサーバのアカウントは、そのサーバが部屋で言ったことの話し手として残り、窓がそう言う。その削除はファイルに何もしない。
- **R-5 編集と再起動** — 保存は当該エントリの `command`・`args`・`env` だけを書き換え、他の欄・他のエントリ・他のキーは手で書かれたまま残す。保存は走っているサーバを止めず、ファイルが走っているものの起動元と違う間は画面がそう言う。再起動は今の実行を終わらせてファイルから読み直して立てる。保存していない変更がある間の再起動は、先に保存するよう言う。ファイルから消えたサーバでは同じボタンが「停止」になる。アカウントの窓の「保存」は、書き換えたサーバの欄も一緒に保存し、保存できなければ理由を出してアカウントも保存しない。「設定ファイルを開く」は、OS の既定のアプリでこのファイルを開き、無ければ既定を書き出してから開く。
- **R-6 欄の読み方** — 引数は一行一つ（空白を含むパスもそのまま一つ）。環境変数は `名前=値` を一行ずつ書き、最初の `=` で分け、値を丸ごと囲む一対の引用符は外す。`=` の無い行・名前の無い行・名前に空白を含む行・同じ名前の二度書き・コマンドの無いサーバは、行番号を付けて保存を拒む。値は書かれたまま保存する。
- **R-7 起動と状態** — アプリの起動時に、ファイルに並ぶすべてのサーバをシェルを挟まずに起動し、`env` はアプリの環境に足す。状態は「未起動」・起動中（`initialize` の答え待ち）・実行中・終了・失敗・停止で示す。終わったサーバを自動では立て直さない。
- **R-8 ログ** — サーバの標準エラーを一行ごとに届いた時刻つきで、サーバごとに直近 1000 行持ち、再起動をまたいで残す。アプリがそのサーバについて言うこと（起動・出せなかったイベント・終わった理由）も同じログに入れる。同じ行はアプリの標準エラーにも出す。
- **R-9 AI からの確認** — 部屋の席は `mcp_server_status` で、サーバごとの `server`・`name`・`account_id`・`listed`・`state`（`not_started`・`starting`・`running`・`ended`・`failed`・`stopped`）・`detail`・`generation`・`stale`・`notice_recipients` と、受け取り先の範囲 `notice_recipients_scope` を読む。受け取り先は、サーバが起動中か実行中である間、通知が出る部屋に居る AI の席（部屋ごとの `topic_id`・`account_id`・`name`）であり、止まっているサーバでは空である。読むだけで部屋に何も書かない。
- **R-10 AI からの再起動** — 部屋の席は `restart_mcp_server` に `server` と読んだ `generation` を `expected_generation` として渡して、一台ずつ再起動する。世代が今と違うか、ファイルに無いサーバなら断る。照合は新しい世代を取るのと同じロックの中で行う。再起動は画面と同じ処理で、新しい実行の状態を 200ms ごとに最大 10 秒読み直し、`came_back` を `running` なら `true`、`failed`・`ended` なら `false`、それ以外（起動中のまま・別の再起動に置き換わった）なら `null`（未確認）で返す。応答は `server`・`name`・`previous_state`・`state`（置き換わったときは `replaced`）・`came_back`・`detail`・新しい `generation`・再起動の前の `notice_recipients` とその範囲・知らせを出した部屋の数 `room_notices_posted` を持つ。一度も起動していないサーバの世代は 0 である。停止の道具は持たない。
- **R-11 再起動の知らせ** — 再起動の結果は、依頼した席の部屋と、受け取り先の席が居る部屋に、アプリの知らせとして一通ずつ出す。本文は誰がどのサーバを再起動してどうなったかと受け取り先の席の名前で、サーバはアカウントの呼び名で書き、エントリの名前と違えば括弧で添える。失敗なら理由、未確認ならその旨を足す。断ったときは何も出さない。
- **R-12 受け付ける席** — AI の道具を受け付けるのは、[AI からのセッション操作](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-control.md) R-1 と同じ認証を通った、稼働中のアカウントの席だけである。

## 適用範囲

- アプリ本体が起動するサーバだけ。席が自分の CLI に読み込んだ MCP サーバ（`.mcp.json` など）は出ず、ここでの再起動も届かない。
- `running` は `initialize` に答えたことであり、ブリッジ自身の WebSocket が繋がったことまでは確かめない。再起動の間に来たイベントは部屋に出ないが、ワーカーには未処理のまま残る。
- エントリの名前（ファイルのキーとアカウントの id）は作った時点の名前のままであり、アカウントを改名しても変わらない。
- 既定のブリッジは書き出した時点の絶対パスを指し続ける。リポジトリを動かすか、そのパスの作業ツリーを消すと、エントリは無いスクリプトを指してサーバは「失敗」になる。直すには欄を書き換えるか、ファイルを消して既定を書き出し直させる。起動のたびに探し直すことはしない。
- 環境変数はファイルに平文で置かれ、ファイルを読める者には読める。秘密の値はここに置かない前提である。

## 合格条件

- **R-1** — ファイルを消して起動すると既定のエントリが書かれ、ブリッジが前と同じに動く。
- **R-2** — ファイルに手でエントリを足すと、次の読み込みでそのアカウントが作られる。既にアカウントのあるエントリに二つめは作られない。
- **R-3** — 作ったサーバの最初の通知が、窓で決めた名前と色で出る。使用中の名前と同じアカウント名で作ると `-2` が付く。
- **R-4** — 削除の後、ファイルから当該エントリだけが消え、プロセスが止まる。読み取り専用のファイルでは何も消えず理由が出る。
- **R-5** — 保存の後もファイルの他のキーと手書きの値が残る。保存だけではサーバの PID が変わらない。
- **R-6** — `A=1=2` は名前 `A`・値 `1=2` になり、`A="x y"` は値 `x y` になる。`B` だけの行は行番号つきで拒まれる。
- **R-8** — 1005 行出したサーバのログは最新 1000 行を持ち、空行を持たない。
- **R-9** — 停止中のサーバの受け取り先が空で、実行中のサーバの受け取り先がどのサーバでも同じ顔ぶれである。
- **R-10** — 二つの席が同じ世代から同時に再起動すると、一方だけが再起動し、もう一方は断られる。ファイルに無い名前は止められずに断られる。
  - 失敗時: サイドカーの待ちが切れたり接続が切れたら「未確認」と返し、再試行の前に `mcp_server_status` を読むよう言う。
- **R-11** — 知らせが「Lay が MCP サーバー github-webhook-mcp を再起動しました（成功）」の行と「通知の受け取り先: Lin、Luna」の行をとり、同じアカウントの名前を一度だけ書く。受け取り先が居なければ「なし」と書く。

## 確認方法

- **R-1** — `mcp-servers` の `the_default_file_is_the_bridge_run_as_before`、`the_file_is_read_in_claude_desktops_shape`、`a_file_with_no_servers_lists_none`、`an_entry_that_is_not_a_server_is_named`。
- **R-2** — `mcp-servers` の `a_listed_server_with_no_account_is_given_one`、`a_server_that_has_its_account_is_not_given_a_second`、`an_account_whose_entry_has_gone_stays`、`an_id_already_in_use_is_not_given_twice`、`the_older_name_of_the_list_is_read_and_a_missing_list_is_made`、`a_config_that_is_not_an_object_is_left_alone`。
- **R-3** — `mcp-servers` の `a_new_entry_is_named_after_its_account`、`a_new_entry_does_not_take_a_name_in_use`。書く順序と起動に失敗してもアカウントが残ることは `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-4** — `mcp-servers` の `a_removal_takes_that_entry_and_nothing_else`、`a_removal_from_a_file_that_cannot_hold_it_is_refused`。
- **R-5** — `mcp-servers` の `a_save_touches_only_the_three_fields_it_was_handed`、`a_save_into_a_file_that_cannot_hold_it_is_refused`。保存が走っているサーバを止めないこと・再起動がファイルを読み直すこと・ファイルから消えたサーバの停止は `src-tauri` の `app_mcp::requirements_tests::status_reads_every_field_and_a_restart_reads_the_file_again`。保存していない変更での再起動の案内と「停止」のボタンは `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-6** — `mcp-servers` の `one_line_is_one_argument_spaces_and_all`、`the_environment_field_reads_name_equals_value`、`a_quote_on_one_side_only_is_kept`、`a_line_whose_meaning_would_be_guessed_is_refused`、`a_server_needs_a_command`。
- **R-7** — `src-tauri` の `app_mcp::requirements_tests::listed_servers_start_without_a_shell_and_an_ended_one_stays_ended`。起動中・実行中・停止は `app_mcp::requirements_tests::status_reads_every_field_and_a_restart_reads_the_file_again`。
- **R-8** — `mcp-servers` の `the_log_keeps_the_last_lines_and_skips_blank_ones`。
- **R-9** — `mcp-servers` の `seat_names_keep_one_name_per_account_in_order`（受け取り先の名前のまとめ方）。応答の欄は `src-tauri` の `app_mcp::requirements_tests::status_reads_every_field_and_a_restart_reads_the_file_again`。
- **R-10** — `mcp-servers` の `a_restart_goes_ahead_only_on_the_generation_read`、`an_unlisted_name_is_refused_rather_than_stopped`、`came_back_is_known_only_once_the_run_settled`。稼働アプリでの再起動は運用で確認する。
- **R-11** — `mcp-servers` の `the_notice_says_who_which_server_what_and_the_notice_recipients`。
- **R-12** — `mcp-config` の `caller_authority_is_live_launch_and_current_socket_bound`（セッション操作と共通の認証）。

## 実現

- [crates/mcp-servers/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-servers/src/lib.rs) — ファイルの読み書き、欄の読み方、アカウントの補い、ログ
- [crates/mcp-servers/src/room_control.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-servers/src/room_control.rs) — 世代の照合、結果の判定、知らせの本文
- [src-tauri/src/app_mcp.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/app_mcp.rs) — サーバの起動・再起動・状態、作成と削除
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — アカウントの窓の「サーバ」の項目
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `mcp_server_status`・`restart_mcp_server`
