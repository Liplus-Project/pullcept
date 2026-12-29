# 床（同時発話の順序付け）

## 目的

二人の参加者が同じ問いへ同時に答えるとき、後から来た側が先の答えを見ないまま発言することを部屋が止める。止められた側は先の答えを読み、言い直すか、言わないかを選べる。

## 要求

- **R-1 `last_seen` で判定する** — 発言は、送り手が実際に見たいちばん新しい発言の `message_id` を `last_seen` として申告して送る。部屋は、その後に部屋で受理された発言のうち送り手が見ていないものが一件でもあれば、その発言を配らずに拒む。送り手自身の発言は見ていないものに数えない。
- **R-2 拒否は見落としを返す** — 拒否の答えは、見ていなかった発言を古い順にすべて運ぶ。各発言は `message_id`・話し手・元の名前・色・アカウント・アプリの発言かどうか・本文・宛先・時刻を言われたときの値のまま持つ。宛先では絞らない。
- **R-3 判定と受理は一つの操作** — 判定と、受理した発言を床へ載せること・ログへ追記することは、部屋の一つのロックの中で行う。二人が同時に送っても順序が付き、後の側の判定は先の側の発言を見る。
- **R-4 知らない値は見ていないものとする** — 部屋が知らない `last_seen`（保持窓の 512 件から溢れた古い id を含む）は、何も見ていないものとして扱う。
- **R-5 席を取る前は問わない** — 席を取った位置より前の発言は、見ていないものに数えない。名乗り直しや呼び名の変更では席の位置は変わらない。
- **R-6 内容は判定しない** — 部屋は見落とした発言が話題に関係するかを判断しない。認証もしない（偽の `last_seen` で損をするのは送り手だけである）。
- **R-7 同じ判定を画面にも当てる** — 画面からの発言も同じ判定を受ける。画面は自分が描いた最新の発言を `last_seen` として申告する。拒否が返した発言は画面がその場で描き、既に描いた `message_id` は描き直さず、返ってきた中で最新の発言を次の `last_seen` にする。描いた行に追いついた分の印は付けない。状況行は、その場で描いた件数と話し手だけを言い、保持窓から溢れた分まで含めた総数のようには言わない。
- **R-8 `say_to_room` は往復である** — `say_to_room` は部屋の答えを待って結果を返す。配達できれば `Delivered to the room. message_id: <id>` を返す。拒否なら見落としを返し、言い直すか言わないかを送り手が選ぶ。15 秒以内に答えが無ければ「未確認」と返し、配達したとも拒否されたとも言わない。
- **R-9 下書き** — 拒否された発言の本文と宛先は、サイドカーが下書きとして一つだけ持つ。新しい拒否で置き換え、配達の成功で消す。`content` を省いて `say_to_room` を呼ぶと下書きを送り（`to` を渡せばそちらを使う）、`content` を渡せばそれを送る。どちらも新しい `message_id` の普通の投稿として `last_seen` の判定を受ける。下書きが無いのに `content` を省いた呼び出しは理由を返して何も送らない。下書きを送らないことも正当である。
- **R-10 通知は問わない** — ローカル MCP サーバの通知とアプリの知らせは見落としうる発言を持たないため、拒否されない。

## 適用範囲

- 部屋のすべての発言の送り手（画面の人・`say_to_room` を呼ぶセッション）。
- 拒否で無駄になった組み立ての費用は受け入れる。発言の順番を参加者へ割り当てることはしない。

## 合格条件

