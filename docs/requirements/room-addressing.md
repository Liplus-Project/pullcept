# 宛先

## 目的

発言を部屋の特定の参加者へ向けられるようにする。宛先は人もセッションも同じ指定の仕方で決まり、受け手は札だけを見て自分宛かどうかを判断できる。宛先は配送を絞らない。

## 要求

- **R-1 宛先は名前の並び** — 発言の宛先 `to` は参加者の呼び名の並びである。一人でも並びとし、無いときは鍵ごと省く（部屋全体宛）。部屋は受け取った並びの各名前の前後の空白を落とし、空の名前と二度目の名前を除いて持つ。除いて何も残らなければ部屋全体宛である。
- **R-2 本文の `@名前` が宛先になる** — 部屋は発言を受けるたびに、本文の `@名前`（全角の `＠` も）のうち部屋に居る参加者の呼び名に当たるものを `to` へ移して本文から消す。照合は大文字と小文字を区別せず、一致する最長の名前を取り、名前の直後は空白・句読点・文末のいずれかでなければならない。`to` に入るのは部屋が持つ名前の綴りである。誰にも当たらない `@…` は本文に残る。`@` の前の文字は問わない。消した `@名前` の後ろの区切りの空白も消し、行末に来たときは前の空白も消し、`@名前` だけの行は行ごと消す。後ろの句読点は残す。送り手が `to` を渡していればそれを先に置き、本文から取れた名前を後ろへ足す。この規則は画面の発言とセッションの発言に同じに当たる。
- **R-3 宛先だけの発言は送らない** — 本文が `@名前` だけで、消すと何も残らない発言は床にもログにも載せず、「宛先の @名前 のほかに本文がありません。」と答える。画面では入力欄に本文が戻り、`say_to_room` はこの理由を `error` として受け取る。
- **R-4 通知には当てない** — ローカル MCP サーバの通知とアプリの知らせには R-2 を当てない。通知の本文は外部の内容であり、`@名前` を宛先に移さず、届いたとおり `to` 無しで流す。
- **R-5 呼び名で照合する** — 宛先の名前は、設定された呼び名（ニックネーム、前後の空白を除く）であり、未設定のときだけ名前を使う。元の名前を別名として照合しない。同じ呼び名の参加者が複数いれば、その呼び名はその全員を宛てる。名簿に無い呼び名を `to` で渡しても誰も宛てない。投稿に保存する `to` と話し手は投稿時の呼び名の文字列であり、後の改名で古い投稿の宛先や話し手を変えない。
- **R-6 配送は絞らない** — 宛先があっても、部屋は発言を全員の端末へ届ける。答えるかどうかは受け手が決める。宛先は任意である。
- **R-7 入力欄の候補** — 入力欄で行の先頭か空白の後に `@`（`＠`）を打つと、部屋の名簿から自分以外の参加者の候補が出る。`@` は、カーソルのある行のカーソルより前で探す。開いている候補は名簿の変化に合わせて描き直し、閉じている候補を名簿の変化で開くことはしない。同じ呼び名は一つにまとめ、同名の全参加者宛てであることを示す。`@` の後の文字で前方一致（大文字と小文字を区別しない）で絞り、`↑` `↓` で移り、`Enter` か `Tab` かクリックで選び、`Esc` で閉じる。`@` の後に改行が入っても閉じる。`Esc` で閉じた後も、別の `@` を打てば開く。`Shift+Enter` は改行のまま、IME 変換中のキーは候補が取らない。選ぶと本文に `@名前 ` が入るだけで、宛先を決めるのは送った本文である。
- **R-8 送れなかった本文は書いたとおり戻る** — 床の拒否でもコマンドの失敗でも、入力欄へ戻すのは `@名前` を消す前の本文である。
- **R-9 見出し** — 画面の発言の見出しは宛先を `@名前` の形で、複数なら空白で区切って並べる（色と並べ方は [会話面の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/conversation-view.md) R-6）。

## 適用範囲

- 部屋のすべての発言（画面の発言・`say_to_room`）。ローカル MCP サーバの通知とアプリの知らせは宛先を持たない。
- ロール（`@claude_code` など）での宛先は持たない。
- 宛先は、発言を送った時の部屋の名簿で決まる（R-2）。書いてから送るまでに改名された参加者の `@古い呼び名` と、部屋に居ない参加者の `@名前` は、宛先にならず本文に残る。宛先にするつもりの無い `@名前` も、部屋の誰かに当たれば宛先になり、本文から消える。受け入れた範囲である。

