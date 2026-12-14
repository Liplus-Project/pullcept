# Codex の席へスマホから接続する

## 目的

Codex の席の会話を、公式の ChatGPT / Codex アプリからスマホで続けられるようにする。接続は人が選んだアカウントの席だけに働き、ペアリングの QR とコードは画面に一時的に出すだけで、どこにも残さない。接続できないときは理由を画面に出し、端末の利用は止めない。

## 要求

- **R-1 選ぶ** — 種別 `Codex CLI` のアカウントの窓の「起動」に「スマホから接続」のスイッチを置く。オンにすると「app-server 方式」もオンになり、app-server 方式をオフにするとこのスイッチもオフになる。保存されるのは種別が `Codex CLI` で app-server 方式のときだけである。既定はオフで、この項目を持たない旧い設定もオフとして読む。保存は次の起動から効き、他のアカウントや走っている席の起動の方式を変えない。
- **R-2 接続画面** — 走っている `Codex CLI` の席の `⋯` に「スマホから接続」が出て、接続画面を開く。スマホ接続を選ばずに起動した席では、画面は「この席ではリモート接続が有効ではありません。アカウント設定を確認し、席を起動し直してください。」と出す。画面は状態（接続は停止中・接続中…・接続済み・接続に失敗しました）と「接続を開始」「接続を停止」「ペアリングを更新」「閉じる」を持つ。「ペアリングを更新」は接続済みのときだけ押せる。状態は開いたときと、画面が見えている間 3 秒ごとに読む。共有の接続での表示と停止は [共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) R-8 が持つ。
- **R-3 ペアリング** — 「ペアリングを更新」は手入力コード付きのペアリングを始め、QR・手入力コード・有効期限を出す。答えのコードが空か 4096 文字を超える、有効期限が今より前か 1 時間より先（ミリ秒の値は秒に直して読む）なら出さずに「更新してください」と出す。QR はアプリに同梱した `qrcode` ライブラリで `https://chatgpt.com/codex/pair?pairing_code=…` の形から描き、外部の生成サービスへ送らない。手入力コードが無ければ「QR を使用してください」と出す。期限が切れたら消して、もう一度の更新を促す。
- **R-4 秘密を残さない** — QR とコードは保存せず、ログ・部屋のイベント・画面の遷移に載せない。画面を閉じる・隠れる（`visibilitychange`）・期限切れ・席の終了・接続の停止・状態が停止中か失敗になる・開始や停止を押す、のどれでも消す。閉じた後や世代が変わった後に届いたペアリングの答えは描かない。画面を閉じるだけでは、接続済みのスマホを失効させない。
- **R-5 接続の希望を CLI の設定に書かない** — 接続の開始と停止は `ephemeral: true` で送り、接続の希望を CLI 自身の設定へ保存させない。スマホの登録（enrollment）は CLI がその席の保存先（[共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) R-5）に持ち得る。
- **R-6 起動時の接続** — スマホ接続を選んだ席は起動の時に一度だけ接続を始める。人の操作（開始・停止）が、起動時の接続より先に受け付けられていれば起動時の接続はしない。起動時の接続が先に走り出していれば、人の操作がその後に走り、最後の状態を決める。起動時の接続の失敗は、状態が停止中のときに理由として出し、人が操作すれば消える。
- **R-7 失敗の伝え方** — CLI が接続の操作を知らなければ「この Codex CLI はリモート接続に対応していません。CLI を更新してください。」、認証に関わる拒否なら「ChatGPT アカウントでのログインが必要です。API キー認証では利用できません。」、それ以外の拒否なら許可・ネットワーク・CLI の対応を確かめるよう出す。CLI の返した文面は出さない。一つの操作は 30 秒で時間切れにする。どの失敗でも端末はそのまま使え、画面から再試行できる。
- **R-8 席の世代** — 接続画面の操作は、開いた時の席の世代（epoch）を伴う。状態の読み取りの外は世代の無い操作を受けず、世代が違えば「席が切り替わりました。接続画面を開き直してください。」と断る。席が終わっていれば「この席は終了しました。」と断り、操作の途中で席が終わったときの答えも捨てる。操作ごとに接続を張り直すので、時間切れの遅い答えが次の操作の答えにならない。
- **R-9 中継が「別の接続が使用中」と断るとき** — 中継が席の接続を HTTP 409 `{"detail":"Remote app server already online"}` で断っている間、状態が接続中か失敗なら、一般の失敗ではなく「別の接続が中継を使用中です」と出し、Codex デスクトップアプリなど同じ中継を使っていそうなものを閉じて少し待つよう促す。409 は相手を名指さないので、デスクトップアプリは例として挙げ、断定しない。
  - 理由は CLI の状態（`errored` / `connecting` だけで理由を持たない）からは読めないので、その席の app-server の標準エラーから読む。スマホ接続を選んだ席の app-server だけ、`RUST_LOG` に `codex_app_server_transport::transport::remote_control::websocket=warn` を足す。アカウントの環境変数か Pullcept 自身の環境の `RUST_LOG` があればそれを保って末尾に足し、既にこの target を書いていれば変えない。無ければ `error` に足す。
  - この target の「failed to connect to app-server remote control websocket」の警告のうち、最後のものが `409` と `Remote app server already online` を含むときだけ「使用中」とし、ほかの失敗の警告が来れば一般の表示に戻す。接続済み・停止中を読んだとき、または開始・停止を押したときに消す。席は再接続を続けるので、つながれば 3 秒ごとの読み取りで表示が接続済みに変わる。

