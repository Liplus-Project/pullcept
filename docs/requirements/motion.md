# 動き

## 目的

席の動きと画面の移り変わりに動きを付け、今どうなっているか——特に AI の発話がまだ終わっていないか——を見てわかるようにする。動きを望まない人には動きを出さない。

## 要求

- **R-1 CSS だけで、動きを減らす設定に従う** — 動きはすべて CSS で書き、`prefers-reduced-motion: no-preference` の中にだけ置く。OS の「動きを減らす」がオンなら、どの動きも働かない（札は明滅せず、会話面は一度に移り、行はすぐ出て、項目はすぐ切り替わる）。
- **R-2 札の明滅** — アカウントの一覧の「考え中…」「出力中」と、席が知らせる仕事の語（[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)）の札だけが、1.6 秒の周期で薄くなっては戻る。終わりの側の語（待機・制限中・未起動・終了など）と待ちの語（許可待ち・答え待ち）は明滅しない。明滅の位相はページの時計に合わせ、一覧が描き直されても頭から始まらない。
- **R-3 会話面の下の一行** — 会話面の下に、いま発話が終わっていない席を一行で出す（「Claude Lin が考え中…」の形。二つ以上は「、」で続ける）。名前はその参加者の色、語の前には `--ok` の三つの点が左から右へ流れる。根拠は札と同じ一つの関数（`rowActivity`）であり、札が言わない席をこの行が言うことは無い。席が知らせる長い形の語（「ツール使用中（…）」など）と「ほか N 件」もこの行が出す。
- **R-4 一行の扱い** — 一行は空のときも一行ぶんの高さを持つ。収まらない分は末尾で省略し、二行にしない。大きさは UI 全体の軸に従う。言うことが変わったときだけ描き直し、新しく言うことはふわっと現れる。読み上げには流さない（`aria-live` にしない）。
- **R-5 新しい発言はふわっと現れる** — 届いた発言の行は透明から 0.26 秒で現れる。トピックを開いて読み戻した行は現れ方を持たない。動かすのは透明さだけで、位置は動かさない。
- **R-6 アカウントの窓の項目の移り** — アカウントの窓の横のメニューを切り替えたとき、選んだ項目の印（`--selected` の塗り）がやわらかく移り、開いた項目の欄はふわっと現れる。
- **R-7 計画の進行中の印** — 計画の進行中の手順の印（緑の輪）は回る（[参加者の作業と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-details.md) R-6）。

## 適用範囲

- 画面の動きのすべて。新しいライブラリは使わない。会話面のなめらかなスクロールは [会話面のスクロール](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-scrolling.md) が持つ。

## 合格条件

- **R-1** — Windows の「アニメーション効果」をオフにすると、札が明滅せず、行がすぐ出る。
- **R-2** — 「出力中」の札が明滅し、「待機」の札は動かない。一覧が描き直されても明滅が途切れない。
- **R-3** — アカウントの一覧を畳んでいても、会話面の下に「… が出力中」と出て、終われば消える。
- **R-4** — 一行が空になっても会話面の高さが変わらない。
- **R-5** — トピックを開き直したときの行は一度に出て、届いた行だけがふわっと現れる。

## 確認方法

- **R-1** — `tests/theme-motion.browser.test.mjs`「motion R-1: with reduced motion nothing moves: …」。スタイルシートのすべての動きが `no-preference` の中にあることは `tests/theme-motion.browser.test.mjs`「motion R-1: every animation and transition in the style sheets is inside prefers-reduced-motion: no-preference: …」を todo として置いた（#721）。
- **R-2** — `tests/theme-motion.browser.test.mjs`「motion R-2: …」。
- **R-3** — `tests/theme-motion.browser.test.mjs`「motion R-3: …」。
- **R-4** — `tests/theme-motion.browser.test.mjs`「motion R-4: …」。
- **R-5** — `tests/theme-motion.browser.test.mjs`「motion R-5: …」。
- **R-6** — `tests/theme-motion.browser.test.mjs`「motion R-6: …」。
- **R-7** — `tests/participant-details.browser.test.mjs`「participant details use actual index, styles and row controller without starting terminals」（進行中の印が `step-spin` で回り、動きを減らす設定では止まること）。

## 実現

- [src/styles/motion.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/motion.css) — すべての動き
- [src/screen/room.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/room.ts) — 会話面の下の一行（`renderRoomBusy`）
- [src/screen/participants.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/participants.ts) — `rowActivity`、明滅の位相（`pulsePhase`）
