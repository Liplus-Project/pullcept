# 会話面のスクロール

## 目的

長い会話でも入力欄が窓の中に残り、さかのぼって読んでいる間は新しい発言に読む位置を奪われず、すぐ最新へ戻れるようにする。

## 要求

- **R-1 会話欄の中でスクロール** — 履歴を開いたときも新着が届いたときも、会話の長さで窓全体はスクロールせず、入力欄は窓の中に収まる。会話面そのものは横に送らない。
- **R-2 一番下の判定は一つ** — 会話面が一番下から 40px 以内に在るかどうかを一つの関数（`roomAtBottom`）で判定し、新しい発言で下へ追従するかどうかと、最新へ戻るボタンを出すかどうかの両方に使う。下へ流れている途中は一番下にいるものとして数える。
- **R-3 追従** — 新しい発言が来たとき、来る前から一番下にいたときだけ、会話面を下までなめらかに流す。上を読んでいる間は動かさない。流れている途中にもう一つ発言が来ても続けて追う。流れている最中に人がホイールやドラッグで動かせば、流れはそこで止まる。トピックを開いたときに一番下へ移るのは一度に行う。
- **R-4 最新の発言へ戻るボタン** — さかのぼっている間（R-2 で一番下でない間）だけボタンを出す。表示はスクロール・会話面の大きさの変化・発言の描画・通知の畳みの開閉・会話面の文字サイズの変更のたびに判定し直す。押すと一番下へなめらかに移り、ボタンは消える。押しても入力欄の焦点は外れず、キーボードで押したときは焦点を入力欄へ渡す。
- **R-5 ボタンの置き場所と形** — ボタンは会話面の枠（`#room-frame`）の下端の中央に重ね、行を一つ取らない（出ても消えても会話面と入力欄の高さは変わらない）。丸い小さなボタンで、線画は下向きの山形、名前は `aria-label` と `title` の「最新の発言へ」である。会話の文字の上に重なるため、地 `--bg`・枠 `--line`・影 `--float-shadow` を持ち、カーソルの下では `--hover` を重ねる。大きさは UI 全体の軸に従う。
- **R-6 動きを減らす** — OS の「動きを減らす」がオンなら、なめらかに流さず一度に移る。

## 適用範囲

- 会話面（`#room`）のスクロールと、最新の発言へ戻るボタン。

## 合格条件

- **R-1** — 長い履歴を開いても入力欄が窓の下に見えている。
- **R-3** — 上の行を読んでいる間に発言が届いても、読む位置が動かない。一番下にいれば新しい発言まで流れる。
- **R-4** — 上へスクロールするとボタンが出て、押すと一番下へ移り消える。一番下にいる間は出ない。
- **R-5** — ボタンが出ても消えても入力欄の位置が動かない。端末面が開いていても、ボタンは会話面の下端にある。

## 確認方法

- **R-1** — `tests/room-accessibility.browser.test.mjs`「long history and arriving posts scroll inside the room」。
- **R-2** — `tests/conversation-view.browser.test.mjs`「room-scrolling R-2: …」。
- **R-3** — `tests/conversation-view.browser.test.mjs`「room-scrolling R-3: …」。
- **R-4** — `tests/conversation-view.browser.test.mjs`「room-scrolling R-4: …」（二つ）。
- **R-5** — `tests/conversation-view.browser.test.mjs`「room-scrolling R-5: …」。
- **R-6** — `tests/conversation-view.browser.test.mjs`「room-scrolling R-6: …」。

## 実現

- [src/screen/room.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/room.ts) — `roomAtBottom`、追従、ボタンの出し入れ、なめらかな流れ
- [src/styles/room.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/room.css) — 会話面の枠とボタン
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — `#room-frame` と「最新の発言へ」
