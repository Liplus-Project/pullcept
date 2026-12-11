# 左右の面の開閉と幅

## 目的

部屋を挟む二つの面——左の「トピック」と右の「アカウント」——を、会話面を広く使いたいときに畳め、使いやすい幅に変えられるようにする。

## 要求

- **R-1 開閉のボタン** — 左の面のボタンは帯の左（アプリのアイコンの右隣）、右の面のボタンは帯の右（窓の三つのボタンの左隣）に置き、畳んだ状態でも残る。一つのボタンが開くと畳むを兼ねる。
- **R-2 同じ柄の鏡像** — 二つのボタンのアイコンは、縦線の入った角丸の四角を左右の鏡像にしたもので、縦線は自分が畳む面の側に立つ。
- **R-3 名前は固定** — 読み上げの名前は「トピックの開閉」「アカウントの開閉」で固定し、開いているかどうかは `aria-expanded` が言う。
- **R-4 畳んだ面は幅 0** — 畳んだ面は細い帯も残さない。
- **R-5 中で起きたことは失われない** — 畳むのは表示だけであり、名簿・席・トピックの索引の出来事は届き続ける。開けば最新の状態が出る。
- **R-6 開閉の保持** — 開閉の状態は押すたびに `config.json`（`panels`）へ書き、次の起動でも保たれる。この欄を持たない設定は両方とも開いた状態として読む。
- **R-7 キー** — `Ctrl+B` は左の面だけを開閉する。右の面にキーは無い。端末に焦点がある間、`Ctrl+B` は端末のものであり、面は開閉しない。
- **R-8 幅を変える** — 左の面は右の端、右の面は左の端に細いつまみがあり、ドラッグで幅を変えられる。カーソルを乗せると境の線の色になる。幅は `12rem` から `32rem` の間である。
- **R-9 幅の保持と戻し** — 決めた幅はこの窓の `localStorage` に覚える（覚えられないときも、その起動の間は効く）。読めないとき、つまみをダブルクリックしたときは既定の `16.5rem` に戻る。面を畳むと、つまみも一緒に隠れる。

## 適用範囲

- 左右の二つの面。診断面（端末）の開閉は [診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) が持つ。

## 合格条件

- **R-1** — 左の面を畳んだ後も、帯のボタンで開き直せる。
- **R-4** — 畳んだ面の場所に何も残らず、会話面が広がる。
- **R-5** — 右の面を畳んでいる間にセッションが終わると、開いたときに「終了」と出ている。
- **R-6** — 左の面を畳んで再起動すると、畳んだまま開く。
- **R-7** — 会話面に焦点があるとき `Ctrl+B` で左の面が開閉し、端末に焦点があるときは開閉しない。
- **R-8** — つまみを引くと幅が変わり、`12rem` 未満・`32rem` 超にはならない。
- **R-9** — つまみをダブルクリックすると `16.5rem` に戻る。

## 確認方法

- **R-1** — `tests/window-chrome.browser.test.mjs`「sidebars R-1: …」。
- **R-2** — `tests/window-chrome.browser.test.mjs`「sidebars R-2: …」。
- **R-3** — `tests/window-chrome.browser.test.mjs`「sidebars R-3: …」。
- **R-4** — `tests/window-chrome.browser.test.mjs`「sidebars R-4: …」。
- **R-5** — `tests/window-chrome.browser.test.mjs`「sidebars R-5: …」。
- **R-6** — `tests/window-chrome.browser.test.mjs`「sidebars R-6: …」。
- **R-7** — `tests/window-chrome.browser.test.mjs`「sidebars R-7: …」。
- **R-8**・**R-9** — `tests/participant-details.browser.test.mjs`「participant details use actual index, styles and row controller without starting terminals」（右の面のつまみのドラッグとダブルクリック）。

## 実現

- [src/main.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/main.ts) — 二つの面の開閉、`Ctrl+B`、`config.json` への保存
- [src/sidebar-resize.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/sidebar-resize.ts) — つまみ、幅の範囲と保持
- [src/styles/titlebar.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/titlebar.css)・[src/styles/layout.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/layout.css) — ボタンの鏡像と面の幅
