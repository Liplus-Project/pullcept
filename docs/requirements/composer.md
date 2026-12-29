# 入力欄

## 目的

部屋への発言を、文もコードも一つの欄で書いて送れるようにする。どこへ打ち込むのか、何を押せば送るのかを迷わないようにする。

## 要求

- **R-1 一つの箱** — 入力欄は角の丸い一つの箱であり、上に本文を書く欄、その下に操作列を持つ。操作列は左にアイコンのボタン（添付、宛先）、右に `送信` を置く。枠は箱が持ち（`--composer-line`）、中の本文の欄は枠も地も持たない。本文に焦点がある間は箱の枠が `--accent` になる。
- **R-2 宛先のボタン** — 宛先のボタンは押すとカーソル位置に `@` を入れ、`@` キーを打ったのと同じ候補を開く（[宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md) R-7）。カーソルが語に接しているときは前に空白を一つ入れる。宛先の決まり方は `@` キーと同じであり、ボタンが別の経路で宛先を持たせることはない。押しても本文から焦点は外れない。
- **R-3 キーの案内** — 「@ 宛先 / Enter 送信 / Shift+Enter 改行」を操作列のボタンの間に小さく `--muted` で出す。一行の高さに収め、幅が足りないときは収まらない案内を末尾から一つずつまるごと落とす。placeholder は「部屋に発言する」だけで、本文が空の一行のときだけ欄の外側の要素が描く（`data-empty`）。
- **R-4 エディター** — 本文の欄は行とコードの枠を持つエディター（Tiptap）である。行頭で三つ目のバッククォートを打った時点で、バッククォートは消えてその行がコードの枠になる（行の後ろの文字も枠の中身になる）。枠の中の文字は等幅で折り返し、枠の外の文は会話面と同じ書体である。
- **R-5 言語のボタン** — 枠の左上に言語のボタンを置く。最初は「自動」で、判定した言語があれば「自動（JavaScript）」のように括弧の中に出す。判定は打つ手が止まって少ししてからやり直す。押すと検索欄のついた言語の一覧（先頭が「自動」）が開き、名前・識別子・別名で絞り込める。上下の矢印で選び、Enter か押下で決め、Esc か一覧の外を押すと閉じる。決めるとボタンは言語の名前になり、枠の色分けもその言語に変わる。言語は highlight.js のよく使う言語の組（`common`）である。
- **R-6 色分け** — 枠の中は打っている間も色分けする。言語を決めていなければ自動で判定するが、言語を決めていない 5,000 文字を超えるコードは判定せず色を付けない。言語を決めたコードは長さによらず色を付ける。色はライトとダークで一組ずつ持つ（`--hl-*`）。
- **R-7 キー操作** —
  - Enter はいつでも送信である（枠の中でも空の行でも）。日本語入力の変換を確定する Enter と、宛先の候補が開いているときの Enter は除く。
  - Shift+Enter は改行である。枠の中ではコードの次の行になり、枠からは抜けない。
  - 下矢印：枠の最後の行（折り返しなら見えている最後の行）で押すと、枠の下の行に出る。下に行が無ければ空の行を作る。
  - 上矢印：枠のすぐ下の行の最初の行で押すと、枠の最後の行の末尾に戻る。本文の先頭にある枠の最初の行で押すと、枠の上に空の行を作ってそこへ出る。
  - Backspace：枠の最後の空の行で押すと、その行が枠から出て枠の下の行になる。枠全体が空なら枠が消えて空の行になる。中身のある枠の先頭では枠は消えない（すぐ上が空の行ならその行を消して枠を上へ寄せ、そうでなければ何もしない）。枠の途中の空の行では普段どおり行をつなぐ。
