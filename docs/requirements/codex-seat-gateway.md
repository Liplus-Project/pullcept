# 席の関所

## 目的

共有の Codex の server（[共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md)）に繋ぐ各席の端末が、自分の会話とその子の会話だけを読み書きでき、ほかの席の会話や server 全体の設定には触れられないようにする。server の生のトークンは端末に渡さず、席ごとの関所を通す。関所が知らない操作は通さない。

## 要求

- **R-1 席ごとの関所** — 共有の席ごとに、`127.0.0.1` の空いた港で待つ関所を一つ立て、端末の TUI はそこへ繋ぐ。TUI の認証は席ごとに作るトークン（[Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md) R-3 と同じ渡し方）であり、server のトークンは関所だけが持つ。関所が同時に受ける接続は 16 までである。接続の後に認証の要求が少し遅れて届いても、2 秒までは待ち、それだけでは切らない。席が止まれば関所は開いている接続をすべて閉じる。
- **R-2 通す操作** — 関所は許した操作だけを server へ通し、知らない操作は「method is unavailable through this seat」で断る。
  - 会話を名指す操作（会話の再開・読み取り・購読の解除・名前・ターンと項目の一覧・圧縮・設定の更新・巻き戻し・項目の注入、ターンの開始・誘導・中断、MCP の状態と道具と資源、背景の端末、目標、シェルのコマンド、添付、レビュー）は、自分の会話か自分の子の会話を名指すときだけ通す。
  - 会話を名指さない読み取り（初期化・モデルの一覧・アカウントの読み取り・利用量の読み取り・協働モードと実験機能の一覧・設定の要件）は通す。
  - 別の席の会話を名指す要求は、どの操作でも「another seat's thread is not accessible」で断る。会話の一覧、新しい会話・分岐の作成、ログアウト、設定の書き込み（R-6 を除く）、コマンドの実行、スマホ接続の操作は通さない。
- **R-3 子の会話の持ち主** — 子の会話を自分のものとして扱うのは、自分の会話（またはその子）を送り手とする server のエージェント生成の知らせ（`collabAgentToolCall` の `spawnAgent`）が受け手として名指した会話だけである。繋ぎ直し・停止後の再開では、server の祖先指定の一覧（`thread/list` の `ancestorThreadId`）を関所専用の接続で読み、親をたどって元の席の会話に行き着く会話だけを子として取り直す。購読を始めた後にも読み直し、スマホが先に生成した子も拾う。
- **R-4 知らせと承認** — server からの知らせは、自分の会話と自分の子の会話のものだけを TUI へ流す。会話の開始の知らせなど全体へ流れる知らせも、ほかの席の会話は見せない。アカウントの更新と利用量の更新の知らせは、ほかの席にも届く。server からの承認の要求の id は接続ごとに覚え、その接続が返す答えだけを通す。ほかの接続の承認の id で答えることはできない。TUI の要求の id も接続ごとに対応を取り、重複した id は断る。
- **R-5 hook と skill の一覧は席の作業フォルダーだけ** — `skills/list` と `hooks/list` は、`cwds` が空でなく、全要素を実パスに直した結果が席の作業フォルダーと一致するときだけ通す。
  - `hooks/list` が `threadId` だけを持ち（会話の在る席の `/hooks`）、その会話が自分か自分の子のものなら、`cwds` が無いか空でも通す。`threadId` と空でない `cwds` の両方は断る。`threadId` が null の要求は、会話を名指さないものとして `threadId` を取り除いてから照合する。
  - `hooks/list` の答えは、どちらの形でも、各項目の `cwd` が席の作業フォルダーと一致するときだけ TUI へ返し、外れればエラーに替える（`threadId` を知らない旧い server は自分の作業フォルダーを列挙するため）。
  - 席の作業フォルダーが分からない席では、どちらの一覧も断る。`skills/list` に会話を名指す形は無い。
- **R-6 `/hooks` の ON/OFF と信頼** — 設定の書き込みのうち `config/batchWrite` だけを、TUI の `/hooks` が送る形に限って通す。
  - 欄は `edits`・`reloadUserConfig`（真偽値）・`expectedVersion`（null か文字列）・`filePath`（null だけ）に限る。ほかの欄やファイルを指す `filePath` は断る。
  - 各 edit は `keyPath` が `hooks.state`、`mergeStrategy` が `upsert` で、値は hook の鍵ごとの変更である。変えてよいのは `enabled`（真偽値）と `trusted_hash`（文字列）だけで、null・別の型・ほかの欄は断る。
  - 書けるのは、書き込みのたびに関所が専用の接続で server に聞き直した `hooks/list`（`cwds` は席の作業フォルダー一つ、答えも R-5 と同じ照合）に在る hook だけである。TUI が先に受け取った一覧は使わない。起動がその席の会話で止めている style hook は、一覧に在っても対象から外す。
  - 管理された hook（`isManaged` が false と示されないもの、または `trustStatus` が `managed` のもの）には何も書かせない。信頼は、その時点の `currentHash` と同じ値を書くときだけ通す。信頼の取り消しは席からはできない。
  - 聞き直せない・作業フォルダーが分からない・答えが作業フォルダーの外を指すときは断る。エラーは欄の名前だけを示し、値は出さない。
  - 書いた hook の状態は共有の server の `CODEX_HOME` の `config.toml` に入るので、同じログインのほかの Codex の席と、同じ `CODEX_HOME` で動く Pullcept の外の codex にも効く。席ごとの設定にはならない。信頼の確認画面は TUI のものであり、Pullcept は変えない。
