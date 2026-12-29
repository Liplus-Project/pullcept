# 他の部屋の登録を起動しない

## 目的

作業ディレクトリを共有する席が、同じ `.mcp.json` に並ぶ他のアカウント・他のトピックのサイドカーまで起動しないようにする。起動されたサイドカーが登録された側の身元で部屋に入り、名簿に同じ参加者が二人現れることを防ぐ。

## 要求

- **R-1 名指して止める** — 起動の行の `--settings` に `disabledMcpjsonServers` を載せ、作業ディレクトリの `.mcp.json` に在る `pullcept-room` で始まる鍵のうち、この起動自身の一本を除く全部を名指す。同じアカウントの別のトピックのエントリもここに入る。止める登録が無ければ載せない。
- **R-2 起動の鍵では絞らない** — 止めるのは `disabledMcpjsonServers` だけである。`enabledMcpjsonServers` は承認の鍵であって起動の鍵ではなく、そこに自分の一本だけを挙げても他は止まらない。
- **R-3 出所はファイル** — 名指す一覧は `.mcp.json` の実物から読み、アカウントの一覧からは作らない。アプリから削除されたアカウントの登録や、別の経路で書かれた `pullcept-room` 接頭辞の登録も名指す。
- **R-4 書く前に読む** — 一覧は登録を書く前に読み、登録が書いた後に残すファイル（[部屋のサーバの登録](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-registration.md) R-5 の掃除と同じ判定を通したもの）について答える。JSON として読めない `.mcp.json` は、何も書かないうちに理由を示して起動を拒む。
- **R-5 止める登録があれば `--settings` を載せる** — キャラクターを宣言しないアカウントでも、止める登録があれば `--settings` を載せる。起動オプションが自前の `--settings` を持つアカウントは、キャラクターを宣言しているときに加えて止める登録があるときも、二つを並べずに起動を拒む。拒否の文面は、キャラクターのためか止める登録のためかを言い分ける。
- **R-6 走る行の表示にも載る** — アカウントの窓の走る行の表示にも同じ名指しが載る。表示は作業ディレクトリの欄が指すディレクトリを読み、そこに `.mcp.json` が読めなければ何も名指さない。
- **R-7 サイドカーが起動した者を確かめる** — サイドカーは、自分を起動した CLI のプロセスから受け継いだ `PULLCEPT_LAUNCHED_AS`（起動したアカウント）と `PULLCEPT_LAUNCHED_ROOM`（起動したトピック）を、自分のエントリの `PULLCEPT_ACCOUNT_ID` と `PULLCEPT_ROOM_ID` と比べる。アカウントが違うとき、アカウントを名指すエントリで部屋が違うとき、部屋に入らない。名指しを読んでから CLI がファイルを読むまでの間に別の起動が足したエントリも、これで閉じる。
- **R-8 アプリが起動していない CLI** — `PULLCEPT_LAUNCHED_AS` を持たない CLI（共有ディレクトリで手で起動した `claude` など）が起動したサイドカーは、アカウントを名指すエントリなら部屋に入らない。アカウントを名指さないエントリを、アカウントを持たない起動が読んだときは一致とみなし、アカウントを持たない接続として入る。
- **R-9 断ったサイドカー** — 断ったサイドカーは部屋のソケットを開かず、`instructions` を持たず、道具の一覧を空にする。終了はしない。理由を stderr に `room socket: not joining: …` として残す。部屋のアドレスを持たないサイドカーにはこの突き合わせをせず、アドレスが無いことを理由として言う。
- **R-10 名指しは残す** — 突き合わせがあっても R-1 の名指しは続ける。名指しは CLI が起動するサイドカーの数を減らし、突き合わせは名指しで閉じない分だけを閉じる。

## 適用範囲

- 種別 `Claude Code` と `CLI（汎用）` の席。種別 `Codex CLI` の席は起動の行に自分の一本だけを持ち、他の登録を名指さない。
- 一アカウント一席（[アカウントの席と繋ぎ直し](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-seats.md)）はアプリの中の制約であり、他のプロセスが同じ id で入る経路はこのページの R-7・R-8 が閉じる範囲だけを閉じる。

## 合格条件

- **R-1** — 共有ディレクトリで二つのアカウントを順に起動すると、後の起動の行に先の登録の名指しが載り、名簿に AI が一人ずつ出る。
- **R-3** — アプリに無いアカウントの `pullcept-room…` のエントリも名指される。
- **R-4** — 壊れた `.mcp.json` のディレクトリでは、起動が拒まれ、ファイルは変わらない。
- **R-5** — 他の登録が在るディレクトリで、自前の `--settings` を持つアカウントの起動が拒まれ、理由に作業ディレクトリを分ける道が出る。
- **R-7** — 別のアカウントの CLI が起動したサイドカー、同じアカウントの別のトピックとして起動した CLI が読んだエントリのサイドカーは、部屋に接続しない。
- **R-8** — `PULLCEPT_LAUNCHED_AS` を持たない CLI が起動したサイドカーは部屋に接続しない。
- **R-9** — 断ったサイドカーの stderr に `room socket: not joining:` が出る。

## 確認方法

- **R-1** — `mcp-config` の `a_sibling_registration_is_named_as_one_this_launch_does_not_start`、`one_line_starts_this_account_and_stops_the_others`、`a_directory_with_no_registrations_names_nothing`。
- **R-2** — 未。`enabledMcpjsonServers` が他を止めないことは CLI の挙動であり、実測でしか確かめられない。
- **R-3**・**R-4** — `mcp-config` の `the_siblings_are_read_from_the_file_as_the_registration_leaves_it`、`a_config_that_is_not_json_is_refused_before_anything_is_written`。
- **R-5** — `mcp-config` の `a_sibling_registration_puts_settings_on_a_line_with_no_character`、`settings_written_by_hand_is_visible_to_the_caller`。拒否の文面は `src-tauri` の `session::sibling_requirements_tests::a_launch_with_its_own_settings_is_refused_for_the_reason_that_needs_the_flag`。
- **R-6** — `src-tauri` の `session::sibling_requirements_tests::the_shown_line_names_the_siblings_of_the_directory_in_the_form`。
- **R-7**・**R-8**・**R-9** — `sidecar/test/round-trip.test.mjs`「a registration started by another account's CLI stays out of the room」「a registration started by a CLI the app did not launch stays out of the room」「a registration started by the same account in another topic stays out of the room」。道具と `instructions` を出さないことは、同じ断り方（`SEAT_REFUSAL`）を通る `sidecar/test/admission.test.mjs`「real MCP parent admitted before initialize, child empty, same sidecar reconnects」。
- **R-10** — `mcp-config` の `a_live_sibling_is_still_named_though_its_sidecar_would_refuse_the_launch`。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 名指す一覧（`other_room_servers`）、`--settings` への載せ方（`settings_launch_args`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動の前の読み取りと拒否、走る行の表示
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — 起動した者の突き合わせ（`SEAT_REFUSAL`）
