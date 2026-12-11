# 参加者ごとの色

## 目的

会話面とアカウントの一覧で、どの参加者の行かを色で追えるようにする。同じ参加者はいつでも同じ色で出る。

## 要求

- **R-1 一つの色を各所で使う** — 参加者の色は一つであり、会話面の丸印と名前、宛先、アカウントの一覧の丸印と名前、端末タブの選択中の文字に同じ色を使う。
- **R-2 色相の梯子** — 色相は上から順に決まる。(1) 宣言：アカウントで選んだ色相、(2) 自分の accent：宣言が無く、かつ自分自身のとき（`--accent` そのものの色で描く）、(3) 名前からの導出：それ以外。到着の順では決めない。
- **R-3 明度と彩度は固定** — 宣言色と導出色は、テーマごとの共通の明度・彩度（`--speaker-l` / `--speaker-c`）で色相だけを振る（`oklch`）。値はライトで 0.54 / 0.16、ダークで 0.76 / 0.11 である。宣言できるのは色相だけである。
- **R-4 宣言は 16 色から** — 宣言は色相順の 16 色から選ぶ：紅 7.5・赤 25・朱 40・橙 55・山吹 75・黄 95・黄緑 120・緑 145・ミント 170・青緑 195・水色 222.5・青 250・藍 275・紫 300・藤 325・桃 350。「自動」（宣言しない）も選べる。
- **R-5 導出は安定し、自分の色を避ける** — 名前からの導出は名前だけから決まる（同じ名前はいつも同じ色相）。導出する色相は accent の色相（251.5 度）の前後 25 度ずつを空ける。宣言した色相は空けない。
- **R-6 オフラインでも色を保つ** — 部屋に居ないアカウントの行は色を保ったまま薄くし、灰色に落とさない。
- **R-7 ログの行の色** — ログは色を持たない。読み戻した行の色は名前から導き、画面の人の行だけはアカウントの色で描く（[画面の人の行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/own-posts.md) R-6）。

## 適用範囲

- 参加者を色で示す画面のすべての場所。リンクの色（`--accent`）や送信の色は参加者の色ではない。

## 合格条件

- **R-1** — 同じ参加者の会話面の名前とアカウントの一覧の名前が同じ色である。
- **R-2** — 色を宣言していない画面の人は accent で、宣言すると宣言した色になる。
- **R-3** — 16 色のどれを選んでも、ライトとダークの両方で読める。
- **R-5** — 再接続した参加者が同じ色で戻る。宣言していない他の参加者が accent と同じ色相で出ない。
- **R-6** — 起動していないアカウントの行が薄い同じ色で出る。

## 確認方法

- **R-1** — `tests/conversation-view.browser.test.mjs`「participant-colors R-1: one colour: …」。端末タブの選択中の文字は `tests/conversation-view.browser.test.mjs`「participant-colors R-1: the selected terminal tab's name is in the participant's colour: …」を todo として置いた（#718）。
- **R-2** — `tests/conversation-view.browser.test.mjs`「participant-colors R-2: …」。
- **R-3** — `tests/conversation-view.browser.test.mjs`「participant-colors R-3: …」。
- **R-4** — `tests/conversation-view.browser.test.mjs`「participant-colors R-4: a hue is declared: …」。宣言しない選択肢の語は `tests/conversation-view.browser.test.mjs`「participant-colors R-4: the undeclared option is called 自動: …」を todo として置いた（#717）。
- **R-5** — `tests/conversation-view.browser.test.mjs`「participant-colors R-5: …」。
- **R-6** — `tests/conversation-view.browser.test.mjs`「participant-colors R-6: …」。
- **R-7** — `tests/conversation-view.browser.test.mjs`「participant-colors R-7: …」。

## 実現

- [src/screen/base.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/base.ts) — `HUES`、`speakerColor`、名前からの導出（`hueFor`）
- [src/styles/base.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/base.css) — `--speaker-l`・`--speaker-c`
