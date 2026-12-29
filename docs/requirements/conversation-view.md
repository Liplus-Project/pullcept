# 会話面の見た目

## 目的

会話面で、誰がいつ誰に向けて言ったかを、本文を読む前に見分けられるようにする。広い窓でも狭い窓でも、会話と入力欄が一つの読みやすい列にそろうようにする。

## 要求

- **R-1 丸印** — 画面の人以外の行の左端に、発言者の丸印を置く。丸の中は発言者の名前の一文字目で、丸の地は発言者の色をページの地に薄く混ぜたもの、文字は発言者の色から作る（ライトとダークの両方で読める混ぜ方。値は [画面の色とボタンの形](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/screen-theme.md) R-9）。丸印は読み上げから外す。通知の畳みの見出しにも同じ丸印を置く。
- **R-2 画像の丸印** — 画像を持つアカウントの行の丸印は、頭文字の代わりにその画像を丸く切り抜いて丸いっぱいに出す。丸の地の薄い色は画像の下に残り、角の透けた画像は発言者の色の上に載る。画像は行のアカウント id で引き、名前では引かない。アカウントを持たない話者・画像を持たないアカウント・読み込めなかった画像は頭文字のままである。
- **R-3 アプリの発言の丸印** — 部屋が `from_app` の印を付けた発言（アプリ自身の知らせ）の丸印は、頭文字の代わりにアプリのアイコン（`src-tauri/app-icon.svg`）を、切り抜かずに内側に余白を取って丸ごと出す。名前では決めない（`Pullcept` と名乗る参加者の行は頭文字のまま）。丸の地は他の丸印と同じく発言者の色の薄い地である。印はログにも残るため、読み戻した行も、床の拒否が返した発言も同じアイコンになる。
- **R-4 丸印の大きさ** — 丸印の直径と頭文字は会話面の文字サイズに連れる。頭文字は `1.265em`、直径はその `2.1em` である。
- **R-5 見出しの一行** — 名前・宛先・時刻の見出し（`.message .meta`）は本文と同じ文字の大きさである。名前は発言者の色、時刻は `--muted` で書く。
- **R-6 宛先の書き方** — 見出しの宛先は、宛先ごとに `@名前` を間を空けずにつなぎ、複数なら空白で区切って並べる。各宛先はその人の色で書く：この画面の名前なら画面の人の色、表示中のトピックに居る人ならその人の色、居なければそのアカウントの色、どれでもなければ名前から導いた色である。見出しは発言の `to` から描く。
- **R-7 話し手の名前** — 見出しの名前は、新着でも読み戻しでも、投稿時の `speaker`（呼び名）だけを出す。改名・切断・アカウント削除で過去の行の話し手を書き換えない。元の名前（`full_name`）は見出しに足さない。
- **R-8 行の間隔** — 行と行の間は `1.15rem`、本文の行の高さは `1.7` である。
- **R-9 中央の一本の列** — 会話の行・日付の区切り線・通知の畳みと入力欄の箱は、同じ幅の一本の列にして中央に置く。列の幅は会話面の文字サイズの 46 倍（`--room-column`）であり、行の長さの上限（`46em`）と同じである。他の参加者の行は列の左端から、画面の人の吹き出しは列の右端に寄せる。窓が列より狭ければ列は全幅になる。会話面そのものは横に送らない。列の中央は会話面の中身の幅で取るため、縦のスクロールバーが出ている間、会話の列は入力欄の箱よりスクロールバーの幅の半分だけ左に在る。
- **R-10 日付の区切り線** — 日が変わるところに、左右に線を引いた日付の行を一つ置く。各行の時刻は時と分だけで、全文は時刻のツールチップに出る。日付の言い方はトピックの一覧と同じ（今日 / 9月28日、今年でなければ年を付ける）。新しい区切り線を描くたびに画面上の区切り線をすべて言い直し、開いたまま日をまたいでも「今日」が二つにならない。

## 適用範囲

- 会話面（`#room`）の行の描き方。部屋・ログ・保存形式・送る中身は変えない。
- 画面の人の行の形は [画面の人の行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/own-posts.md)、本文の描き方は [発言の描画](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-rendering.md)、色の決め方は [参加者ごとの色](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-colors.md) が持つ。

## 合格条件

- **R-1** — 他の参加者の行に頭文字の丸印が出て、読み上げでは名前だけが読まれる。
- **R-2** — 画像を設定したアカウントの行は画像の丸印になり、同じ名前の別アカウントの行は頭文字のままである。
- **R-3** — 利用上限の知らせなどアプリの発言にアプリのアイコンが出て、`Pullcept` と名乗る参加者の行には出ない。
- **R-4** — 会話面の文字サイズを変えると丸印も大きさが変わる。
- **R-5** — 名前と本文の文字が同じ大きさで、名前が発言者の色である。
- **R-6** — 二人宛ての発言の見出しが `@A @B` の形で、それぞれの色で出る。
- **R-7** — 改名した後も、改名前の行の話し手は投稿時の名前のままである。
- **R-9** — 広い窓で、他の参加者の行の左端・画面の人の吹き出しの右端・入力欄の箱が同じ列にそろう。狭い窓では列が会話面いっぱいになる。
- **R-10** — 日をまたいだトピックで、区切り線が日ごとに一つずつ出る。

## 確認方法

- **R-1** — `tests/conversation-view.browser.test.mjs`「conversation-view R-1: …」。
- **R-2** — `tests/conversation-view.browser.test.mjs`「conversation-view R-2: …」。
- **R-3** — `topic-index` の `the_app_s_own_post_is_read_back_as_the_app_s`（印がログから読み戻ること）。画面のアイコンは `tests/conversation-view.browser.test.mjs`「conversation-view R-3: …」。
- **R-4** — `tests/conversation-view.browser.test.mjs`「conversation-view R-4: …」。
- **R-5** — `tests/conversation-view.browser.test.mjs`「conversation-view R-5: …」。
- **R-6** — `tests/conversation-view.browser.test.mjs`「conversation-view R-6: …」。
- **R-7** — `sidecar/test/nickname-ui.test.mjs`「conversation headers show the posting nickname in history and new messages」。
- **R-8** — `tests/conversation-view.browser.test.mjs`「conversation-view R-8: …」。
- **R-9** — `tests/room-accessibility.browser.test.mjs`「on a wide window the conversation and the composer share one centred column」「on a narrow window the column is the room」。
- **R-10** — `tests/conversation-view.browser.test.mjs`「conversation-view R-10: …」。

## 実現

- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — 行・丸印・見出し・宛先の色（`addresseeColour`）・日付の区切り線
- [src/screen/base.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/base.ts) — 日付と時刻の言い方
- [src/styles/messages.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/messages.css)・[src/styles/room.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/room.css) — 丸印の寸法、行の間隔、`--room-column`
