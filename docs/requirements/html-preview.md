# HTML のプレビュー

## 目的

発言の `html` の枠を、会話を離れずに表示して読めるようにする。投稿の HTML と JavaScript が、アプリのコマンド・外部との通信・画面の本体に届かないようにする。

## 要求

- **R-1 一行のカード** — 言語名が `html` の枠は、本文ではコードを描かず、角丸のカード一行（ファイルアイコン・名前・「開く ›」。ホバーで色が変わる）だけを出す。名前は、開く行の `html` の後の文字、無ければ HTML の `<title>`（空白は一つにまとめる）、それも無ければ「HTML」である。届いただけでは開かない。
- **R-2 横の領域で開く** — カードを押すと、枠の HTML と CSS を会話の横の一つの領域に描き、見出しに同じ名前を出す。別のカードを押せば内容が切り替わる。見出しは名前・「プレビュー｜コード」の切り替え（押下状態は `aria-pressed`）・「新しいウィンドウで開く」・閉じる（× アイコン、ラベル「プレビューを閉じて会話に戻る」）を持つ。コード表示では元のコードを選択・コピーできる。表示に失敗したときは領域がコードを開いて知らせる。焦点が見出しかコード表示にある間は Escape でも閉じる。中身の表示に焦点がある間のキーは表示の側へ行くため、閉じるのは見出しの × で行う。閉じると押したカードに焦点を戻す。狭い画面では会話を覆うが、閉じるボタンから会話へ戻れる。
- **R-3 独立ウィンドウ** — 「新しいウィンドウで開く」を押すと、同じ内容を一つの独立ウィンドウで読む。独立ウィンドウが開けたと確認できてから横の領域を閉じ、開けなかった場合は横の表示とエラー文を残す。再度押しても増えず、その窓に焦点を移す。カードの切替は開いている窓も更新するが焦点を奪わず、利用者が閉じた窓を自動では開き直さない。独立ウィンドウの「メインウィンドウで開く」を押すと、独立ウィンドウを閉じ、本体の横の領域に表示して本体に焦点を移す。二つのボタンは窓のアイコンと文字を並べた同じ形である。
- **R-4 独立ウィンドウの帯** — 独立ウィンドウは標準の枠を持たず、最上段に左からファイル名・プレビュー｜コード・メインウィンドウで開く、右端に窓の三つのボタン（本体の帯に合わせた形）を並べる。窓の題は「ファイル名 - Pullcept」（名前が無ければ「Pullcept」）である。帯の空いているところで窓を動かし、ダブルクリックで最大化と元に戻すが入れ替わり、画面端への引き寄せが働く。最大化のボタンの名前と絵は窓の大きさが変わるたびに入れ替わる。注記は帯の下に置く。コード表示は元のコードを文字として出す（色分けしない）。
- **R-5 寿命** — トピックを離れると横の領域を消し、独立ウィンドウを破棄する。本体の起動・再読み込み・破棄の時にも独立ウィンドウを閉じ、前のトピックの表示を引き継がない。終了の確認を取り消した場合は本体もプレビューも残る。プレビューは保存しない。
- **R-6 残す要素** — 投稿は静的な HTML 要素と表示用の属性だけに組み直す。見出し・段落・表・リスト・レイアウト用の要素・`style` 要素とインラインの CSS を残す。URL を持つ属性・フォーム・画像・外部 CSS・`meta`/`base`・`iframe`/`object`/`embed`・SVG/MathML は残さない。リンクは表示だけである。
- **R-7 スクリプトは枠の中だけ** — インラインの classic / module の `script` とイベント属性（`on*`）は残し、枠の中でだけ動く。`src` 付きの `script`・import map・speculation rules などは落とす。`html` 要素のイベント属性は残さない。スクリプトは自分の枠の DOM だけを書き換えられ、通信・画像・フォント・フレーム・フォーム・`base` は禁止され、親や top の document には届かず、アプリのコマンドを呼べない。枠の外へも同じ起点のページへも移動できない。
- **R-8 注記** — 横の領域は見出しの下の注記で、独立ウィンドウは窓の中で、「HTML 内の JavaScript はこの表示（枠）の中だけで動き、外部との通信や外部のスクリプト・画像の読み込みはできない」ことを伝える。
- **R-9 重なるものの間は隠す** — 横の領域に重なりうるもの（開いているダイアログ、アカウントのメニュー、コードの言語の一覧）が開いている間は表示を隠し、閉じたら戻す。
- **R-10 権限を広げない** — アプリの既存の capability の権限と全体の CSP は広げない。

