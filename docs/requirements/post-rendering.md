# 発言の描画

## 目的

部屋の発言の本文を、表・コード・強調・図が読める形で出す。他の席や外部の通知が書いた文字で、画面にスクリプトや要素を入れられないようにする。

## 要求

- **R-1 GFM として読む** — 本文を GFM の Markdown として描く。段落・見出し・箇条書き（番号付き、チェック付きを含む）・引用・区切り線・表（列の寄せを含む）・強調・太字・取り消し線・インラインのコード・コードの枠・リンクを描く。字句への分解は `marked` で行い、要素はすべて画面の側で一つずつ作る。段落の中の改行一つは、その場の改行として出る。
- **R-2 生の HTML は描かない** — 本文の中の HTML（ブロックでも文中のタグでも）は書かれた文字のまま出す。`marked` の HTML 出力も `innerHTML` も使わない。画像の記法（`![説明](URL)`）は説明の文字だけを出し、絵を読み込まない。
- **R-3 コードの枠の範囲** — 枠になる所は CommonMark のコードフェンスに合わせる。行頭（空白 3 つまで可）に 3 つ以上の連続したバッククォートがある行で始まり、同じ数以上のバッククォートだけの行（後ろの空白は可）で閉じる。開く行のバッククォートの後ろにバッククォートがあれば枠にしない。閉じていない枠は、そこから最後までを枠にする。判定は一つの関数（`findCodeFences`）で行い、発言と入力欄の両方がそれを使う。
- **R-4 言語名** — 開くフェンスの後ろは、一語の言語名（英字・数字と `-` `_` `+` `.` `#` だけでできた、空白を含まない語）のときだけ言語名とみなす。それ以外の文が続いていれば、それは枠の一行目の中身である。この読み分けは枠の始まりと終わりを変えない。
- **R-5 枠の描き方** — 枠の中は等幅で、改行と空白をそのまま描き、`--code-line` の線と `--code-ground` の地を持つ。二つとも本文色を薄く混ぜた色で、会話の地にも吹き出しの地にも、明暗のどちらにも一組で乗る。フェンスの行そのものは描かない。言語名があればコードの上に小さく `--muted` で添える。枠の幅を超える行は折り返さず、枠の中で横に送る。枠の中はリンクにせず、HTML としても読まない。インラインのコードは `--code-ground` の地に等幅で描く。
- **R-6 枠の色分け** — 枠の中は開く行の言語名で色分けし、言語名が無いか知らない言語名なら自動で判定する。入力欄と同じ関数で行い、同じコードは発言でも入力欄でも同じ色になる。
- **R-7 枠の中の `添付:`** — 閉じていない枠の後ろにある `添付:` の段は、枠の中の文字としてコードで描き、添付として読み替えない。
- **R-8 Mermaid の図** — 言語名が `mermaid` の枠は、まずコードとして描き、Mermaid が描けたら図に置き換える。Mermaid は最初の図のときだけ別の塊として読み込み、`securityLevel: "strict"` で動かし、消毒済みの SVG だけを要素に入れる（クリックの動作とスクリプトは残らない）。図の色は、最初の図を描いた時の画面の明暗に合わせ、その後に明暗を変えても画面を読み直すまで変わらない。描けない図は元のコードのまま出す。
- **R-9 HTML の枠** — 言語名が `html` の枠は、本文ではコードを描かずファイル名の一行だけを出す（[HTML のプレビュー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/html-preview.md)）。
- **R-10 リンク** — 地の文は [発言の URL とパス](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-links.md) の規則でリンクにする。本文中の URL と Windows の絶対パスは、リンクの範囲にあるバックスラッシュを表示とリンク先の両方に残す。リンクの外では Markdown のエスケープが働く。`[文字](URL)` の形は、URL が `http://` / `https://` の一つの URL と読めるときだけ押せるリンクになり、それ以外の宛先は文字だけを出す。
- **R-11 幅の広いものは横に送る** — 幅の広いコードの枠・表・図は、その箱の中で横に送る。画面の人の吹き出しは部屋の幅を超えない。会話面そのものは横に送らない。
- **R-12 読み上げ** — Windows UI Automation で読み上げる本文は、見出しや段落などの位置に、画面上の領域を持たない文字として置く。画面で選択・コピーする文字と読み上げる文字はそれぞれ一度ずつ現れる。リンク・HTML プレビューを開くボタン・添付の操作は元の要素から使える。読み上げ用の文字は横に送る箱の中に収まる。新着は部屋の `aria-live="polite"` を通る。

