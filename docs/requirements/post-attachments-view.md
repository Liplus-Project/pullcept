# 会話の中の添付

## 目的

発言に付いた画像やファイルを、パスの文字ではなく、会話面の中でそのまま見られるようにする。画面が添付フォルダの外のファイルを開く口にならないようにする。

## 要求

- **R-1 段を絵と札に替える** — 発言の本文の末尾に `添付:` の段があり、そのパスがすべてこの部屋の添付フォルダの下を指すとき、画面は段の文字を出さず、本文の下に段の並びのまま添付を並べる。画面の人の行では吹き出しの中に右寄せで、他の参加者の行では名前の下に左寄せで並ぶ。添付だけの発言は本文の行を持たない。
- **R-2 画像は縮小した絵** — png / jpg / jpeg / gif / webp は、`8rem` 四方に切り抜いた絵（`object-fit: cover`）で出す。大きさは絵が届く前から決まっており、絵が届いても行の高さは変わらない。読めなかった絵・壊れていた絵は、何も言わずにそのファイルの札に替わる。
- **R-3 それ以外は札** — それ以外のファイルは名前と種類の札で出す。札は `--tint` で塗り、名前の後ろに拡張子を大文字で `--muted` に小さく添える（拡張子が無ければ「ファイル」）。長い名前は札の幅（`18rem`）で末尾を省略し、全文はツールチップに出る。札は押しても何も開かない。
- **R-4 外を指す段は文字のまま** — 添付フォルダの外を指すパスを含む段は、本文の文字のまま出す。その文字のパスは本文の他のパスと同じくリンクになる（[発言の URL とパス](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-links.md)）。
- **R-5 絵を大きく見る** — 会話の絵と入力欄の画像の札のどちらからも、押すと窓全体を暗くして絵を真ん中に絵そのものの大きさで出す。窓と周りの余白（`3rem`）に収まらないときだけ縮める。右上に `✕`（「閉じる」）を置き、`✕`・絵の周りの暗い所を押す・`Esc` のどれでも閉じる。閉じれば焦点は開く前の場所へ戻る（入力欄の札から開いたときは本文の欄）。開くときは暗がりと絵がふわっと現れ、OS の「動きを減らす」がオンなら一度に出る。

## 適用範囲

- 会話面の発言の `添付:` の段の見せ方。どのパスを読み替えるか・画面が読めるファイルの範囲は [添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-attachments.md) R-5・R-6 が持つ。
- 発言の本文・ログ・端末へ届く文字は変えない。

## 合格条件

- **R-1** — 画像を添付して送ると、パスの文字ではなく絵が出る。
- **R-2** — 絵が読み込まれる前と後で、会話面の読んでいる位置が動かない。
- **R-3** — PDF の添付が名前と `PDF` の札で出て、押しても何も開かない。
- **R-4** — 添付フォルダの外のパスを `添付:` の段に書いた発言は、文字のパスとして出る。
- **R-5** — 絵を押すと大きく出て、`Esc` で閉じると押した場所に焦点が戻る。

## 確認方法

- **R-1** — `tests/conversation-view.browser.test.mjs`「post-attachments-view R-1: …」。
- **R-2** — `tests/conversation-view.browser.test.mjs`「post-attachments-view R-2: …」。
- **R-3** — `tests/conversation-view.browser.test.mjs`「post-attachments-view R-3: …」。
- **R-4** — `tests/conversation-view.browser.test.mjs`「post-attachments-view R-4: …」。
- **R-5** — `tests/conversation-view.browser.test.mjs`「post-attachments-view R-5: …」（二つ: 拡大の表示と閉じ方、動きを減らす設定ではすぐ出ること）。

## 実現

- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — 段の読み替え、絵と札、大きな表示
- [src/styles/messages.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/messages.css)・[src/styles/composer.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/composer.css) — 絵と札、大きな表示の寸法