## 適用範囲

- 発言の `html` の枠。本文中の生の HTML は引き続き文字である（[発言の描画](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-rendering.md) R-2）。
- 部屋のフレーム・ログ・端末への配送・保存形式は変えない。
- 独立ウィンドウでも、Windows 11 の最大化ボタンに重ねて出るスナップの配置の一覧は出ない（[タイトルバー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/titlebar.md) と同じ受け入れた損失）。
- 表示の仕組み（子ビュー、CSP、ACL）は [画面の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/screen-architecture.md) が述べる。

## 合格条件

- **R-1** — `` ```html report.html `` の枠がカード「report.html」で出て、押すまで描かれない。
- **R-2** — カードを押すと横に表示され、「コード」に切り替えるとコードを選んでコピーできる。
- **R-3** — 「新しいウィンドウで開く」を二度押しても窓は一つである。
- **R-5** — トピックを切り替えると横の領域も独立ウィンドウも消える。
- **R-6** — `<img src>` や `<form>` を含む HTML の画像とフォームが出ない。
- **R-7** — 枠の中の JavaScript が自分の DOM を書き換え、`fetch` と `__TAURI_INTERNALS__.invoke` は失敗する。
- **R-9** — 設定ダイアログを開くとプレビューが隠れ、閉じると戻る。
- **R-10** — プレビューの窓と子ビューに許されたアプリのコマンドが一つも無い。

## 確認方法

- **R-1**〜**R-3**・**R-5**〜**R-9** — `tests/html-preview.browser.test.mjs`「real Chromium preview boundary and lifecycle」（ブラウザでの境界と寿命）。独立ウィンドウと子ビューの native の動きは CI では未。手で走らせる native の試験（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）では、生成・枠の中のスクリプト・invoke の拒否・使い回し・最上位の移動の拒否・破棄までが 2026-12-15 に通った（tauri 2.13.1）。
- **R-4** — `tests/html-preview-window.browser.test.mjs`「html-preview R-4: …」（四つ: 帯の並びと本体と同じ窓のボタン、帯のドラッグとダブルクリックとボタンの操作、最大化の名前と絵の入れ替わり、注記の位置とコードの文字表示）。窓の題は `src-tauri` の `html_preview::requirements_tests::the_separate_window_is_titled_after_its_file`。実際の窓の最大化・元に戻す・最小化・閉じるは CI では未（同じ native の試験で 2026-12-15 に通った）。窓の移動と画面端への引き寄せは未（実機の OS の窓）。
- **R-10** — `sidecar/test/app-command-acl.test.mjs`「no capability reaches the HTML preview's views」「no other capability grants an app command」。

## 実現

- [src/html-preview.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/html-preview.ts) — カード、横の領域、独立ウィンドウ、重なるもの（`OVERLAYS`）
- [src/html-preview-document.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/html-preview-document.ts) — 投稿の組み直し、CSP
- [src/html-preview-host.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/html-preview-host.ts)・[html-preview.html](https://github.com/Liplus-Project/pullcept/blob/main/html-preview.html) — 表示側の固定文書
- [src-tauri/src/html_preview.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/html_preview.rs) — 子ビューと独立ウィンドウ、窓の操作
