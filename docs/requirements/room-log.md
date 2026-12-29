# 部屋のログ

## 目的

部屋で実際に言われたことを、トピックごとに追記のみで残し、後から引用し、開き直して続きを話せるようにする。

## 要求

- **R-1 トピックごとの SQLite ファイル** — ログはトピックごとに一つの SQLite ファイルに、一発言一行（表 `posts` の一行）で追記する。置き場は `logs/main/` の下で、トピックの索引 `index.json`、各トピックの `{トピックの id}.sqlite`、トピックに属する添付・印・作業記録を同じディレクトリの下に持つ。`main` は固定の名であり、トピックごとに変えない。JSONL へは書かない（#687）。
- **R-2 一行の欄** — 一行は `message_id`・`speaker`・`content`・`ts` と、あるときだけの `to`（名前の並び）・`account`（話し手が名乗ったアカウントの id）・`from_app`（アプリ自身の発言のときだけ真）・`full_name`（元の名前）・`role`（配送時の発信元）を、それぞれ一つの列として持つ。無い欄は NULL（`from_app` は偽）とし、`to` は名前の並びの JSON を入れる。読み出しは発言を追記した順（床の順）で返す。色（`hue`）と見る側の属性（`own`）は書かない。
- **R-3 古い行も読める** — R-11 で取り込む `.jsonl` のうち、欄が増える前に書かれた行は、欄の無い行として読む。宛先が一つの名前の文字列で書かれた行は、一つの名前の並びとして読む。`role` の無い行の発信元は不明のままとし、今の名前やアカウントから補わない。
- **R-4 床と同じ順で書く** — 発言の追記は、床の判定と同じロックの中で、判定した部屋のトピックのファイルへ一つのトランザクションで行う。索引の書き込みはロックの外で行い、発言を待たせない。
- **R-5 追記の失敗で発言は失われない** — 追記に失敗しても配送と `say_to_room` の結果は変えず、失敗を画面の状況行に出す。
- **R-6 ファイルが実体、索引は注釈** — 索引に無いトピックのファイル（`.sqlite`）は読み出しのときに拾って項目を建てる。添付・印・退避した `.jsonl` などの下位フォルダはトピックとして拾わない。索引へ書くのは、最初の発言、セッション id の記録、名前の変更だけである。
- **R-7 壊れた行は飛ばす** — 読めない行（取り込んだ `.jsonl` の解析できなかった行、宛先が名前の並びとして読めない行）は飛ばし、読み全体を失敗させない。飛ばした件数はそのトピックを読むたびに画面の状況行に出す。
- **R-8 捨てない** — ログにはローテーションも上限も持たせない。トピックを削除したときだけ消える（[トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md) R-9）。
- **R-9 画面への読み出しはトピックを名指す** — 画面がトピックの発言を読み戻すときは、読むトピックを名指す。名指さずに全トピックを読むのは、語句で探すとき（[トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md) R-16）だけである。
- **R-10 トピックの前の一本のログを一つのトピックにする** — 索引を読むたびに、トピックが無かった頃の一本のログ `logs/main.jsonl` が在れば、`logs/main/` の下へ新しい id の `.jsonl` として移してから読む。写さずに移し、行は落とさない。移したファイルは R-11 のとおり取り込まれ、R-6 のとおり拾われて一つのトピックになる。移せなければ写してから元を消し、どちらかに失敗すれば索引の読み出しを失敗にする。
- **R-11 以前の `.jsonl` を取り込んで退避する** — #687 より前に書かれたトピックの `{トピックの id}.jsonl` は、そのトピックに最初に触れたとき（索引の読み出し・追記・読み出しのどれか。起動時の一覧の読み出しで全部が取り込まれる）に、同じトピックの SQLite ファイルへ、ファイルの行の順で取り込む。取り込みはトピックへのどの書き込みよりも先に行い、後から追記した発言が古い発言より前に並ぶことは無い。行と「取り込み済み」の印は一つのトランザクションで書き、印が在れば二度は取り込まない。取り込んだ `.jsonl` は消さず、中身を変えずに `logs/main/jsonl-archive/` の下へ移す（#115「移す、捨てない」）。同じ名前が既に在れば番号を付けて並べ、上書きしない。取り込みか退避に失敗すれば、索引の読み出し・そのトピックへの追記・読み出しを失敗にする。
- **R-12 トピックの削除で消えるもの** — トピックを削除すると、その SQLite ファイルと SQLite が横に置くファイル（`-wal`・`-shm`・`-journal`）、まだ取り込んでいない `.jsonl`、退避した `.jsonl` を消す。まだ取り込んでいない `.jsonl` を SQLite ファイルより先に消す（残せば次の読み出しで取り込まれ、トピックが戻る）。
- **R-13 読み出しは最初の追記を妨げない** — トピックの最初の発言は、そのトピックが同時に読まれていても記録する。読み出しは SQLite ファイルの用意（WAL への切り替えと表の作成）をせず、表がまだ無いファイルは発言の無いトピックとして読む。追記は、用意と書き込みを合わせて 5 秒まで、ほかの接続が空けるのを待つ。超えれば R-5 の失敗とする（#762）。
- **R-14 追記は丸ごと残るか、無いか** — SQLite は WAL で開き、コミットごとにはディスクへ同期しない（`synchronous = NORMAL`）。画面の読み出しは追記を止めず、追記は同期を待たない。途中で終わった追記が、千切れた行を残すことは無い。

