# 発言の URL とパス

## 目的

部屋の発言の本文に出てくる URL とファイルパスを、押して開けるようにする。だれでも書ける発言を押すことが、プログラムを実行することにならないようにする。

## 要求

- **R-1 URL** — `http://` と `https://`（大文字と小文字は問わない）で始まるものだけをリンクにする。ほかの scheme（`file:`・`javascript:` など）はリンクにしない。
- **R-2 パス** — Windows の絶対パスだけをリンクにする。ドライブのパス（`C:\…`、`D:/…`）と UNC（`\\server\share\…`）である。相対パスと、`\\.\`・`\\?\` で始まるものはリンクにしない。
- **R-3 始まり** — リンクは英数字の直後からは始めない（語の途中や、URL やほかのパスの中のドライブ名を別のリンクとして拾わない）。
- **R-4 終わり** — リンクは一続きの文字であり、空白の手前で終わる。パスに使えない文字（`< > " | * ? :`。URL では `< > "`）、バッククォート、和文の約物 `、。「」『』【】` でも終わる。それ以外の全角文字はパスの一部として扱う。
- **R-5 末尾の句読点** — 末尾の `. , ; : ! ? ' " * >` と `。、，．：；！？〉》」』】` はリンクに含めない。閉じ括弧 `) ） ] ］ } ｝` は、リンクの中に対になる開き括弧が無いときだけ外す。ホストの無い URL、共有名の無い UNC はリンクにしない。
- **R-6 押し方** — 押すのはマウスのクリックだけである。リンクの上で文字を選ぶドラッグでは開かない。右クリック・長押し・キーボードでの開き方は持たない。
- **R-7 開き方** — URL は既定のブラウザで、フォルダはエクスプローラーで、ファイルはその種類を開く既定のアプリで開く。
- **R-8 実行されるファイルは場所を示す** — 開くと実行されるファイル（プログラム・スクリプト・インストーラー・ショートカットなど。一覧は `crates/post-link` の `RUNS_WHEN_OPENED`）は実行せず、エクスプローラーでそのフォルダを開いてファイルを選んだ状態にする。拡張子は、名前の末尾の `.` と空白を除いてから読む。
- **R-9 開けないときは言う** — 存在しないパスは開かず、状況行に「見つかりません: <パス>」と出す。ほかの理由で開けなかったときもその理由を状況行に出す。
- **R-10 アプリの側で決め直す** — 画面のリンクの切り出しは文字の読み方であり、守りではない。押したリンクはアプリのコマンド（`open_post_url` / `open_post_path`）へ渡り、scheme、パスの形、存在するか、開くと実行されるかをそこで判定してから開く。画面の opener の権限（`opener:default`）は広げない。UNC の存在の確認は画面の処理の外で行う。
- **R-11 見た目** — リンクは `--accent` に下線で描き、ポインタを載せると下線が太くなる。長いパスは本文と同じ所で折り返す。
- **R-12 改行と空白は変えない** — リンクにする処理（`linkifyText`）は、改行と空白を元のまま返す。本文の一部を別の形で描くもの（コードの枠など）は、その外側の文字だけをこの処理へ通す。

## 適用範囲

- 会話面の発言の地の文。入力欄、コードの枠の中、会話の添付の札は対象外である。
- 空白を置かずに文を続けたパス（`C:\メモ.mdを開いて`）は、続きの文までがパスになり、押すと「見つかりません」になる。受け入れた範囲である。

## 合格条件

- **R-1** — `file:///C:/x` がリンクにならず、`HTTPS://example.com` はリンクになる。
- **R-4** — `C:\メモ.md を開いて` の `C:\メモ.md` だけがリンクになる。
- **R-5** — 「（C:\資料）」の閉じ括弧はリンクに含まれず、`…/Foo_(bar)` の括弧は含まれる。
- **R-6** — リンクの上から文字を選んでも開かない。
- **R-8** — `.exe` のパスを押すと、実行されずにエクスプローラーでそのファイルが選ばれる。
- **R-9** — 無いパスを押すと状況行に「見つかりません」が出る。
- **R-12** — リンクを含む発言の改行と連続した空白が元のまま出る。

## 確認方法

- **R-1** — `sidecar/test/post-links-ui.test.mjs`「http and https URLs are links, and the sentence's punctuation is not part of them」「no other scheme is a link, nor a path inside one」。`post-link` の `http_and_https_open_in_either_case`、`other_schemes_open_nothing`。
- **R-2** — `sidecar/test/post-links-ui.test.mjs`「drive and UNC paths are links, full-width names included」「relative paths, and what only looks like a path, are not links」。`post-link` の `drive_and_unc_paths_are_links`、`other_paths_are_not`。
- **R-3** — `sidecar/test/post-links-ui.test.mjs`「no other scheme is a link, nor a path inside one」。
- **R-4** — `sidecar/test/post-links-ui.test.mjs`「a path stops where a name cannot go on」。
- **R-5** — `sidecar/test/post-links-ui.test.mjs`「http and https URLs are links, and the sentence's punctuation is not part of them」「a closing bracket stays when it closes something in the link」。
- **R-6** — `tests/conversation-view.browser.test.mjs`「post-links R-6: …」。
- **R-7** — `post-link` の `documents_and_extensionless_names_open`、`what_is_at_the_path_decides_the_action`。
- **R-8** — `post-link` の `programs_scripts_and_shortcuts_are_shown_not_run`。
- **R-9** — `post-link` の `a_path_that_is_not_there_says_so`。
- **R-10** — `post-link` の `a_url_names_a_host_and_is_one_run_of_text`、`a_path_of_another_shape_is_refused_before_the_disk`。
- **R-11** — `tests/conversation-view.browser.test.mjs`「post-links R-11: …」。
- **R-12** — `sidecar/test/post-links-ui.test.mjs`「newlines and spaces come back as they were」。

## 実現

- [src/screen/messages.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/messages.ts) — `linkifyText`
- [src/post-links.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/post-links.ts) — リンクの切り出し（`LINK_PATTERN`・`trimLinkEnd`）
- [crates/post-link/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/post-link/src/lib.rs) — 開くかどうか・どう開くかの判定（`RUNS_WHEN_OPENED`）
- [src-tauri/src/post_link.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/post_link.rs) — `open_post_url` / `open_post_path`
