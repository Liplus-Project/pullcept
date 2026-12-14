# アカウント設定の保存

## 目的

アカウントの窓で書いた設定を、窓を開いたまま確かめながら保存でき、書きかけを黙って失わず、保存の途中で失敗しても同じアカウントのまま直して保存し直せるようにする。

## 要求

- **R-1 保存しても窓は残る** — 「保存」は設定の書き込みに成功しても窓を閉じない。新規作成の保存の後は、同じ ID のアカウントの編集へ移る。
- **R-2 閉じるときの確認** — 「閉じる」と Escape は、開いてから（または最後に保存に成功してから）欄を一つも操作していなければそのまま閉じる。操作していれば、アプリ内の確認（`#account-close-dialog`。`window.confirm` は使わない）で「保存して閉じる」「保存せずに閉じる」「キャンセル」を問う。操作の有無は人が欄に入力・変更したかで決め、値を元に戻しても操作したものとして問う。
- **R-3 確認の答え** — 確認の焦点は「キャンセル」に置く。確認での Escape は「キャンセル」と同じであり、窓と書きかけの欄はそのまま残る。「保存せずに閉じる」は未保存分を捨てて閉じ、「保存して閉じる」は保存に成功したときだけ閉じる（失敗すれば理由を出して窓に残る）。確認の二つのボタンは通常時の背景を透明にし、文字・枠・キーボードフォーカスを保つ。
- **R-4 保存中** — 保存しているあいだはフォームを操作できなくし、閉じる操作も止める。ボタンの文字は変えずに横へ「保存中…」を出し、成功したらそこを「保存しました」にして 3 秒で消す。
- **R-5 失敗したとき** — 失敗の理由は窓に出し、編集を続けられる。設定の書き込みに失敗した変更はアカウント一覧へ確定しない。
- **R-6 やり直しで増やさない** — キャラクター本文・画像・MCP サーバのファイルは設定とは別の書き込みである。一部が済んだ後の再試行では同じ対象を使い、新規 MCP サーバは作成済みの ID を保って重複して作らない。同じ内容の再保存は、済んだ書き込みを繰り返さない。
- **R-7 下書きで持つ** — 窓は下書きを持ち、保存に成功して初めてアカウント一覧へ確定する。欄の `change` では保存しない。アカウントの一覧の見出しの `＋` は空の窓を開くだけであり、保存するまでアカウントを作らず、保存せずに閉じれば何も残らない。

## 適用範囲

- アカウントの窓の保存と閉じる操作。窓の寸法とスイッチの並びは [アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) が持つ。各欄の設定が起動で何をするかは、起動の各ページ（[起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md)・[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) など）が持つ。

## 合格条件

- **R-1** — 新規作成で保存すると窓が開いたまま「保存しました」と出て、もう一度保存してもアカウントが二つにならない。
- **R-2** — 開いて何も触らずに閉じると確認なしに閉じ、名前を書き換えてから閉じると確認が出る。
- **R-3** — 確認で Escape を押すと確認だけが閉じ、書きかけの名前が残る。「保存せずに閉じる」の後は保存済みの名前のままである。
- **R-4** — 保存の途中は「保存中…」と出てボタンの文字は「保存」のまま、Escape でも窓は閉じない。
- **R-5** — 設定の書き込みが失敗すると理由が窓に出て、一覧の名前は前のままである。
- **R-6** — キャラクター本文や環境変数を変えて二度保存しても、その書き込みは一度だけである。
- **R-7** — `＋` で窓を開いて名前を書き、保存せずに閉じると、一覧にアカウントが増えない。

## 確認方法

- **R-1**〜**R-6** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-7** — `sidecar/test/frontend-lifecycle.test.mjs`「account cancellation rejects a pending environment read and leaves stored account unchanged」（閉じた窓の書きかけが一覧に残らないこと）。`＋` から開いて閉じる形は `tests/account-requirements.browser.test.mjs`「accounts R-8 and account-save R-7: ＋ opens a form on a free name and makes nothing until 保存, which refuses an empty one」。

## 実現

- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 保存、閉じるときの確認、保存中の表示
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — `#account-close-dialog`