## 適用範囲

- このアプリの部屋で言われたすべての発言（画面・セッション・通知・アプリの知らせ）。
- ログは git に載らず他所に写しも無い。
- 電源断では、最後のいくつかの発言を失いうる（R-14）。
- 読み戻した行を選んで入力欄へ引用する操作は持たない。

## 合格条件

- **R-1** — 二つのトピックで話すと、それぞれの `.sqlite` に自分の発言だけが並ぶ。
- **R-2** — アカウントを名乗った席の行に `account` があり、名乗らない接続の行には無い。アプリの知らせの行だけに `from_app: true` がある。
- **R-3** — 欄の無い古い行・宛先が文字列の古い行を含むファイルが、失敗せずに読める。
- **R-4** — 床が順序を付けた二つの発言は、同じ順でファイルに並ぶ。
- **R-5** — ログのディレクトリへ書けない状態で送った発言は部屋に届き、状況行に追記の失敗が出る。
- **R-6** — 索引に無いトピックのファイル（`.sqlite`、または取り込み前の `.jsonl`）を置くと、次の読み出しで一覧に現れる。起動して何も話さずに閉じても、索引に空の項目が増えない。
- **R-7** — 末尾が千切れたファイルは、千切れた行だけを飛ばして読め、件数が出る。
- **R-10** — 先に `logs/main.jsonl` を置いて起動すると、元のファイルが消え、同じ行を持つトピックが一覧に一つ現れる。
- **R-11** — `.jsonl` だけを持つトピックの在る `logs/main/` で起動すると、各トピックの `.sqlite` ができて同じ順の発言が読め、元の `.jsonl` は `jsonl-archive/` の下に同じ中身で在る。取り込みの後に印だけ残して `.jsonl` が戻っても、発言は二重にならない。`.jsonl` を持つトピックへ先に追記しても、追記した発言は古い発言の後に並ぶ。
- **R-12** — 取り込み済みのトピック、まだ取り込んでいないトピックのどちらを削除しても、`logs/main/` に `.sqlite`・`.jsonl`・退避した `.jsonl` が残らず、次の読み出しでトピックが戻らない。
- **R-13** — 読み出しを繰り返している間に新しいトピックへ続けて発言しても、すべての発言が順に残り、最初の発言だけが「最初」と答えられる。ファイルが空かないままなら、追記は 5 秒ほどで失敗を返す。
- **R-14** — 書いている途中でプロセスが落ちても、ファイルは読め、その発言は丸ごと在るか、無いかのどちらかである。

