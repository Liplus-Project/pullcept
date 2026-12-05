# 部屋のログ

## 目的

部屋で実際に言われたことを、トピックごとに追記のみで残し、後から引用し、開き直して続きを話せるようにする。

## 要求

- **R-1 トピックごとの追記ファイル** — ログはトピックごとに一つの `.jsonl` に、一行一発言で追記する。置き場は `logs/main/` の下で、トピックの索引 `index.json`、各トピックの `{トピックの id}.jsonl`、トピックに属する添付・印・作業記録を同じディレクトリの下に持つ。
- **R-2 一行の欄** — 一行は `message_id`・`speaker`・`content`・`ts` と、あるときだけの `to`（名前の並び）・`account`（話し手が名乗ったアカウントの id）・`from_app`（アプリ自身の発言のときだけ `true`）・`full_name`（元の名前）・`role`（配送時の発信元）を持つ。無い欄は鍵ごと書かない。色（`hue`）と見る側の属性（`own`）は書かない。
- **R-3 古い行も読める** — 欄が増える前に書かれた行は、欄の無い行として読む。宛先が一つの名前の文字列で書かれた行は、一つの名前の並びとして読む。`role` の無い行の発信元は不明のままとし、今の名前やアカウントから補わない。読むためにファイルを書き換えない。
- **R-4 床と同じ順で書く** — 発言の追記は、床の判定と同じロックの中で、判定した部屋のトピックのファイルへ行う。索引の書き込みはロックの外で行い、発言を待たせない。
- **R-5 追記の失敗で発言は失われない** — 追記に失敗しても配送と `say_to_room` の結果は変えず、失敗を画面の状況行に出す。
- **R-6 ファイルが実体、索引は注釈** — 索引に無い `.jsonl` は読み出しのときに拾って項目を建てる。添付・印などの下位フォルダはトピックとして拾わない。索引へ書くのは、最初の発言、セッション id の記録、名前の変更だけである。
- **R-7 壊れた行は飛ばす** — 読めない行は飛ばし、読み全体を失敗させない。飛ばした件数は画面の状況行に出す。
- **R-8 捨てない** — ログにはローテーションも上限も持たせない。トピックを削除したときだけ消える（[トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md) R-9）。
- **R-9 画面への読み出しはトピックを名指す** — 画面がログを読むときは、読むトピックを名指す。
- **R-10 トピックの前の一本のログを一つのトピックにする** — 索引を読むたびに、トピックが無かった頃の一本のログ `logs/main.jsonl` が在れば、`logs/main/` の下へ新しい id の `.jsonl` として移してから読む。写さずに移し、行は落とさない。移したファイルは R-6 のとおり拾われて一つのトピックになる。移せなければ写してから元を消し、どちらかに失敗すれば索引の読み出しを失敗にする。

## 適用範囲

- このアプリの部屋で言われたすべての発言（画面・セッション・通知・アプリの知らせ）。
- ログは git に載らず他所に写しも無い。
- 読み戻した行を選んで入力欄へ引用する操作は持たない。

## 合格条件

- **R-1** — 二つのトピックで話すと、それぞれの `.jsonl` に自分の発言だけが並ぶ。
- **R-2** — アカウントを名乗った席の行に `account` があり、名乗らない接続の行には無い。アプリの知らせの行だけに `from_app: true` がある。
- **R-3** — 欄の無い古い行・宛先が文字列の古い行を含むファイルが、失敗せずに読める。
- **R-4** — 床が順序を付けた二つの発言は、同じ順でファイルに並ぶ。
- **R-5** — ログのディレクトリへ書けない状態で送った発言は部屋に届き、状況行に追記の失敗が出る。
- **R-6** — 索引に無い `.jsonl` を置くと、次の読み出しで一覧に現れる。起動して何も話さずに閉じても、索引に空の項目が増えない。
- **R-7** — 末尾が千切れたファイルは、千切れた行だけを飛ばして読め、件数が出る。
- **R-10** — 先に `logs/main.jsonl` を置いて起動すると、元のファイルが消え、同じ行を持つトピックが一覧に一つ現れる。

## 確認方法

- **R-1** — 未。
- **R-2** — `topic-index` の `the_account_is_read_back_when_written_and_absent_when_not`、`the_app_s_own_post_is_read_back_as_the_app_s`。
- **R-3** — `topic-index` の `a_single_addressee_written_before_the_list_reads_as_a_list_of_one`。
- **R-4** — 未。
- **R-5** — 未。
- **R-6** — `topic-index` の `adopts_a_topic_file_the_index_does_not_name`、`attachments_are_not_adopted_as_topics`、`deleting_a_topic_takes_its_mailboxes_and_only_its_own`（印のフォルダを拾わないこと）。
- **R-7** — `topic-index` の `a_torn_line_is_skipped_and_counted_rather_than_failing_the_read`。
- **R-8** — 未。
- **R-9** — 未。
- **R-10** — 未。

## 実現

- [crates/topic-index/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/topic-index/src/lib.rs) — 索引、行の読み方、照合、削除
- [src-tauri/src/room_log.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room_log.rs) — 置き場、追記、画面への読み出し（`room_topic_log`）、`logs/main.jsonl` の移し入れ（`migrate_legacy`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 床の判定と同じロックの中での追記
