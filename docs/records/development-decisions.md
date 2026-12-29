# 開発と配布の判断の理由

コードの置き場、依存とビルドの手当て、CI について、今の形を選んだ理由と、採らなかった案を残す。何を満たすかは [CI と配布のビルド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/ci-cd.md)、置き場と手順は [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md) が正であり、このページは要求を持たない。判断が変わったら、変えた変更の中でここも書き換える。

日付や版を書いた測定と調べは、その時の値である。後の版では確かめ直していない。

## 判断を置く crate

- **`src-tauri` のテストが起動するようになっても、判断は crate に置く。** tauri-build 2.6.3 までは、GNU ターゲットのテストバイナリに manifest が付かず、起動もしなかった（`STATUS_ENTRYPOINT_NOT_FOUND`）。2.8.1 は manifest を埋め込むので起動する（[#646](https://github.com/Liplus-Project/pullcept/issues/646)）。それでも、tauri の依存の木のビルドを待つことは変わらず、これらの判断が tauri を要る理由も無い。
- **種別の移行を crate に置く。** 人が保存したアカウントを書き換える手続きで、間違えて失うのは利用者の設定である。

## Rust

- **版を固定しない。** rustc 1.100.0 で build script の `OUT_DIR` が一段深くなり（`build/<pkg>/<hash>/out`）、tauri-build 2.6.3 がその形を扱えなかった間だけ、1.99.1 に固定していた。2.8.1 は `OUT_DIR` の祖先から `build` を探すので（`src/lib.rs` の `target_dir_from_out_dir`）、どちらの形でも通る（[#646](https://github.com/Liplus-Project/pullcept/issues/646)）。

## `@xterm/addon-webgl` のパッチ

- **`postinstall` のスクリプトで書き換える。** 塗り方はアドオンの内部の関数で、xterm.js の公開の API からは差し替えられない。フォークは、版の追随と配布の手間が付いてくる。`patch-package` のような道具は依存が一つ増えるが、書き換えるのは二つのファイルの一か所ずつである。`postinstall` なら `npm ci` でも走り、CI と別の機械でも同じ状態になる。
- **目印が合わなければインストールを失敗させる。** 版を上げた時に、線が黙って戻ることが無い。新しい版の描き方を読み直してスクリプトを直すまで、その版は入らない。
- **上流で直ったら外す。** xterm.js へ報告してある（[xterm.js の #6207](https://github.com/xtermjs/xterm.js/issues/6207)、2026-10-05）。

## `src-tauri/Cargo.toml` の改行

- **このファイルだけ LF で取り出す。** Tauri CLI の書き戻しは LF で出る（`crates/tauri-cli/src/interface/rust/manifest.rs` の `rewrite_manifest`）。CRLF で取り出していた時は、中身が同じでも `git status` に `M` が出て `git pull` が止まり、`git checkout` で戻すと、動いているアプリの作り直しと再起動が起きた。
- **tauri-cli 2.11.4 で測った（2026-10-03、`npx tauri build --debug --no-bundle`）。** 属性の無い CRLF の取り出しでは、ファイルが LF に書き換わって `M` が出た。属性を置いて取り出し直すと、ビルドしてもファイルは書かれず、`git status` は空だった。属性を置いたまま CRLF のファイルが残っている時は、次の書き直しで LF になり、`git status` は空に戻った。
- **改行だけでは書き戻さない版になっても残す。** 2.13.1 は改行の違いを除いて比べるが（ソースを読んだ、[#646](https://github.com/Liplus-Project/pullcept/issues/646)）、features が設定と食い違った時の書き戻しは今も LF で出る。