## 適用範囲

- スマホ接続を選び、app-server 方式で起動した種別 `Codex CLI` の席。ChatGPT のログインとアカウント側の許可が要り、API キー認証は対象外である。
- ログインを共有できる席が一つの接続を共有する形、保存先、席の停止と再開は [共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md)、席から共有の server への関所は [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md) が持つ。
- R-9 の画面までの往復（実際の 409 を標準エラーから読んで出すこと）は、警告の行の形の照合とは別に実機で確かめる。

## 合格条件

- **R-1** — 旧いアカウントはオフで開き、オンにして保存すると app-server 方式とともに保存され、開き直しても残る。
- **R-3** — 期限の過ぎたペアリング・コードの無い答えは描かれない。
- **R-4** — 画面を閉じた後に届いたペアリングの答えが描かれない。期限切れ・画面が隠れる・席の終了で QR とコードが消える。
- **R-6** — 起動時の接続の前に受け付けた停止の後、起動時の接続は送られない。
- **R-7** — 未対応の CLI でも画面は再試行でき、エラーに CLI の返した文字列が出ない。
- **R-8** — 別の世代を名乗る操作と世代の無い開始は断られ、終わった席への操作の答えが返らない。
- **R-9** — 409 と `Remote app server already online` を含む警告だけが使用中と読まれ、利用者の `RUST_LOG` が残る。

## 確認方法

- **R-1** — `sidecar/test/frontend-lifecycle.test.mjs`「legacy accounts default remote off; opting in requires app-server and round-trips on save」。`mcp-config` の `other_account_kinds_and_remote_opt_in_are_preserved`。
- **R-2** — `tests/participant-details.browser.test.mjs`「participant details use actual index, styles and row controller without starting terminals」（走っている Codex 席のメニュー）。`tests/codex-remote.browser.test.mjs`「remote dialog presents controls and refreshes the visible connection state」。初回から 3 秒間隔で読むことは同ファイルの「codex-remote-control R-2: the state is read on opening and then every three seconds」。
- **R-3** — `mcp-config` の `pairing_is_validated_and_extra_private_fields_are_dropped`。`sidecar/test/codex-remote-ui.test.mjs`「relay screen renders locally and erases codes on expiry, hiding and seat exit」。
- **R-4** — `sidecar/test/codex-remote-ui.test.mjs`「relay screen discards a pending private reply after close」「relay screen renders locally and erases codes on expiry, hiding and seat exit」「late QR completion and seat generation mismatch cannot restore secrets」「expiry while QR rendering is pending prevents the late canvas restoring codes」。`sidecar/test/third-party-notices.test.mjs`「local QR's browser renderer and browser dependency carry notices」。
- **R-5** — `codex-remote` の `explicit_disable_received_before_startup_lock_suppresses_startup_enable`（`ephemeral: true`）。
- **R-6** — `codex-remote` の `explicit_disable_received_before_startup_lock_suppresses_startup_enable`、`explicit_disable_after_startup_begins_runs_last`。
- **R-7** — `mcp-config` の `responses_are_correlated_and_errors_cannot_echo_secrets`。`codex-remote` の `unsupported_enable_is_sanitized_and_control_connection_remains_retryable`。`sidecar/test/codex-remote-ui.test.mjs`「unsupported remote API leaves the screen usable for retry without codes」。
- **R-8** — `codex-remote` の `authenticated_socket_correlates_replies_and_does_not_answer_approvals`、`timeout_closes_its_socket_and_late_reply_cannot_satisfy_next_operation`、`stopped_seat_rejects_inflight_reply_and_new_epoch_has_no_authority`。
- **R-9** — `mcp-config` の `relay_warnings_are_added_without_dropping_the_persons_filter`、`only_the_relay_409_already_online_failure_reads_as_in_use`。`tests/codex-remote.browser.test.mjs`「relay in-use notice distinguishes connecting and failed states without naming the holder」。

## 実現

- [crates/mcp-config/src/codex/remote.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/remote.rs) — 接続の操作（`Action`）、ペアリングの検査（`pairing`）、答えの読み方と失敗の文面（`response`）、`RUST_LOG` と 409 の読み方
- [crates/codex-remote/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/codex-remote/src/lib.rs) — 接続の操作の送り方、起動時の接続と人の操作の順（`Control`）
- [src-tauri/src/codex_remote.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_remote.rs) — 画面への答え（`codex_remote_control`）、世代と席の終わりの照合
- [src-tauri/src/codex_app_server.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/codex_app_server.rs) — 標準エラーの見張り（`spawn`）
- [src/codex-remote.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/codex-remote.ts) — 接続画面、QR の描画と消去
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 「スマホから接続」のスイッチ
- [src/screen/participants.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/participants.ts) — `⋯` の「スマホから接続」
