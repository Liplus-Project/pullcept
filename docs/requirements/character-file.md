# キャラクターの本文の編集

## 目的

アカウントが着るキャラクターの本文を、ファイルを探しに行かずにアカウントの窓で読んで直せるようにする。他の席の着ているファイルや外で変わったファイルを、知らないまま上書きしない。

## 要求

- **R-1 場所は三つの欄で決まる** — ファイルは `<作業ディレクトリ>/<.claude|.codex>/output-styles/<キャラクター>.md` である（種別 `Claude Code` は `.claude`、`Codex CLI` は `.codex`）。本文の欄（14 行。中でスクロールする）とフルパスを「キャラクター」の項目に出す。欄を持つのは `Claude Code` と `Codex CLI` だけである。作業ディレクトリの直下を開き、Codex の席が実際に読む project root（親の project や `--cd` の先）は辿らない。
- **R-2 読む** — 開いたときに読み、ファイルが無ければ空で開いてそのことを出す。種別・作業ディレクトリ・キャラクターのどれかが変われば読み直す。本文に保存していない変更があるときは読み直さず、変更が捨てられることを出して「読み直す」を置く。場所が変わったまま保存すれば、書き先が決まらないため保存を止める。キャラクター欄が空なら本文の欄は使えず、名前を書くよう出す。
- **R-3 書く** — 保存のとき、本文が変わっていればそのパスへ書き、変わっていなければ書かない。`output-styles` のフォルダーもファイルも無ければ作る。空の本文で新しいファイルは作らない。閉じるは何も書かない。削除の操作は持たない。
- **R-4 同じファイルを着ている他のアカウント** — キャラクター欄に名前を書いた他のアカウントが同じファイルを着ていれば、その名前を出し、もう一度の保存で保存する。キャラクター欄が空のアカウントは数えない。
- **R-5 Codex のフォルダーが無いとき** — 種別 `Codex CLI` の作業ディレクトリに `.codex/output-styles` が無ければ、そのことを出す。output-style がオンなら本文より先に読み込み役を設置する（[アカウントから読み込み役を用意する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-style-setup.md)）。オンでないまま（「既存の動作を維持」か「オフ」）本文を保存してフォルダーを作るときは、その作業ディレクトリの Codex の席がファイル方式になることを出し、もう一度の保存で作る。
- **R-6 外での変更** — 開いた後に他所でファイルが変わっていれば、上書きせずに止める。開いた時のバイト列の指紋と照らす。
- **R-7 frontmatter の名前** — frontmatter の `name:` がキャラクター欄と違うファイルには、そのことを出す（Claude は `name:` で選ぶため選ばれず、Codex の読み込み役はファイル名と違う `name:` で起動を止める）。
- **R-8 パスの検査** — 書き込みはアプリの側で行う。キャラクターは 128 文字以下の素のファイル名である（区切り文字・`..`・`.` で終わる名前・Windows が予約する名前・制御文字・前後の空白を含まない。Codex は [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) R-1 の文法）。作業ディレクトリは在る絶対パスであり、書き先は junction やリンクを辿っても作業ディレクトリの中に在る。在るファイルはその場で書き換え、リンクで共有されたファイルは一つのままである。
- **R-9 文字コードと大きさ** — UTF-8 であり、読めた改行の形（CRLF／LF）と BOM を保って書き戻す。UTF-8 として読めないファイルは開かない。大きさは読みも書きも 128 KiB までである。
- **R-10 効くのは次の起動から** — 保存した本文が効くのはその席の次の起動からであり、欄の下にそう書く。

## 適用範囲

- アカウントの窓の「キャラクター」の項目の本文の欄。キャラクターの選び方は [Claude Code の席のキャラクター](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-character.md) と [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) が持つ。Li+ の更新が style のファイルを上書きしないことはこのアプリの外の事実であり、このページは頼らない。

## 合格条件

- **R-1** — 種別 `Claude Code`・キャラクター `lay` のアカウントで、パスが作業ディレクトリの下の `.claude\output-styles\lay.md` と出る。`CLI（汎用）` に変えると本文の欄が消える。
- **R-2** — 本文を書き換えてからキャラクター欄を変えると、本文は残り「読み直す」が出る。
- **R-3** — ファイルの無い場所で本文を書いて保存すると、フォルダーとファイルが作られる。本文を変えずに保存すると書き込みが起きない。
- **R-4** — 同じファイルを着ている他のアカウントがあると、一度目の保存はその名前を出して止まり、二度目で書く。
- **R-6** — 開いた後に外でファイルを書き換えると、保存は止まり、外の内容が残る。
- **R-9** — CRLF と BOM のファイルを直して保存しても、CRLF と BOM が残る。

## 確認方法

- **R-1** — `character-file` の `kinds_without_a_character_file_have_none`、`the_place_is_the_three_fields`。
- **R-2** — `tests/account-requirements.browser.test.mjs`「character-file R-2: the file is read on opening and whenever its place changes, an unsaved edit is kept until 読み直す, and a save with the place moved is stopped」。
- **R-3** — `character-file` の `a_missing_file_opens_empty_and_the_first_save_makes_folder_and_file`、`an_empty_body_makes_no_new_file`、`an_unchanged_body_is_not_written`。`tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」（保存の後の二度目の保存）。
- **R-4** — `character-file` の `the_accounts_wearing_the_same_file_are_named`。窓の二度目の保存は `tests/account-requirements.browser.test.mjs`「character-file R-4 and R-10: a file others wear names them and is written at the second 保存; the form says it takes effect from the next launch」。
- **R-5** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」（読み込み役の設置が本文の書き込みより先）。
- **R-6** — `character-file` の `a_file_changed_since_it_was_opened_is_not_overwritten`。
- **R-7** — `character-file` の `the_frontmatter_name_is_read`。
- **R-8** — `character-file` の `a_name_is_one_plain_stem`、`a_codex_name_is_its_selector_grammar`、`a_working_directory_that_is_not_one_is_refused`、`a_folder_that_leads_outside_the_working_directory_is_refused`、`a_folder_linked_inside_the_working_directory_is_written_through`。
- **R-9** — `character-file` の `line_ends_and_bom_are_kept_as_the_file_had_them`、`a_file_that_is_not_utf8_is_not_opened`、`the_size_limit_holds_both_ways`。
- **R-10** — 欄の下に書くことは `tests/account-requirements.browser.test.mjs`「character-file R-4 and R-10: a file others wear names them and is written at the second 保存; the form says it takes effect from the next launch」。次の起動から効くことは未（output style を読むのは CLI で、CI に CLI は無い）。

## 実現

- [crates/character-file/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/character-file/src/lib.rs) — 場所、名前の検査、読み書き、指紋、着ているアカウント
- [src-tauri/src/character_editor.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/character_editor.rs) — 窓からの呼び出し
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 本文の欄、読み直し、二度目の保存
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — 欄の下の注記