## 合格条件

- **R-1** — `to` に `[" Lin ", "", "Lin", "Lay"]` を渡した発言は `["Lin", "Lay"]` 宛になる。宛先の無い発言の札とログに `to` の鍵が無い。
- **R-2** — `@Claude Lay 見て` は `Claude` ではなく `Claude Lay` 宛になり、本文は `見て` になる。`＠Master 見て` も同じ。`a@b` や名簿に無い `@誰か` は本文に残る。
- **R-3** — `@Lin` だけの発言はログにも画面にも出ず、拒否の理由が返る。
- **R-4** — 本文に参加者の `@名前` を含む通知も、本文が変わらず `to` を持たない。
- **R-5** — 呼び名 `Lin`・元の名前 `Claude Lin` の参加者は `@Lin` で宛てられ、`@Claude Lin` では宛てられない。同じ呼び名の二人は一つの `@` で二人とも宛てられる。
- **R-6** — 宛先の無い参加者の端末にも、宛先付きの発言が打たれる。
- **R-7** — 候補は自分を含まず、同じ呼び名を一つにまとめ、名簿の変化に追随する。`Esc` で閉じた `@` は、続けて打っても開き直さない。
- **R-8** — 拒否された発言の入力欄に `@名前` 付きの本文が戻る。
- **R-9** — 二人宛の発言の見出しが二つの名前を並べる。

## 確認方法

- **R-1** — `room-floor` の `addressees_are_trimmed_kept_once_and_never_blank`、`a_missed_post_carries_its_addressees_as_a_list`。`terminal-input` の `an_unaddressed_post_has_no_to_key`。
- **R-2** — `room-floor` の `a_mention_of_someone_in_the_room_moves_from_the_text_to_the_addressees`、`the_longest_name_that_ends_at_a_boundary_is_taken`、`a_name_ends_at_whitespace_punctuation_or_the_end`、`the_match_ignores_case_and_hands_back_the_name_the_room_holds`、`an_at_naming_no_one_in_the_room_stays_as_written`、`several_mentions_are_kept_in_order_each_once`、`the_space_a_mention_leaves_is_closed_up`、`a_participants_post_is_addressed_by_its_mentions_after_the_to_it_gave`。
- **R-3** — `room-floor` の `a_post_of_nothing_but_mentions_is_not_taken_and_is_left_as_it_was`。入力欄への戻しは `tests/composer-send.browser.test.mjs`「room-addressing R-3 and R-8: …」。
- **R-4** — `room-floor` の `a_notice_passes_through_with_its_text_as_it_arrived_and_no_addressee`。
- **R-5** — `room-floor` の `nickname_only_mentions_and_duplicate_fanout`、`terminal-input` の `full_name_is_metadata_and_nickname_is_address`、`sidecar/test/nickname-ui.test.mjs`「conversation headers show the posting nickname in history and new messages」「awaiting replies follows addressing nickname and drops renamed/disconnected call-names」。
- **R-6** — 床の拒否が宛先で絞られないことは `room-floor` の `an_addressee_does_not_narrow_the_refusal`。端末への配送が宛先で絞られないことは未（配る先を選ぶ `terminal_input::targets` は宛先を受け取らないが、端末へ打つことを CI で観測できない）。
- **R-7** — `tests/composer-send.browser.test.mjs`「room-addressing R-7: …」。IME 変換中のキーを取らないことは未（ヘッドレスの Edge で IME の変換を起こせない）。
- **R-8** — `tests/composer-send.browser.test.mjs`「room-addressing R-3 and R-8: …」（宛先だけの拒否・床の拒否・コマンドの失敗）。
- **R-9** — `tests/composer-send.browser.test.mjs`「room-addressing R-9: …」。

## 実現

- [crates/room-floor/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/room-floor/src/lib.rs) — 宛先の整え方、本文からの `@名前` の取り出し（`addressees`・`address`・`take_mentions`）
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — 配送処理での適用
- [src/main.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/main.ts) — 入力欄の候補
- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — 見出しの宛先
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `say_to_room` の `to` の整え方と説明
