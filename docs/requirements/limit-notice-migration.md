# 利用上限の知らせの移行

## 目的

利用上限の知らせを、利用者が手で置いた外部の hook からアプリ本体へ移す。知らせる主体を一つにし、同じ停止が二通知らされたり、別名の自動通知の席が増えたりしないようにする。外部の hook は自動では変えず、人がレビューしてから明示に移す。

## 要求

- **R-1 本体の知らせの名乗り** — アプリの知らせは発言者 `Pullcept（自動通知）`（アカウントを持たない）、札の `role` は `app` で出し、本文の末尾に「（この通知への返信は不要。続きの作業があればそのまま進めてね）」を一度だけ付ける（既に付いていれば足さない）。アプリの発言と分かるのは名前ではなく構造の印（`from_app`）によるため、同じ名前を名乗る参加者はアプリの発言として扱われない（丸印は [会話の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/conversation-view.md) R-3）。
- **R-2 知らせの持ち主の印** — 新しい起動は、アプリの http 型 hook を実際に起動の `--settings` へ載せられるときだけ、子の環境に `PULLCEPT_LIMIT_NOTICE_OWNER=app-v1` を置く。利用者の自前の `--settings` を持つ行など、載せられない起動には置かない（値は空）。外部の hook はこの印で、アプリが知らせる起動かどうかを見分ける。
- **R-3 移行の wrapper** — `scripts/notify-stop-migration.ps1` は外部の hook の場所に置く wrapper の型である。働きは次のとおり。
  - `StopFailure` の `rate_limit` で、`PULLCEPT_LIMIT_NOTICE_OWNER` が `app-v1` かつ `PULLCEPT_CLAUDE_LAUNCH` があれば何もしない（本体が知らせる）。
  - 許可待ち（`Notification` の `permission_prompt`）は知らせない。
  - それ以外（印の無い旧い起動、一般の API エラー）は、退避した元の処理へ本文をそのまま渡す。
  - 旧い予約の `-Resume` の呼び出しは、task 名・登録の server 名・project の絶対 path の組が移行設定の抑止の一覧に完全に一致するものだけ何もせず、それ以外は元の処理へ渡す。
  - 自分の失敗で hook を失敗させない。
- **R-4 移行の installer** — `scripts/install-notify-stop-migration.ps1` は人が明示に実行するもので、アプリの起動では走らない。対象の hook を `-HookPath`、抑止の一覧の JSON を `-SuppressedResumeFile` で渡す（例 `.\scripts\install-notify-stop-migration.ps1 -HookPath '<hook の絶対 path>' -SuppressedResumeFile .\selected-resume-scopes.json -WhatIf`）。`-WhatIf` を付けると対象を確かめるだけで、外すと実行する。実行すると次の順で行う。
  1. 元の hook を同じフォルダの一意な名前（`<hook>.legacy-<時刻>-<guid>.ps1`）にバイト一致で退避し、ハッシュで確かめる。退避したファイルは以後変えない。
  2. 退避の写しから実行用の `.fallback.ps1` を作り、旧い予約の式（既知の一つの形）だけ、予約先を元の hook の path（つまり wrapper）に向ける。知らない予約の式なら元の hook を変えずに止まる。
  3. 退避先・実行用の path・抑止の一覧を `<hook>.pullcept.json` に保存する。抑止の一覧は人が渡す JSON 配列で、各項目は `task`・`server`（`pullcept-room-` で始まる）・`project` の三つを要し、欠ければ止まる。
  4. wrapper を元の hook の場所に置く。
  
  `<hook>.pullcept.json` が既にあれば、もう一度の移行は拒んで元の退避を保つ。settings.json やほかの hook は編集せず、予約された task を一括で消さない。戻すときは、表示された退避を元の hook の path へ戻し、確かめた後に `.pullcept.json` を除く。
- **R-5 移行の手順** — まず対応したアプリで、新しい親・子の知らせと解除予定が本体の発言で出ることを確かめる。続いて既存の hook をレビューし、抑止したい旧い予約の task 名・server 名・project の絶対 path の組だけを抑止の一覧に書く。別のトピックや過去の未移行の予約を一括で選ばない。抑止するのは、実機で本体の知らせを確かめた停止だけにする。旧い予約をアプリが引き継いで知らせる保証は無い。

## 適用範囲

- 利用者が独自に置いた、Claude Code の席の利用上限の外部 hook を持つ環境。持たない環境では R-1・R-2 だけが働く。
- 型を置くだけでは、走っている旧い起動と旧い hook の知らせは揃わない。新しい起動への切り替えと wrapper の適用の後に、別名の自動通知の席が増えず、親・子・解除予定・「（この通知への返信は不要。続きの作業があればそのまま進めてね）」が本体の発言に保たれることを実機で確かめる。合成試験は実機の確認の代わりにしない。

## 合格条件

- **R-1** — アプリの知らせの末尾に「（この通知への返信は不要。続きの作業があればそのまま進めてね）」が一つだけ付く。
- **R-2** — 利用者の自前の `--settings` を持つ起動には印が置かれない。
- **R-3** — 印のある起動の `rate_limit` は元の処理へ渡らず、一般の API エラーと印の無い起動は渡る。一覧に一致する `-Resume` だけが止まる。
- **R-4** — 退避がバイト一致で残り、二度目の実行は拒まれて退避が変わらない。

## 確認方法

- **R-1** — `mcp-config` の `parent_resume_notices_name_the_attempt_and_the_other_cause`（文面の側は「（この通知への返信は不要。続きの作業があればそのまま進めてね）」を持たない）。末尾に一度だけ付けることは `room-floor` の `all_app_notices_have_one_reply_unneeded_suffix`、`a_bracket_inside_the_notice_is_not_the_suffix`、同じ名前を名乗る参加者と分けることは `the_refusal_hands_a_post_back_as_the_app_s_own_when_it_was`。
- **R-2** — `mcp-config` の `owner_marker_requires_the_app_reporter_to_be_registered`。
- **R-3**・**R-4** — `sidecar/test/notice-migration.test.mjs`「migration backs up bytes, suppresses new owned limits and only exact legacy resume scopes」。
- **R-5** — 未（人が実機で行う移行の手順）。

## 実現

- [crates/room-floor/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/room-floor/src/lib.rs) — 発言者の名前と「（この通知への返信は不要。続きの作業があればそのまま進めてね）」（`APP_NOTICE_SPEAKER`・`app_notice_content`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — アプリの知らせの配送（`post_app_notice`）
- [crates/mcp-config/src/claude_notice.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/claude_notice.rs) — 持ち主の印（`owner`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 印を子の環境に置く
- [scripts/notify-stop-migration.ps1](https://github.com/Liplus-Project/pullcept/blob/main/scripts/notify-stop-migration.ps1)・[scripts/install-notify-stop-migration.ps1](https://github.com/Liplus-Project/pullcept/blob/main/scripts/install-notify-stop-migration.ps1) — wrapper の型と installer
