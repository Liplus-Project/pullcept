# 参加者と状態の読み出し

## 目的

部屋の席が、同じトピックに今誰が繋がっていて、各 AI の席が何をしているかを、アプリが把握している範囲で読めるようにする。古い値を今の観測と取り違えないよう、値ごとの時刻を添える。

## 要求

- **R-1 名簿** — `status()` は呼んだ席と同じトピックの今の接続の名簿を返す。人も含み、各接続は `id`（接続）・`account_id`（未登録なら null）・`name`（宛先の呼び名）・`full_name`・`role` を持つ。同じ名前や同じアカウントの接続もまとめない。`role` は札と同じ決め方で、ソケットが `admin` や `mcp` のアカウントを名乗っても `unknown` になる。`room_connected: true` は名簿に載っていることだけを言い、仕事や応答できることは言わない。
- **R-2 一人の詳細** — `status({account_id})` は名簿からそのアカウントの接続を選ぶ。別のトピックや設定にあるだけの id はエラーにする。人の詳細は識別情報だけである。AI の席は `session.process_running`・`activity`・`limited` と、モデル・エフォート・利用量（5 時間と週の使用率とリセット時刻、コンテキスト）を返す。取れていない値は null か欠落で、待機や 0 で補わない。
- **R-3 時刻** — `retrieved_at` は読んだ時刻、モデル・エフォート・制限の `changed_at` は値が変わった時刻、`activity` の `reported_changed_at` は構造化された状態が変わった時刻、`source_at` は選んだ情報源の時刻（`source_time_kind` で変更・出力の到着・利用量の受信を区別）である。同じ値の再送は `changed_at` を進めない。利用量の `received_at` と `context_received_at` は受信の時刻をそのまま返す。取得と変更の時刻は Unix ミリ秒、利用量の受信とリセットは Unix 秒であり、単位は応答の `time_unit` に書く。
- **R-4 部分的な報告** — 制限だけの報告にある null は既存のモデルなどを消さない。モデルを含む完全な報告の null は更新として扱い、モデルが変わった後に古いエフォートを残さない。
- **R-5 動作の語** — `activity` の語は画面の動作の表示と同じ優先順（制限・停止、構造化された許可待ち・答え待ち・実行・編集・ツール・委任、繋がって待機、直近の出力、使用率による制限、接続断、出力後の静けさ）で決め、固定の安全な札だけを返す。画面だけが持つ宛先からの返事待ちは投影せず、`awaiting_reply_overlay: false` で示す。出力は PTY の到着時刻だけで測り、中身を読まず、静けさは 1 秒（`output_quiet_ms`）で決める。起動後に一度も出力が無い席は未取得とする。長い説明・コマンド・引数・パス・会話本文は返さない。
- **R-6 保持** — 状態はトピック・アカウント・PTY ごとに持ち、起動の前に古い状態を消し、終わった PTY と削除したトピックの状態を捨てる。読むときに今の PTY と合わない古い状態は使わない。起動中も、その起動に明示的に結びつけた PTY の報告だけを持つ。終わった席にはモデルや動作を返さないが、詳細では持っている利用量を元の受信時刻つきで返す。
- **R-7 読むだけ** — 読めるのは部屋の認証・起動の capability・接続と起動の世代の照合を通った今の席だけで、トピックは接続から決まる。読み出しは発言も通知も書かず、他の席へ入力も操作もしない。`my_usage`・`list_account_sessions`・`account_session_status` の互換は保つ。

## 適用範囲

- 部屋の道具を持つ、認証を通った今の席。
- 担当や進捗は引き続き本人に聞く。作業記録と判断待ちの読み出しは [作業記録と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/work-status.md) が扱う。

## 合格条件

- **R-1** — 同じアカウントの二つの接続が別々に返り、人の接続が `role: "admin"` で返る。`admin` を名乗ったソケットは `unknown` になる。
- **R-2** — 別のトピックに居るアカウントを指定するとエラーになる。報告の無い値が 0 ではなく null か欠落で返る。
- **R-3** — 同じモデルが再送されても `changed_at` が変わらない。
- **R-4** — 制限だけの報告の後もモデルが残り、モデルの変わった完全な報告の後には古いエフォートが残らない。
- **R-5** — 出力が 1 秒止まると静けさの語になり、出力が一度も無い席は未取得になる。応答にコマンドやパスや会話本文が無い。
- **R-6** — 再起動した席に前の起動のモデルや動作が返らない。止まった席の詳細に利用量が元の受信時刻で返る。
- **R-7** — 認証を通らない接続は読めず、読み出しの前後で部屋のログと他の席の端末が変わらない。

## 確認方法

- **R-1** — `mcp-config` の `connection_identity_and_topic_filter_are_not_names_or_config_accounts`。
- **R-2** — `mcp-config` の `connection_identity_and_topic_filter_are_not_names_or_config_accounts`、`usage_limits_and_stopped_details_keep_original_usage_clocks`。
- **R-3** — `mcp-config` の `freshness_replays_privacy_and_restart`。
- **R-4** — `mcp-config` の `full_model_snapshots_clear_unknown_effort_but_partial_nulls_preserve_clocks`。
- **R-5** — `mcp-config` の `structured_words_idle_output_disconnect_missing_and_limit_precedence`。
- **R-6** — `mcp-config` の `only_explicitly_bound_launch_is_observed_even_while_starting`、`freshness_replays_privacy_and_restart`、`usage_limits_and_stopped_details_keep_original_usage_clocks`。
- **R-7** — `mcp-config` の `authorization_and_join_precede_reads_without_calling_operations`。稼働アプリでの道具の確認は運用で行う。

## 実現

- [crates/mcp-config/src/room_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/room_status.rs) — 名簿と状態の射影
- [src-tauri/src/room_status.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room_status.rs) — 状態の保持と `room_status` フレームへの答え
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `status`
