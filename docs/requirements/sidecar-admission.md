# 起動とサイドカーの対応

## 目的

Codex の席では、CLI の中の子エージェントも同じ部屋の MCP の定義と環境を受け継ぐため、アカウントとトピックの名乗りだけでは親のサイドカーと子のサイドカーを見分けられない。アプリが起動したその起動の最初のサイドカーだけを席として部屋に入れ、子や前の起動のサイドカーが同じ席を名乗って部屋に入らないようにする。

## 要求

- **R-1 起動の id** — `Codex CLI` の起動ごとに起動の id（`PULLCEPT_LAUNCH_ID`、UUID）を新しく作り、`PULLCEPT_ROOM_ADMISSION=1` と一緒に部屋の MCP が受け継ぐ環境に置く（hook 方式では端末の環境、app-server 方式では server の環境）。`Claude Code` の起動には空の起動の id と `PULLCEPT_ROOM_ADMISSION=0` を置き、外の環境から受け継がせない。
- **R-2 サイドカーの instance** — サイドカーはプロセスごとにランダムな instance の id を作り、同じプロセスの再接続でも同じ id を使う。子へは受け継がない。
- **R-3 initialize の前に申告する** — 起動の id があるか `PULLCEPT_ROOM_ADMISSION` が `1` のサイドカーは、MCP の server を組み立てる前に、部屋のポートの `/room/sidecar-admission` へ、部屋と同じ Bearer の認証で起動の id・アカウント・トピック・instance を JSON で申告する。トークンは本文・引数・ログに載せない。
- **R-4 起動の途中を待つ** — 席がまだ起動の途中で、対応を付けられる状態になっていなければ、アプリは `425` で答え、サイドカーは 50 ms ごとに最長 3 秒まで申告をやり直す。`200` なら認められ、ほかの答え・通信の失敗・期限切れは認められない。待つ間に MCP の初期化はしない。
- **R-5 最初の instance だけ** — アプリは、申告の起動の id・アカウント・トピックが、その席の台帳の起動と合い、その起動が生きているときだけ、最初の instance を席に結び付ける。生きているとは、走っている席では起動の端末が生きていること、起動の途中の app-server 方式の席ではアプリが起動した app-server のプロセスが生きていることである。別の instance は拒み、同じ instance だけがもう一度認められ、再接続できる。起動の id を持たない台帳の席、admission を要しない起動の途中の席、席の無い申告も拒む。
- **R-6 認められないサイドカーは空** — 認められなかったサイドカー（未知・古い・不一致・終了した起動、通信の失敗）は、`instructions` を持たず、道具の一覧が空の MCP server になる。道具を呼ばれれば「部屋にいない」と理由を付けて `isError` で返し、部屋のソケットには繋がない。
- **R-7 ソケットでも確かめる** — 認められたサイドカーは、部屋の WebSocket の handshake で起動の id・instance・アカウント・トピックをヘッダで送る。アプリは、その instance が席に結び付いたものであり、起動が生きているときだけ接続を受け、違えば `403` で断る。接続中もフレームごとに確かめ直し、席の最新の接続でなくなれば切る。`hello` が名乗る部屋とアカウントは申告と同じでなければならない。admission を要する席を、起動の id を持たない接続が名乗っても席には入れない。
- **R-8 参加者の id** — 認められたサイドカーの参加者の id は、アプリが最初に結び付けたときに作り、同じ instance の再接続で引き継ぐ。名前やアカウントの全体での重複の拒否にはしない。
- **R-9 起動を越えて持ち越さない** — app-server 方式の席では、端末より前に MCP が準備されるため、起動の途中の対応を走っている席の台帳へ引き継ぐ。起動に失敗すれば捨てる。起動が終われば対応は捨て、次の起動へは引き継がない。
- **R-10 Codex だけ** — admission を要するのは `Codex CLI` の起動だけである。`Claude Code` の起動の途中と、アカウントを持たない外部の接続は、これまでどおり admission なしで部屋に入る。

## 適用範囲

- 種別 `Codex CLI` の席の部屋の MCP（app-server 方式・hook 方式とも）。アカウントとトピックの名乗りの突き合わせ（[他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md)）はこの前段であり、別に働く。
- 実際の子エージェントの起動で参加者が増えないことは、合成試験とは別に実機で確かめる。

## 合格条件

- **R-4** — 起動の途中に申告したサイドカーは、起動が整えば 3 秒以内に認められる。3 秒を過ぎれば認められない。
- **R-5**・**R-6** — 親のサイドカーは道具を持ち、同じ起動の子のサイドカーは道具の一覧が空になり部屋に繋がない。親が切れて繋ぎ直すと同じ instance として戻る。
- **R-5** — 古い起動の id、終わった起動、別のトピックやアカウントを名乗る申告は認められない。別のトピックやアカウントの席はそれぞれ自分の親を認める。
- **R-10** — `Claude Code` とアカウントを持たないサイドカーは、申告せずに道具を持つ。

## 確認方法

- **R-1** — `src-tauri` の `hook_launches_use_new_admission_ids_and_claude_clears_inherited_admission`、`app_server_seat_authenticates_records_its_thread_and_emits_rollout_stats_until_exit`。
- **R-2**・**R-5**・**R-6** — `sidecar/test/admission.test.mjs`「real MCP parent admitted before initialize, child empty, same sidecar reconnects」「stale/dead launches rejected and distinct topics/accounts admitted」。`mcp-config` の `first_instance_only_and_same_instance_reconnect`、`mismatch_and_dead_launch_do_not_claim_owner`、`separate_launches_topics_and_accounts_have_independent_owners`。
- **R-3**・**R-4** — `sidecar/test/admission.test.mjs`「pre-initialize admission waits only for registration and stops at its deadline」「unknown, stale, unauthorized and failed admissions do not wait or expose errors」「a hung pre-initialize HTTP request is bounded by the abort deadline」。
- **R-7** — `sidecar/test/admission.test.mjs`「real MCP parent admitted before initialize, child empty, same sidecar reconnects」（申告と WebSocket ヘッダ・`hello` の一致）。`src-tauri` の `admitted_sidecars_reconnect_with_the_same_participant_and_obsolete_sockets_close`。
- **R-8** — `src-tauri` の `admitted_sidecars_reconnect_with_the_same_participant_and_obsolete_sockets_close`。
- **R-9** — `mcp-config` の `app_server_owner_survives_starting_to_running_but_not_another_launch`。
- **R-10** — `sidecar/test/admission.test.mjs`「legacy Claude and no-account sidecars keep instructions/tools without admission」。`mcp-config` の `registration_window_is_guarded_only_for_codex`。

## 実現

- [crates/mcp-config/src/codex/admission.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/admission.rs) — 申告の読み方（`Claim`）、結び付けと再接続（`Admission`）、Codex だけの判定（`required_for`）
- [sidecar/src/admission.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/admission.mjs) — initialize の前の申告と待ち
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — instance の id、認められないときの空の server、ソケットのヘッダ
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動の id と環境、台帳（`RoomSeats` の `admit_sidecar`・`connect_sidecar`・`current_sidecar`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — `/room/sidecar-admission` の受け口と handshake の確かめ
