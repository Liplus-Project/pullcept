# アカウントの削除

## 目的

アカウントを消す操作を、一度押しただけでは起きず、書きかけの欄を失わずに取り消せ、部屋に居る誰かを名指せない状態を作らない形にする。

## 要求

- **R-1 確認を挟む** — 「削除」はアカウントの窓の中にあり、押すとアプリ内の確認（`#account-delete-dialog`、`window.confirm` は使わない）を窓の上に重ねて開く。答えは「取消」と「削除」であり、焦点は「取消」に置く。Escape は「取消」と同じ答えであり、取り消せば窓は開いたときのまま残る。
- **R-2 消せないアカウント** — いずれかのトピックで席を持つアカウントと、この画面の本人のアカウントは削除を拒み、問わずに理由を窓に出す。拒否は「削除」で答えたときにも読み直す。
- **R-3 MCP サーバのアカウント** — 種別 `mcp` のアカウントでは、問いの文が、設定ファイルからそのサーバを外し、動いていれば止めることを言う。削除はエントリを外してからアカウントを消し、ファイルを書けなければアカウントも消さない（[ローカル MCP サーバ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/local-mcp-servers.md) R-4）。
- **R-4 一緒に消えるもの** — アカウントを消すと、そのアカウントの端末を捨て、設定を保存し、窓を閉じ、状況行に消したことを出す。画像のファイルも消し、画像を消せなかったときはそのことを状況行に出す。

## 適用範囲

- アカウントの窓からのアカウントの削除。窓の下のボタンの並びは [アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) R-8 が持つ。

## 合格条件

- **R-1** — 「削除」を押すと確認が開き、焦点が「取消」に在る。Escape か「取消」で確認だけが閉じ、窓は残る。
- **R-2** — 起動中のアカウントで「削除」を押すと、確認は開かず理由が出る。
- **R-3** — `mcp` のアカウントの問いの文にサーバの名前が出て、削除でエントリが外れてから画像が消える。
- **R-4** — 「削除」で答えると窓が閉じ、状況行に「を削除しました。」と出て、画像の削除が呼ばれる。

## 確認方法

- **R-1**・**R-3**・**R-4** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-2** — `tests/account-requirements.browser.test.mjs`「account-delete R-2: an account seated in any topic is refused with no question, and one seated while the question stood is refused at its answer」。本人のアカウントは `tests/account-requirements.browser.test.mjs`「accounts R-5 to R-7: the person stays and stays admin, an admin and a server have no 開始, and a seated account's kind and any server's kind stand」。

## 実現

- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 拒否（`deleteRefusal`）、確認（`requestDeleteFromDialog`）、削除（`deleteFromDialog`）
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — `#account-delete-dialog`