## 確認方法

- **R-1** — `topic-index` の `a_post_reads_back_as_it_was_appended`（`.sqlite` へ書き、JSONL を書かないこと）。二つのトピックで話すと各トピックのファイルに自分の発言だけが並ぶことは `src-tauri` の `room::floor_log_requirements_tests::opening_another_topic_leaves_the_first_room_as_it_was`。
- **R-2** — `topic-index` の `a_post_reads_back_as_it_was_appended`、`the_account_is_read_back_when_written_and_absent_when_not`、`the_app_s_own_post_is_read_back_as_the_app_s`。
- **R-3** — `topic-index` の `a_single_addressee_written_before_the_list_reads_as_a_list_of_one`。
- **R-4** — `src-tauri` の `room::floor_log_requirements_tests::speakers_at_once_are_written_in_the_order_the_floor_gave_them`（同時に送った発言のファイルの順が床の順と一致し、拒まれた発言は書かれないこと）。索引の書き込みがロックの外であることは未（観測できる差が無く、コードの読みでしか確かめられない）。
- **R-5** — `src-tauri` の `room::floor_log_requirements_tests::a_post_the_log_cannot_take_is_still_delivered_and_the_failure_is_shown`（トピックのファイルに書けない状態で配達され、状況行へのイベントが出ること）。
- **R-6** — `topic-index` の `adopts_a_topic_file_the_index_does_not_name`、`attachments_are_not_adopted_as_topics`、`deleting_a_topic_takes_its_mailboxes_and_only_its_own`（印のフォルダを拾わないこと）。
- **R-7** — `topic-index` の `a_torn_line_is_skipped_and_counted_rather_than_failing_the_read`。
- **R-8** — `topic-index` の `a_long_topic_keeps_every_post_in_one_file`（床の保持窓より多い発言が一つのファイルにすべて残ること）。
- **R-9** — 未（画面が読むトピックを名指すことは `room_topic_log` の引数の形であり、テストで確かめる振る舞いが無い）。
- **R-10** — `src-tauri` の `room_log::requirements_tests::the_log_from_before_topics_becomes_one_topic_with_every_line`。写しへの退避（移せないとき）は未（同じボリュームの中では起こせない）。
- **R-11** — `topic-index` の `an_old_jsonl_is_carried_in_and_set_aside_unchanged`、`a_jsonl_left_after_its_rows_went_in_is_only_set_aside`、`an_append_to_a_topic_with_an_old_jsonl_comes_after_its_posts`。実際の記録の取り込みは CI では未（利用者の記録を持ち込めない）。実機では 2026-12-08 に、2528 行の `.jsonl` が全行取り込まれ、元のファイルが退避されたことを確かめた（[#687](https://github.com/Liplus-Project/pullcept/issues/687)）。
- **R-12** — `topic-index` の `deleting_takes_the_sqlite_file_and_every_old_jsonl`。
- **R-13** — `topic-index` の `the_first_posts_of_a_topic_go_in_while_it_is_read`、`a_post_waits_for_what_is_in_the_way_of_the_switch`、`a_post_that_cannot_be_written_in_time_is_answered_as_a_failure`、`reading_a_file_with_no_tables_yet_prepares_nothing`。
- **R-14** — 未（書いている途中でプロセスや電源が落ちることを CI で起こさない）。読んでいる間も追記が入ることは R-13 のテスト。

## 実現

- [crates/topic-index/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/topic-index/src/lib.rs) — 索引、SQLite への追記と読み出し（`append` / `read_posts`）、`.jsonl` の取り込みと退避（`import_legacy`）、照合、削除
- [src-tauri/src/room_log.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room_log.rs) — 置き場、追記と読み出しの入口（`append` / `topic_posts` / `room_topic_log`）、`logs/main.jsonl` の移し入れ（`migrate_legacy`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 床の判定と同じロックの中での追記
