# 添付

## 目的

画面の人が発言にファイルや画像を添えたとき、端末へ文字で届く部屋の中でも、各セッションがその中身を開けるようにする。画面は添付を絵と札で見せ、部屋の外のファイルは見せない。

## 要求

- **R-1 パスで届く** — アプリは添付をトピックの添付フォルダへ写し、発言の本文の末尾に、空行・`添付:` の行・保存した絶対パスを一行に一つずつ書いて送る。本文の無い発言は `添付:` からの塊だけになる。札とサイドカーの作法は変えず、本文は画面・ログ・端末で同じ文字である。
- **R-2 保存先と名前** — 保存先は部屋のログのディレクトリの `attachments/{トピックの id}/{名前}` である。名前は届いたときの名前から、端末へ同じ文字で届かないもの（Windows が名前に許さない文字と制御文字、`@` と `＠`）を `_` に替え、末尾の `.` と空白を落とし、装置名には頭に `_` を付け、拡張子を残して 80 文字で切る。何も残らなければ `file` とする。トピックに同じ名前があれば `名前 (2).拡張子` のように番号を付け、既存のファイルを上書きしない。
- **R-3 送るときに保存する** — 保存は送る直前に行い、すべて保存できてから部屋へ渡す。保存に失敗したら送らず、本文と添付を入力欄に戻す。床に拒まれた発言の添付は、保存した先を覚えて戻り、同じトピックへ送り直すときは二度保存しない。別のトピックへ送り直すときは、そのトピックの下へ保存し直す。ドロップしたファイルは元のパスを書かず、写しを取る。
- **R-4 寿命** — 添付はトピックが在る間残り、トピックを削除すると一緒に消える。古い順に捨てることはしない。
- **R-5 画面の見せ方** — 画面は、段のパスがすべてこの部屋の添付フォルダを指す `添付:` の段だけを、画像は縮小した絵、それ以外は名前と種類の札に読み替える。それ以外のパスを含む段は本文の文字のまま出す。読み替えは画面だけで、本文・ログ・端末の文字は変えない。
- **R-6 画面が読めるのは添付フォルダの中だけ** — 画面がファイルを読む口はアプリのコマンド一つであり、パスと添付フォルダを実体へ解決（シンボリックリンク・ジャンクション・`..` をたどる）した先が、添付フォルダのトピックの一段下のファイルであるときだけ中身を返す。32 MiB を超えるファイルは絵にせず札で出す。拒んだときは何も言わず札で出す。

## 適用範囲

- 画面の入力欄からの発言（ボタンで選ぶ・貼り付ける・ドロップする）。セッションの `say_to_room` は添付を持たない。
- 作業ディレクトリの外にある添付を、CLI が許可の確認なしで読めるかは未検証である（`--dangerously-skip-permissions` を持たない席・Claude Code 以外の CLI）。

## 合格条件

- **R-1** — 添付付きで送った発言のログの行と端末へ打たれた文字が、本文の後に `添付:` と保存先の絶対パスを持ち、両者が一致する。
- **R-2** — `a<b>:c.txt` は `a_b__c.txt` の形で、`memo @Lin.txt` は `@` を含まない名前で保存される。同じ名前の画像を二枚送ると `image.png` と `image (2).png` が残る。二つの保存が同時に走っても上書きは起きない。
- **R-3** — 保存に失敗した発言は部屋に出ず、入力欄に本文と添付が残る。拒否から送り直した発言で、同じファイルが二つできない。
  - 失敗時: 起動直後のまだ索引に無いトピックで保存した添付を送らずに終えると、どのトピックの削除にも拾われずに残る（受容した制約）。床に拒まれた後に送らずに終えた添付は、保存したファイルだけがトピックの下に残り、トピックの削除で消える。
- **R-4** — トピックを削除すると、そのトピックの添付フォルダだけが消え、他のトピックの添付は残る。
- **R-5** — 添付フォルダを指す段は絵と札で出て、パスは画面に出ない。フォルダの外のパスを含む段は文字のまま出る。
- **R-6** — 添付フォルダの外のパス、トピックより深いパス、外を指すジャンクションやシンボリックリンクを渡すと、中身は返らない。

## 確認方法

- **R-1** — `tests/composer-send.browser.test.mjs`「room-attachments R-1 and R-3: …」（本文・空行・`添付:`・パスの並び、本文の無い発言は塊だけ）。画面・ログ・端末で同じ文字であることは配送の一本の経路（[部屋の配送](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-delivery.md) R-1）による。
- **R-2** — `topic-index` の `an_attachment_name_keeps_what_reads_and_drops_what_would_break_the_path`、`a_long_attachment_name_is_cut_with_its_extension_kept`、`a_second_attachment_of_one_name_is_numbered_and_the_first_is_kept`、`an_attachment_to_a_topic_id_with_a_separator_is_refused`、`a_saved_attachment_reads_back`。
- **R-3** — `sidecar/test/composer-drop.test.mjs`「the composer's file drop is heard on the webview while tauri is unstable」（ドロップの受け取り）、`tests/composer-send.browser.test.mjs`「room-attachments R-1 and R-3: …」（送る前に順に保存すること、保存の失敗で送らず本文と添付を戻すこと、拒否の後に同じトピックへ送り直して二度保存しないこと、パスのファイルは写しを取ること）。
- **R-4** — `topic-index` の `deleting_a_topic_takes_its_attachments_and_only_its_own`、`deleting_a_topic_with_no_attachments_succeeds`、`attachments_are_not_adopted_as_topics`。
- **R-5** — `tests/composer-send.browser.test.mjs`「room-attachments R-5: …」。
- **R-6** — `topic-index` の `a_path_outside_the_attachments_is_refused`、`a_file_deeper_than_a_topic_folder_is_refused`、`a_junction_out_of_the_attachments_is_refused`、`a_symlink_out_of_the_attachments_is_refused`、`an_attachment_over_32_mib_is_not_handed_to_the_screen`。

## 実現

- [crates/topic-index/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/topic-index/src/lib.rs) — 保存名、保存、解決（`attachment_name`・`save_attachment`・`resolve_attachment`）、削除
- [src-tauri/src/room_log.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room_log.rs) — 保存と読み出しのコマンド（`room_attachment`）
- [src/screen/composer.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/composer.ts) — 入力欄の添付と本文の組み立て
- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — `添付:` の段の読み替え