## 適用範囲

- 会話面の発言の本文。入力欄は対象外（[入力欄](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/composer.md)）。
- 部屋のフレーム・ログ・各席の端末へ打ち込まれる文字は変えない。送る本文は打ったとおりの Markdown の文字列である。

## 合格条件

- **R-1** — 表を含む発言が表として出る。段落の中の改行がそのまま出る。
- **R-2** — `<script>` や `<b>` を含む発言が文字のまま出て、画像の記法で外部の絵を読みに行かない。
- **R-3** — `` ```x``` `` の一行や文の途中の `` ``` `` は枠にならない。閉じていない枠は最後までコードになる。
- **R-4** — `` ```python title `` は「python title」が一行目の枠になる。
- **R-7** — 閉じていない枠の後ろの `添付:` の段が、絵や札でなく文字で出る。
- **R-8** — 正しい Mermaid の枠は図になり、壊れた枠は元のコードのまま出る。
- **R-10** — `[x](javascript:…)` は押せるリンクにならない。`C:\a\.b\c.png` と `\\server\share\.dir\file.txt` は、書いたとおりに表示され、そのパスをリンク先とする。
- **R-11** — 幅の広い表が吹き出しの中で横に送れ、会話面全体は横に動かない。
- **R-12** — 読み上げで本文が一度ずつ読まれ、画面でのコピーにも本文が一度だけ入る。

## 確認方法

- **R-1** — `sidecar/test/markdown.test.mjs`「a table becomes a table with its header and rows」「emphasis, inline code, lists, quotes and headings are elements」「a single newline stays a newline in the words」。
- **R-2** — `sidecar/test/markdown.test.mjs`「raw HTML is drawn as its text, never as an element」「an image is its alt text; nothing is fetched」。
- **R-3** — `sidecar/test/code-fence.test.mjs`「a text without a fence is one piece, itself」「a closed fence is cut out as code, the lines around it as prose」「an unclosed fence runs to the end」「backticks inside a sentence or on one line fence nothing」「a fence closes only on at least as many backticks with nothing after them」「several fences, and blank lines kept in the prose between them」「CRLF lines are read as fences too」「fences are found by line index, open ones with a null close」。
- **R-4** — `sidecar/test/code-fence.test.mjs`「the language is one word after the fence and never part of the code」「words after the fence that are not one language word are the code」「a fence opened by words closes and keeps 添付: as code like any other (#352)」。
- **R-5** — `sidecar/test/markdown.test.mjs`「code fences go to the screen」。
- **R-6** — `tests/conversation-view.browser.test.mjs`「post-rendering R-6: …」。
- **R-7** — `sidecar/test/code-fence.test.mjs`「a 添付: block written inside an unclosed fence stays code」「attachments after a closed fence, or with no fence, are still read as attachments」。
- **R-8** — `sidecar/test/markdown.test.mjs`「a mermaid fence is held as its code until the diagram is drawn」。
- **R-9** — `tests/html-preview.browser.test.mjs`「real Chromium preview boundary and lifecycle」。
- **R-10** — `sidecar/test/markdown.test.mjs`「a link goes through the screen」「a UNC path and a drive path keep their backslashes」。`tests/room-accessibility.browser.test.mjs`「Windows paths retain their Markdown escapes when displayed and clicked」。
- **R-11** — `tests/room-accessibility.browser.test.mjs`「reading text stays inside horizontally scrolling code and tables」。
- **R-12** — `tests/room-accessibility.browser.test.mjs`「room posts expose readable Markdown and controls with a single selectable copy」「reading text stays inside horizontally scrolling code and tables」。

## 実現

- [src/markdown.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/markdown.ts) — Markdown の描画（`appendMarkdown`）、Mermaid
- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — コードの枠（`codeBlock`）、地の文のリンク
- [src/composer.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/composer.ts) — `findCodeFences`、色分け（`highlightedCode`）
- [src/styles/messages.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/messages.css) — 枠・表・図の箱