- **R-7 TUI の会話の再開** — TUI の `thread/resume` は、起動が設定を済ませた席への接続として扱う。
  - 設定の欄（`model`・`modelProvider`・`serviceTier`・`cwd`・`permissions`・`baseInstructions`・`developerInstructions`・`sandbox`・`approvalsReviewer`・`personality`・`runtimeWorkspaceRoots`・`config`・`approvalPolicy`）は JSON の型だけを確かめて受け、null も含めて server へは送らない。列挙の値は確かめない（利用者の codex の更新で値が増えても席の起動を止めない）。
  - server へ送るのは、持ち主を確かめた `threadId` と、型を確かめた `excludeTurns`・`initialTurnsPage` だけである。要求全体にほかの席の会話の参照が無いかを先に確かめる。
  - 履歴を差し替える `history`・`path` と、知らない非 null の欄は断る（知らない欄は履歴を選ぶ操作かもしれず、黙って捨てると安全でない）。知らない null の欄は許す。エラーは該当する欄の名前だけを示し、値は出さない。codex の更新の後にこの拒否が出れば、新しい欄との互換を確かめる。
  - TUI は成功の答えの設定を採るので、設定を書いた HOME からでも、起動の作業フォルダー・部屋の MCP・権限・モデルを保って繋がる。

## 適用範囲

- 共有の server を使う種別 `Codex CLI` の席（[共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) R-1）。共有しない席の端末は、その席だけの server へ直接繋ぐ（[Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md)）。
- 関所が知らない操作は断るので、対応していない TUI の管理の操作はエラーになり得る。受け入れた範囲である。
- R-5・R-6 は CLI 0.170.0 の TUI と server の形に合わせている。固定版の CLI（0.162.1）での null の信頼の拒否は試験で確かめている。

## 合格条件

- **R-1** — 別の席のトークンでも、server のトークンでも、その席の関所に入れない。接続してから少し遅れて要求を送る端末も、正しいトークンなら入れる。
- **R-2** — 会話の一覧・新しい会話・ログアウト・知らない操作が断られる。別の席の会話の読み取りが断られる。
- **R-3** — 自分の会話から生成された子は読めて、別の席の会話を名指した生成の知らせでは子にならない。繋ぎ直した後も、親をたどれる子だけが取り直される。
- **R-4** — 別の席の会話の承認の要求はその席の接続にだけ流れ、別の接続はその id で答えられない。
- **R-5** — 自分の会話を名指す `hooks/list` と、自分の作業フォルダーの `cwds` は通り、別の作業フォルダーは断られる。答えの項目が作業フォルダーの外なら TUI へ返らない。
- **R-6** — 自分の作業フォルダーの管理されていない hook の ON/OFF と、今の hash での信頼だけが書け、古い hash の信頼・管理された hook・ほかの keyPath・`filePath` を持つ書き込みは断られる。
- **R-7** — 設定の欄を持つ再開で、server に届く要求には `threadId` などの三つの欄だけが残る。履歴を差し替える欄を持つ再開は断られ、エラーに値が出ない。

## 確認方法

- **R-1** — `codex-remote` の `socket_auth_and_cross_seat_approval_ids_are_enforced`、`handshake_completes_when_the_request_arrives_after_the_connection`。
- **R-2** — `codex-remote` の `thread_methods_fail_closed_and_approvals_are_correlated_per_connection`。
- **R-3** — `codex-remote` の `only_native_spawn_on_owned_parent_grants_child_scope`、`authoritative_snapshot_reconstructs_offline_children_without_granting_foreign_ids`。
- **R-4** — `codex-remote` の `thread_methods_fail_closed_and_approvals_are_correlated_per_connection`、`socket_auth_and_cross_seat_approval_ids_are_enforced`。
- **R-5** — `codex-remote` の `hooks_list_accepts_own_thread_or_own_cwd_and_rejects_other_scopes`。固定版の CLI が `threadId` を無視して返した答えを断り、自席の `cwds` は通して別席の `cwds` は断ることは `native_shared_threads_gateway_phone_detach_cold_resume_and_real_tui`。
- **R-6** — `codex-remote` の `hooks_write_reaches_only_own_hooks_enabled_and_current_trust`、`hooks_write_is_checked_against_a_hooks_list_read_at_write_time`、`native_shared_threads_gateway_phone_detach_cold_resume_and_real_tui`。
- **R-7** — `codex-remote` の `attach_consumes_settings_and_null_clears_in_actual_upstream_message`、`attach_rejects_history_unknown_malformed_and_original_foreign_scope`、`attach_accepts_unrecognized_setting_values_by_type`、`attach_rejection_names_every_offending_field_without_values`、`native_shared_threads_gateway_phone_detach_cold_resume_and_real_tui`。

## 実現

- [crates/codex-remote/src/gateway.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/codex-remote/src/gateway.rs) — 関所（`Gateway`）、操作と知らせの振り分け（`Policy`）、子の取り直し、hook の書き込みの範囲、再開の欄の扱い（`attach_params`）、開いている接続の数（`open_connections`）
- [src-tauri/src/codex_app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_app_server.rs) — 共有の席の起動で関所を立てる（`start_shared`）