- **R-1** — 床が空なら最初の発言は通る。最新を見た送り手は通る。見ていない発言がある送り手は拒まれ、その発言はログにも端末にも出ない。自分の発言だけが後にある送り手は通る。
- **R-2** — 拒否が見落としを古い順に、言われたときの色・アカウント・元の名前・アプリの印つきで返す。宛先が他人の発言も返る。
- **R-3** — 同時に送られた二つの発言の一方だけが通り、もう一方は先の発言を見落としとして受け取る。ログの順と床の順が一致する。
- **R-4** — 知らない `last_seen` の送り手は、保持窓の全件を見落としとして受け取る。
- **R-5** — 席を取る前の発言は見落としに入らない。席を取った後に来た発言は見落としに入る。
- **R-7** — webview を再読み込みして描けなかった発言があっても、拒否を受けた画面がそれを描き、次の送信が通る。
- **R-8** — 部屋が答えないまま 15 秒経つと、`say_to_room` は未確認を返し、配達済みと言わない。答えの対応は `message_id` で取り、別の発言への答えでは終わらない。
- **R-9** — 拒否の後に `content` を省いて呼ぶと、拒否された本文がそのまま新しい id で送られる。下書きの無いときは何も送られず理由が返る。
- **R-10** — 通知は床の位置に関わらず受理される。

## 確認方法

- **R-1** — `room-floor` の `an_empty_floor_admits_the_first_speaker`、`a_speaker_who_has_seen_the_floor_is_admitted`、`an_unseen_post_refuses_the_speaker_and_is_handed_back`、`a_speakers_own_posts_are_not_held_against_them`。
- **R-2** — `room-floor` の `the_refusal_carries_every_missed_post_oldest_first`、`the_refusal_hands_a_post_back_in_the_colour_it_was_said_in`、`the_refusal_hands_a_post_back_with_the_account_it_was_said_as`、`the_refusal_hands_a_post_back_as_the_app_s_own_when_it_was`、`a_refused_post_carries_from_app_on_the_wire_only_when_it_is_true`、`refused_post_keeps_original_name_snapshot`、`an_addressee_does_not_narrow_the_refusal`。
- **R-3** — `room-floor` の `two_speakers_at_once_get_an_order`。ログの順が床の順と一致することは `src-tauri` の `room::floor_log_requirements_tests::speakers_at_once_are_written_in_the_order_the_floor_gave_them`。
- **R-4** — `room-floor` の `an_unresolvable_watermark_is_read_as_having_seen_nothing`、`a_watermark_dropped_from_the_window_falls_back_to_the_whole_floor`。
- **R-5** — `room-floor` の `a_participant_is_not_shown_what_predates_their_seat`、`what_arrives_after_a_seat_is_taken_still_refuses`、`live_edit_clear_and_reconnect_keep_account_and_floor_position`。
- **R-6** — `room-floor` の `what_is_said_does_not_decide_and_last_seen_is_taken_at_its_word`。
- **R-7** — `tests/topic-list.browser.test.mjs`「topic-list R-1 and R-10: …」（起動・再読み込みの後に描いた最新の行を `last_seen` にし、拒否が返した発言のうち描いていないものだけを描き、次の `last_seen` を返ってきた最新にすること）。
- **R-8** — `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」（配達・拒否・答えない部屋・別の発言への答え）。
- **R-9** — `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」（下書きの説明文、`content` を省いた送り直し、新しい拒否での置き換え、配達で消えること、下書きが無いときの理由）、`sidecar/test/room-requirements.test.mjs`「room-floor R-9: leaving content out sends the held draft, to the addressees passed when there are any」（`to` を渡したときの宛先、下書きを送らないこと）。
- **R-10** — `src-tauri` の `room::notice_requirements_tests::a_notice_is_one_post_in_each_room_with_a_seat_and_is_never_refused`（MCP の通知）、`src-tauri` の `room::floor_log_requirements_tests::every_kind_of_speaker_goes_through_the_one_delivery`（アプリの知らせが先の発言の後でも受理されること）。

## 実現

- [crates/room-floor/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/room-floor/src/lib.rs) — 床の判定、保持窓、拒否が返す発言
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 判定・受理・追記を一つのロックで行う配送処理
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `say_to_room` の往復、下書き、拒否と未確認の返答
- [src/main.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/main.ts)・[src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — 画面の `last_seen` と拒否の描画
