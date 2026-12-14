# アプリの二重起動

## 目的

同じデータの置き場所を使う Pullcept が2つ動いて、部屋の記録や設定を壊すことを防ぐ。

## 要求

- **R-1 同じデータには一つだけ** — 同じデータの置き場所（`app_data_dir`。`%APPDATA%\org.liplus-project.pullcept`）を使う Pullcept は、同時に一つしか動かない。インストール版・展開版・開発版のように実行ファイルの場所が違っていても、同じ Windows ユーザーの別のサインインからの起動でも同じである。一つ目が管理者として動いていて二つ目がそうでない場合も止める。
- **R-2 何も始める前に終わる** — 二つ目の起動は、窓・席・部屋・webhook・heartbeat・データの読み書きのどれも始める前に終わる。ほぼ同時に起動しても、残るのは一つである。
- **R-3 元の窓を前面に出す** — 二つ目を起動すると、動いている Pullcept の窓が前面に出る。最小化していれば戻る。横の領域に HTML のプレビューを開いているときも同じである。メッセージは出さない。
- **R-4 別の Windows ユーザーは止めない** — 別の Windows ユーザーはデータの置き場所が違うので、それぞれ起動できる。

## 適用範囲

- Windows 版。この仕組みを持たない版（0.1.6 まで）がどちらかにあるときは止められない。
- 一つ目が管理者として動いていて二つ目がそうでないとき、二つ目は終わるが、元の窓は前面に出ない。同じユーザーの別のサインインから起動したときは、元の窓は元のサインインの側にあり、二つ目を起動した側には何も出ない。
- 一つ目が終わる途中に起動した二つ目も終わる。プロセスが消えてから起動し直す。

## 合格条件

- **R-1**・**R-3** — インストール版の起動中に別の場所の `pullcept.exe` を起動すると、二つ目のプロセスは残らず、元の窓が前面に出る。最小化していたときも戻る。
- **R-2** — 二つ目の起動は、`app_data_dir` の下に何も書かない。
- **R-4** — データの置き場所が違えば、起動は止まらない。

## 確認方法

- **R-1**・**R-2** — `src-tauri` の `single_instance::requirements_tests::a_second_launch_ends_before_the_next_plugin_and_restores_the_first_window`（試験用の identifier で別のプロセスから起動し、次のプラグインに進む前に終わること。窓と `setup` はそのあとに作られる）。場所の違う実行ファイルどうし、別のサインイン、管理者としての起動は未（実機）。
- **R-3** — 同じテスト（最小化した窓が戻ること）。前面に出ることと、HTML のプレビューを開いているときは未（実機）。
- **R-4** — 同じテスト（identifier が違えば先へ進むこと）、`single_instance::requirements_tests::the_name_follows_the_data_directory_and_not_the_letter_case`。別の Windows ユーザーでの起動は未（実機）。

## 実現

- [src-tauri/src/single_instance.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/single_instance.rs) — 二つ目の見分けと終了、元の窓への知らせ
- [src-tauri/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/lib.rs) — 最初のプラグインとしての登録