- **R-8 送る中身は Markdown の文字列** — 送るときに行と枠の並びを文字列へ直す。枠の外の行はそのまま一行ずつ、枠は `` ```言語名 `` で始まり `` ``` `` で終わる（「自動」なら言語名なし）。枠の中の空の行も残る。コードの中に閉じるフェンスと読まれる行があれば、それより長いバッククォートで囲む。床に拒まれたときと送れなかったときに戻す文字列は、会話面と同じ規則（`findCodeFences`）で行と枠に読み戻す。
- **R-9 貼り付けとコピー** — 貼り付けは文字だけを読み、HTML は読まない。枠の外へ貼った文字に `` ``` `` の枠があれば枠として入り、空の行も残る。枠の中へ貼った文字はそのままコードになる。VS Code からコピーした文字を枠の外へ貼ると、VS Code の言語の枠として入る。コピーは、一行や一つの枠の中だけならその文字を、行と枠をまたぐなら送るときと同じ文字列を置く。
- **R-10 履歴** — 元に戻す（Ctrl+Z）とやり直し（Ctrl+Y / Ctrl+Shift+Z）はエディターの履歴で行う。送った後と戻した後の書き換えは履歴に載せない。
- **R-11 高さ** — 箱の高さは、空のときは二行で、書くほど伸び、窓の高さの 4 割を超えると中でスクロールする。手で高さを変えるつまみは持たない。
- **R-12 文字の大きさの軸** — 本文の欄は会話面の文字サイズに従う。操作列と宛先の候補は UI 全体の軸に従う（[会話面の文字サイズ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/conversation-text-size.md)）。

## 適用範囲

- 画面の入力欄（`#composer`）。添付の入口と札は [入力欄の添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/composer-attachments.md)、宛先の候補と照合は [宛先](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-addressing.md) が持つ。
- 部屋のフレーム・ログ・各席の端末へ打つ文字の決まりは変えない。

## 合格条件

- **R-1** — 本文に焦点を置くと箱の枠が accent 色になる。
- **R-2** — 語の直後で宛先のボタンを押すと、空白と `@` が入り候補が開く。
- **R-3** — 窓を狭めると、キーの案内が途中で切れずに末尾から消える。
- **R-4** — 行頭で `` ``` `` と打つとその行がコードの枠になる。
- **R-6** — 言語を決めていない長いコードは色が付かず、言語を決めると色が付く。
- **R-7** — 枠の中で Enter を押すと送信され、Shift+Enter では枠の中に行が増える。
- **R-8** — 送った文字列を戻すと、同じ行と枠の並びになる。
- **R-9** — ブラウザからの貼り付けで書式が入らない。
- **R-11** — 長く書くと箱が窓の高さの 4 割で止まり、中がスクロールする。

## 確認方法

- **R-1** — `tests/composer-box.browser.test.mjs`「composer R-1: …」。
- **R-2** — `tests/composer-box.browser.test.mjs`「composer R-2: …」。
- **R-3** — `tests/composer-box.browser.test.mjs`「composer R-3: …」（狭めると末尾の案内からまるごと落ちること、placeholder と `data-empty`）。一つ目の案内より行が狭いときに切れずに落ちることは `tests/composer-box.browser.test.mjs`「composer R-3: a hint wider than the room left for the keys is dropped too, not cut: …」。
- **R-4** — `sidecar/test/composer.test.mjs`「the box's document starts as one empty line, never as a code block」。打った時点で枠になることは `tests/composer-box.browser.test.mjs`「composer R-4: …」。
- **R-5** — `sidecar/test/composer.test.mjs`「a language is shown by its name, whichever alias the fence wrote」。
- **R-6** — `sidecar/test/composer.test.mjs`「code no language is guessed for is drawn as written, not dropped (#362)」。
- **R-7** — `sidecar/test/composer.test.mjs`「Shift+Enter is a line of the code inside a block and a new line outside it」「Down on a block's last line leaves it, onto the line below or a new one」「Up on the line under a block goes back into it, at the end of its last line」「Up on the first line of a block that opens the text makes a line above it」「Backspace on a block's empty last line takes the line out of the block, with the caret」「Backspace in a block with nothing in it takes the block away」「Backspace at the start of a block keeps the frame」「Backspace anywhere else is Backspace as usual」。Enter が送信であること（コードの枠の中と空の行、IME の変換中を除く）は `tests/composer-box.browser.test.mjs`「composer R-7: …」。
- **R-8** — `sidecar/test/composer.test.mjs`「prose lines and code blocks are sent as lines and ``` fences」「a fence is longer than any line of the code that would close it」「text reads back into lines and code blocks, as the room draws it (#348, #352)」「what the box sends reads back to the same text」。
- **R-9** — `sidecar/test/composer.test.mjs`「pasted text with fences arrives as code blocks, its blank lines kept」「text pasted into a code block is code, fences and all」「a copy within one line or one block is its words; across blocks, the text sent」。
- **R-10** — `tests/composer-box.browser.test.mjs`「composer R-10: …」。
- **R-11** — `tests/composer-box.browser.test.mjs`「composer R-11: …」。
- **R-12** — `tests/composer-box.browser.test.mjs`「composer R-12: …」。

## 実現

- [src/composer.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/composer.ts) — エディター、キー操作、送る文字列への変換と読み戻し、色分け、言語の一覧
- [src/screen/composer.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/composer.ts) — 送信、戻し、宛先のボタン
- [src/styles/composer.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/composer.css) — 箱、操作列、キーの案内、高さ
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — 入力欄の要素
