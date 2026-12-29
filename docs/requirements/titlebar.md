# タイトルバー

## 目的

窓の最上段を一つの帯にまとめ、窓の操作・面の開閉・開いているトピックが何かを一か所で扱えるようにする。

## 要求

- **R-1 最上段の一段** — 窓は OS の標準の枠を持たず、画面のタイトルバーが窓の最上段に立つ。帯は一段で、地はサイドバーと同じ `--surface`、下の境は `--line` である。
- **R-2 並び** — 左端にアプリのアイコン（`src-tauri/app-icon.svg`。帯のボタンの線画と同じ大きさで、飾りとして読み上げに出さない）、右端に窓の三つのボタン（最小化・最大化／元に戻す・閉じる）を置く。間に、トピックの開閉、トピック名と人数、端末、設定、アカウントの開閉を置く。窓の名前は窓の題が持つ。
- **R-3 窓のボタン** — 三つのボタンは線画だけで描き、枠も地も持たず、カーソルの下で `--hover` が出る。帯の高さいっぱいに伸び、帯の上端と右端に接する。帯の高さは他のボタンが決め、この三つでは高くならない。閉じるだけはカーソルの下で `--close-ground` の地に `--close-ink` の線画になる（ライトとダークで同じ値）。最大化は窓が最大化している間「元に戻す」と名乗り、絵も重なった二つの四角に変わる。名前と絵は窓の大きさが変わるたびに窓へ問い直す。
- **R-4 掴んで動かす** — 帯の空いているところ（トピック名と人数、アイコンの上を含む）を掴むと窓が動き、ダブルクリックで最大化と元に戻すが入れ替わる。ボタンの上では掴まない。キーボードの Win+矢印と画面端へのスナップは標準の枠と同じ経路を通る。
- **R-5 閉じるは終了の流れを通る** — 閉じるは窓の `close` を呼び、[アプリの終了](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-quit.md) の確認を通る。問わずに壊す `destroy` は呼ばない。
- **R-6 トピック名と人数** — 帯は開いているトピックの名前と人数を出す。名前はトピックの一覧の行と同じ語で出し（題の無いトピックは「未記入」）、索引にまだ無いトピックは「新しいトピック」と出す。人数はそのトピックの部屋の名簿の人数であり、起動していないアカウントと席を取らない MCP サーバは数えない。参加者の名前は帯に出さない（[アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) が持つ）。
- **R-7 その場で名前を変える** — トピック名の上で押して離すと、その場に名前の欄が開く。押したまま数ピクセル以上引けば、帯の他の所と同じく窓が動く。欄の幅は書かれた文字の量に合わせて伸び縮みし、帯の空きを越えない。Enter で決定、Escape と欄の外を押すと取消、空のままなら変えない。「新しいトピック」は直せない。
- **R-8 右クリックの「名前を変更」** — トピック名を右クリックすると「名前を変更」のメニューが出て、選ぶと R-7 の欄が開く。メニューはアカウントの行のメニューと同じ見た目で、外を押す・Escape・窓の大きさが変わる・窓から離れる、で閉じる。
- **R-9 窓の題** — 本体の窓の題は `Pullcept` であり、設定ファイル（`src-tauri/tauri.conf.json` の `app.windows[].title`）で決まる。帯は題を描かないが、タスクバーのサムネイルと Alt+Tab は題を読む。開いているトピックやページの `<title>` で題を変えない。

## 適用範囲

- 本体の窓の帯。HTML プレビューの独立ウィンドウの帯は [HTML のプレビュー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/html-preview.md) が持つ。
- Windows 11 の最大化ボタンに重ねて出るスナップの配置の一覧は出ない（受け入れた損失）。

## 合格条件

- **R-1** — 窓に OS の標準の枠が無く、帯が最上段にある。
- **R-3** — 閉じるにカーソルを乗せると赤くなる。Win+↑ で最大化すると、ボタンが「元に戻す」に変わる。
- **R-4** — 帯をダブルクリックすると最大化と元に戻すが入れ替わる。ボタンをダブルクリックしても入れ替わらない。
- **R-5** — セッションが走っている間に閉じるを押すと、終了の確認が出る。
- **R-6** — 起動直後は「新しいトピック」と出る。人数は部屋の名簿の人数と一致し、動いている MCP サーバや起動していないアカウントを足さない。
- **R-7** — トピック名をクリックすると欄が開き、Escape で元の名前に戻る。
- **R-8** — 右クリックで「名前を変更」が出る。
- **R-9** — タスクバーのサムネイルと Alt+Tab に `Pullcept` と出て、トピックを替えても変わらない。

## 確認方法

- **R-1** — `tests/window-chrome.browser.test.mjs`「titlebar R-1: …」。標準の枠を持たないことは `sidecar/test/screen-static.test.mjs`「titlebar R-1, R-9: …」（`decorations: false`）。
- **R-2** — `tests/window-chrome.browser.test.mjs`「titlebar R-2: …」。
- **R-3** — `tests/window-chrome.browser.test.mjs`「titlebar R-3: …」。
- **R-4** — `tests/window-chrome.browser.test.mjs`「titlebar R-4: …」（`Cargo.lock` の版の Tauri の `drag.js` を読み込み、帯の空き・人数・アイコンで `start_dragging`、ダブルクリックで `internal_toggle_maximize` が呼ばれ、ボタンでは呼ばれないこと。crate が取得されていない環境では skip する）。実際の窓は CI では未（実機では 2026-10-03 に、右下の角・ダブルクリック・Win+← / Win+→ を確かめた。帯を掴んだ移動と画面端への引き寄せは確かめていない。[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)「タイトルバー」）。
- **R-5** — `tests/window-chrome.browser.test.mjs`「titlebar R-5: …」。
- **R-6** — `tests/window-chrome.browser.test.mjs`「titlebar R-6: …」。
- **R-7** — `tests/window-chrome.browser.test.mjs`「titlebar R-7: …」。
- **R-8** — `tests/window-chrome.browser.test.mjs`「titlebar R-8: …」。
- **R-9** — `sidecar/test/screen-static.test.mjs`「titlebar R-1, R-9: …」（設定ファイルの題が `Pullcept` で、`src/` が題を書き換えないこと）。OS の表示は CI では未（実機では 2026-10-03 にタスクバーのサムネイルを確かめた。Alt+Tab は確かめていない）。

## 実現

- [src/screen/titlebar.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/titlebar.ts) — トピック名と人数、名前の欄、窓のボタン
- [src/styles/titlebar.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/titlebar.css) — 帯と窓のボタンの形
- [src-tauri/capabilities/default.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/capabilities/default.json) — 窓の `close` と `destroy` の権限
- [src-tauri/tauri.conf.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/tauri.conf.json) — 窓の題、標準の枠を持たないこと（`decorations: false`）
