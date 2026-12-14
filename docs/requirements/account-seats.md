# アカウントの席と繋ぎ直し

## 目的

同じアカウントが一つの部屋に二度居ないようにし、走っているセッションを画面の記憶が失われても見失わずに操作できるようにする。

## 要求

- **R-1 一つの部屋に一席** — 同じトピックでの同じアカウントの二重起動は拒む。台帳の鍵は（トピック, アカウント）の組であり、一つのアカウントが別々のトピックでそれぞれ席を持つことは認める。
- **R-2 台帳で一度に決める** — 判定は席の台帳（`RoomSeats`）が持ち、空きの確認と確保は一度のロックの中で行う。確保は、起動のための書き込みや spawn より前に行う。
- **R-3 稼働は PTY に問う** — 席が埋まっているかは、その席の PTY が動いているかで決める。終わったセッションの席は解放を呼ばなくても空く。
- **R-4 台帳は起動の記録** — 台帳は席ごとに、PTY の id・開始時刻・起動コマンド・作業ディレクトリ・トピックを持ち、起動中で PTY が未定の席も席として返す。値はアカウントからではなく起動の時の記録から返す。
- **R-5 画面は席を見て端末を作り直す** — 画面は台帳を読み、席を持つ（トピック, アカウント）の組に端末が無ければ、その PTY に繋ぎ直して出力・入力・終了を戻す。webview の再読み込みの後と、アプリが起こした MCP の開始・再起動の後に行う。同じ組に古い PTY の端末が残っていれば新しい PTY の端末へ置き換える。画面に無いアカウントの席は繋ぎ直さない。席を強制的に空ける経路は作らない。アプリの再起動の後には稼働中の席は残らない。
- **R-6 起動の途中の再読み込み** — PTY が未定の席には繋ぎ直さない。行の開始を押すと台帳を読み直し、起動が済んでいれば端末が戻る。拒否は読み直しの後に出す。
- **R-7 繋ぎ直しの告知** — 繋ぎ直した端末の 1 行目に、稼働中のセッションに接続したことと接続より前の出力は復元されないことを書き、同じ意味を状況行にも出す。過去の出力は取り戻さない。
- **R-8 置き場所はそのトピック** — 繋ぎ直した端末はその席のトピックの下に置く。画面に出ていないトピックの端末は隠したまま作り、そのトピックを開いたときに出る。
- **R-9 語は「起動中」のまま** — 繋ぎ直した席の行の状態の語は他の走っている席と同じであり、繋ぎ直しを表す別の語を当てない。

## 適用範囲

- 画面とアプリの間の席の台帳。繋ぎ直しの後の診断面の開閉は [診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) R-2、行の語は [アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) R-7 と [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)、再読み込みを越えない席の様子は [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) R-11 が持つ。

## 合格条件

- **R-1** — 同じトピックで同じアカウントの開始を二度押すと二度目が拒まれ、別のトピックでは起動する。
- **R-3** — CLI が自分で終わった後、同じアカウントを同じトピックで起動できる。
- **R-5** — セッションを走らせたまま webview を再読み込みすると、行が終了 ■ を出し、端末に入力が届く。
- **R-7** — 繋ぎ直した端末の 1 行目と状況行に「接続より前の出力は復元されません」と出る。
- **R-8** — 別のトピックで走っていた席の端末は、そのトピックを開くまで出ない。

## 確認方法

- **R-1** — `src-tauri` の `claude_requirements_tests::one_seat_per_topic_is_decided_before_anything_is_written_and_freed_by_the_terminals_end`。
- **R-2** — `src-tauri` の `session::seat_requirements_tests::launches_arriving_together_get_one_seat_and_a_starting_seat_is_listed`（同時の起動）、`claude_requirements_tests::one_seat_per_topic_is_decided_before_anything_is_written_and_freed_by_the_terminals_end`（書き込みより前）。
- **R-3** — `src-tauri` の `claude_requirements_tests::one_seat_per_topic_is_decided_before_anything_is_written_and_freed_by_the_terminals_end`。
- **R-4** — `src-tauri` の `claude_requirements_tests::one_seat_per_topic_is_decided_before_anything_is_written_and_freed_by_the_terminals_end`、`session::seat_requirements_tests::launches_arriving_together_get_one_seat_and_a_starting_seat_is_listed`（PTY が未定の席）。
- **R-5** — `tests/seat-requirements.browser.test.mjs`「account-seats R-5, R-7 and R-9: a screen opened over running seats connects to their terminals, output, input and end, says what is not restored, and calls the row what any running row is called」、`tests/seat-requirements.browser.test.mjs`「account-seats R-5: a seat the app started or restarted gets its terminal here, one left from the PTY before it is replaced, and the same one is left alone」。アプリの再起動の後に稼働中の席が残らないことは未（アプリの終了を通す操作で、CI では走らない）。
- **R-6** — `tests/seat-requirements.browser.test.mjs`「account-seats R-6: a seat still starting is not connected to; 開始 reads the seats again, connects to what is up by then, and only then refuses」。
- **R-7**・**R-9** — `tests/seat-requirements.browser.test.mjs`「account-seats R-5, R-7 and R-9: a screen opened over running seats connects to their terminals, output, input and end, says what is not restored, and calls the row what any running row is called」。
- **R-8** — `tests/seat-requirements.browser.test.mjs`「account-seats R-8: a terminal connected to again belongs to its seat's topic, hidden until that topic is opened」。

## 実現

- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 席の台帳（`RoomSeats`・`claim`・`seated_accounts`）
- [src/session-controller.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/session-controller.ts) — 台帳の読み直し（`refreshSeats`）、繋ぎ直し（`adoptSeats`）、告知
