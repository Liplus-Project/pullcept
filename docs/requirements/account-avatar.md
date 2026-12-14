# アカウントの画像

## 目的

頭文字の同じアカウントでも丸印で見分けられるように、アカウントに頭文字の代わりの画像を持たせる。

## 要求

- **R-1 操作の場所** — 操作はアカウントの窓の「基本」の項目の「画像」の欄にあり、丸印の見本と「選ぶ」「外す」を並べる。「外す」は見本に画像が出ている間だけ出る。行のメニューには置かない。
- **R-2 保存で書く** — 選ぶ・外すは保存を押すまで書き込まず、保存せずに閉じると選択を捨てる。画像の書き込みは設定の保存より先に行い、失敗すれば理由を窓に出して設定を保存しない。画像と設定は別の書き込みであり、途中の失敗と再試行は [アカウント設定の保存](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-save.md) R-6 に従う。
- **R-3 128×128 の PNG 一枚** — 読み込める形式は png・jpeg・webp・gif であり（動く gif は一枚目）、それ以外は窓で断る。画面の側で中央を正方形に切り抜き、128×128 に縮めて PNG にしてからアプリへ渡す。元の画像の大きさは問わない。アプリは渡されたものが PNG であることだけを確かめて置く。
- **R-4 置き場所** — アプリのデータ置き場（`config.json` と同じ場所）の `avatars/` に、アカウント id に `.png` を付けた名前で置く。id のうち ASCII の英数字と `-`・`_` 以外のバイトは `%XX` で書き、二つの id が同じファイル名にならない。
- **R-5 設定は有無だけ** — `config.json` のアカウントが持つのは画像の有無（`avatar`）だけである。その欄を持たない設定は無しとして読む。
- **R-6 使うのはこの画面だけ** — 画像は部屋の名簿にもソケットの取り決めにも載せない。丸印はアカウント id で画像を引き、名前では引かない。アカウントを持たない話者と、画像を持たないアカウントは頭文字のままである。画面は起動時に画像を持つアカウントのファイルを一度ずつ読み、届いた時点でそれより前に描いた丸印も描き直す。
- **R-7 読めない画像** — ファイルが無い・壊れているなど読み込みに失敗した丸印は、黙って頭文字で描く。`avatar` の値は直さない。
- **R-8 削除で消す** — アカウントを削除すると、`avatar` の値によらずその画像のファイルも消す。

## 適用範囲

- アカウントの画像の保存と読み込み。丸印の寸法と描き方は [会話面の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/conversation-view.md) と [アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) R-5 が持つ。

## 合格条件

- **R-2** — 画像を選んでから保存せずに閉じると、丸印は頭文字のままである。「外す」の書き込みに失敗すると理由が出て、もう一度の保存で消える。
- **R-3** — 横長の jpeg を選ぶと、中央の正方形が 128×128 の PNG として保存される。
- **R-4** — id `mcp-a/b` のアカウントの画像が `avatars/mcp-a%2Fb.png` に置かれる。
- **R-7** — 画像のファイルを消すと、丸印が頭文字に戻り、設定の `avatar` は残る。
- **R-8** — アカウントを削除すると、その画像のファイルが無くなる。

## 確認方法

- **R-2**・**R-8** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」（「外す」の失敗と再試行、削除で画像を消すこと）。
- **R-1** — `tests/account-requirements.browser.test.mjs`「account-avatar R-1, R-3 and R-5: 画像 stands under 基本 with 外す only beside an image; a picture is handed over as its centre square, 128×128 and PNG, and the account keeps only that there is one」。
- **R-3** — `tests/account-requirements.browser.test.mjs`「account-avatar R-1, R-3 and R-5: 画像 stands under 基本 with 外す only beside an image; a picture is handed over as its centre square, 128×128 and PNG, and the account keeps only that there is one」。PNG であることの確かめは `src-tauri` の `config::requirements_tests::an_account_image_is_one_png_named_by_its_id_and_the_config_says_only_that_it_is_there`。
- **R-4** — `src-tauri` の `config::requirements_tests::an_account_image_is_one_png_named_by_its_id_and_the_config_says_only_that_it_is_there`。
- **R-5** — `src-tauri` の `config::requirements_tests::an_account_image_is_one_png_named_by_its_id_and_the_config_says_only_that_it_is_there`、`config::requirements_tests::an_old_config_reads_its_missing_fields_at_their_defaults_and_its_person_as_admin`（欄の無い設定）。
- **R-6** — `tests/account-requirements.browser.test.mjs`「account-avatar R-6 and R-7: each image is read once and drawn by account id wherever the circle already stands; a file that will not read leaves the initial and the account as it was」。
- **R-7** — `tests/account-requirements.browser.test.mjs`「account-avatar R-6 and R-7: each image is read once and drawn by account id wherever the circle already stands; a file that will not read leaves the initial and the account as it was」、`src-tauri` の `config::requirements_tests::an_account_image_is_one_png_named_by_its_id_and_the_config_says_only_that_it_is_there`。

## 実現

- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 「画像」の欄、切り抜きと縮小（`squarePng`）、保存（`settleDialogAvatar`）
- [src-tauri/src/config.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/config.rs) — 置き場所（`avatar_path`）、書き込み・読み出し・削除
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — 「画像」の欄
