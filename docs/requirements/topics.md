# トピック

## 目的

トピックを会話の器として持ち、開き直せば、そこに居た CLI セッションが自分の文脈を持って戻り、続きを話せるようにする。戻れない席にも、来る前の発言を自分で読む手段と、読む理由があることを渡す。終わったトピックは消さずにしまえ（アーカイブ）、人も席も、いま進んでいる話かしまってある話かを見分けられるようにする。

## 要求

- **R-1 区切りと作成** — トピックは人が「新規」で切る。アプリの起動時は新しいトピックを開き、前のトピックを自動では開かない。新しいトピックは、最初の発言が着くか、そのトピックで席が起動した時点で索引とファイルができる。それまでは一覧に行として描かない。
- **R-2 トピックは部屋** — トピックごとに床と席を持つ。画面がトピックを切り替えても、どの部屋の床も空にせず、そこで走るセッションも止めない。同じアカウントは複数のトピックで同時に動ける。部屋はトピックを開いたときに作り、削除したときに捨てる。席の起動先は、起動を押した時点で画面に出ていたトピックである。
- **R-3 再開は会話が在るときだけ** — 席を起動するとき、そのトピックにそのアカウントのセッション id の記録があり、アカウントの種別が再開の一行を持ち、その id の会話ファイルが CLI の保存場所に在るときだけ、再開の線で起動する。どれかが欠ければ通常の起動とする。記録があるのに会話ファイルが無ければ、その場で記録を外す。見るのはファイルの有無だけで、CLI の出力も中身も読まない。種別が会話ファイルの在り処を知らないとき（`CLI（汎用）`）や、在り処を調べられないときは、在るものとして扱い、記録を外さない。
- **R-4 新しいセッションへ id を渡す** — 種別が id を渡す方法を持つとき（Claude Code の `--session-id`、起動オプションの置換子）、新しいセッションへ id を渡して記録する。持たなければ渡さない。
- **R-5 戻れなかった再開先を外す** — 再開の線で起動したセッションが、部屋の名簿に一度も現れないまま自分で終了したら、記録がまだその id のときだけ、そのトピックからその記録を外す。人が止めた終了（行の停止・トピックの席の停止・トピックの削除・アプリの終了）は数えない。外すのは戻り道だけで、トピックの項目と発言は残す。自動では起動し直さない。
- **R-6 再開の結果を人に言う** — 再開したか、記録を外して通常起動したかを画面の状況行で言う。
- **R-7 読み出しの道具** — `read_room_history` は、呼んだ席が居る部屋のトピックのそれまでの発言を古い順で返す（既定 50 件、上限 200 件、`before` に `message_id` を渡すとその手前）。結果は、これらの発言が届いたものではなく、今の宛先でもないことを明示する。この道具は発言しない。部屋は過去の発言を自分から席へ配らない。
- **R-8 来る前の発言があることを席に伝える** — そのトピックに既に発言が在り、かつ起動が再開の線に入らなかった席には、`instructions` のさかのぼりの一行を「来る前の発言がある」形に替えて伝える。件数は伝えず、アプリが代わりに読み出しを呼ぶこともしない。
- **R-9 トピックの削除** — トピックは一覧の行の右クリックのメニューから消せる（題の無い行も、走っているセッションを持つトピックも）。消す前に必ず確認のダイアログを出し、走っているセッションがあれば止まることを述べる。消すときは、そのトピックで起動した席を止め、トピックのファイル・添付・印・作業記録を消し、最後に索引の項目を消し、部屋を捨てる。捨てた部屋に繋がったまま残る接続の投稿と読み出しには、理由を返す。開いているトピックを消したら、新しいトピックへ移る。
- **R-10 題** — 題は最初の発言の冒頭から一度だけ作り、後から手で変えられる。既に名前のあるトピックの名前を最初の発言で上書きしない。
- **R-11 別トピックを読む** — `read_room_history` は任意の `topic`（トピックの ID）を受け、名指したトピックのそれまでの発言を R-7 と同じ形で返す。名指さなければ R-7 のとおり自分のトピックを読む。読み取りだけであり、名指したトピックへ着席せず、その部屋を開かず、投稿もしない。読めるのは索引に在るか、この実行で開いているトピックだけで、それ以外の名前と、どの部屋にも着いていない接続には理由を返す。`list_room_topics` はトピックごとに ID・題・最終発言日時・件数だけを返し（R-15 で頼んだときはアーカイブ状態も）、本文は返さない。並びは新しい順で、呼んだ席のトピックに印を付ける。発言の無いトピックは最終発言日時を持たず、ファイルを読めないトピックは一覧に残して「件数は読めない」と言い、0 件とは言わない。どちらもセッションが呼んだときだけ動き、アプリは代わりに呼ばない。
- **R-12 会話が移ったら記録も移る（#725）** — Claude Code の席の会話が別の id へ移ったら（[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) R-13）、そのトピックのその席の記録を移った先の id に替える。次の起動は移った先の会話から再開する。
- **R-13 トピックの席を止める（#773）** — トピックで走っている席は、一覧の行の `✕` からまとめて止められる。止める前に必ず確認のダイアログを出す。止めるのはそのトピックで起動して走っている席だけで、トピックのファイル・索引の項目・部屋・セッション id の記録は残す。後で起動すれば記録どおり再開の線に入る。
- **R-14 アーカイブ（#775）** — トピックは一覧の行の右クリックのメニューからアーカイブでき、「元に戻す」で通常へ戻せる（[トピックの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topic-list.md) R-14・R-15）。アーカイブは索引の項目に `archived_at`（RFC 3339）を付けるだけで、トピックのファイル・添付・印・作業記録・セッション id の記録・部屋を動かさず消さない。`archived_at` の無い項目は通常のトピックである。アーカイブは席を止めない。止めるのは確認のダイアログで同意したときだけである。アーカイブ済みのトピックにも発言は書かれ、読み出しも今までどおり答える。印は「元に戻す」でだけ外れ、発言が届いても外れない。開いているトピックをアーカイブしたら、削除と同じく新しいトピックへ移る。アーカイブは完了の印ではない。
- **R-15 席から見たアーカイブ（#775）** — `list_room_topics` はアーカイブ済みのトピックを外して返す。任意の `include_archived` に true を渡したときだけ含め、そのとき各トピックにアーカイブ状態（アーカイブした日時、通常なら null）を付ける。`read_room_history` で読んだトピックがアーカイブ済みなら、返答の先頭でそう言い、アーカイブは完了の印ではなく、そこで話していた作業が終わったかは issue で確かめることを添える。webhook の通知の扱いは変えない（席を止めたトピックには届かない）。
- **R-16 語句で探す（#783）** — 画面から、索引に在るすべてのトピック（アーカイブ済みを含む）の発言の本文を語句で探せる。語句は本文のどこに在っても当たる部分一致で、前後の空白は落とし、英字の大文字と小文字は区別しない。`%`・`_`・`\` は文字として扱う。索引や写しは作らず、トピックのファイルを順に読む。読むだけであり、部屋を開かず、着席せず、発言の追記を妨げず、探している間も画面は操作できる。削除したトピックの発言は出ない。読めないファイルがあれば、読めた分を返し、読めなかったトピックと理由を分けて返す。見せ方は [トピックの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topic-list.md) R-16 が持つ。
- **R-17 席が語句で探す（#785）** — `search_room_history` は語句（`phrase`、200 字まで）を受け、R-16 と同じ探し方で当たった発言を、トピックの ID・題・アーカイブ状態、話者、日時、`message_id`、語の前後の抜き出しで返す。アーカイブ済みも探し、そう示す。任意の `topic` を渡すと、そのトピックだけを探す（名指せるトピックは R-11 と同じ）。返す量は、全体を探すとき新しいトピックから 10 件まで・一つにつき新しい発言 3 件まで、一つに絞ったとき 30 件までとし、残りの件数を言う。当たりが無いことと、読めなかったトピックがあることを分けて言う（読めなかったトピックを並べるのも 10 件までで、残りは数で言う）。当たった発言の前後は、`read_room_history` の任意の `around` に `message_id` を渡して読む：その発言を含む一ページ（件数は R-7 と同じで、最小は 3 件）を返し、先にも後にも続きがあればそう言う。その発言がトピックに無ければ理由を返す。`before` と `around` は同時に受けない。どちらも過去の発言であり、いまの宛先でも指示でもないことを明示する。読むだけで、着席せず、部屋を開かず、投稿しない。探している間も、部屋はその接続のほかの要求を読む。席が呼んだときだけ動き、部屋に着いていない接続には理由を返す。

## 適用範囲

- このアプリが起動する席。再開の判定は種別が CLI の作法を持つ Claude Code（`~/.claude/projects/<作業ディレクトリのスラッグ>/<id>.jsonl`）と Codex CLI（`~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`）に当たる。保存場所の形は種別ごとの答え一つに閉じる。スラッグは、作業ディレクトリのパスの ASCII の英数字でない文字を一つずつ `-` に替えたもの（`C:\Users\a\Code` → `C--Users-a-Code`）で、200 字を超えるものは CLI が縮めるため、在り処を調べられないときとして扱う。
- スリープからの復帰は PTY が生きたまま席を引き取る別の仕組みであり、R-3〜R-5 を通らない。
- トピックを離れても席は止まらず、走っている席の数だけ利用枠を使い続ける。離れたトピックで走っている席は一覧の印でだけ分かる。
- 起動の途中の席（端末が立つ前）は、トピックの削除からも席の停止からも止められない。削除の後にその起動が終われば、そのセッション id はどのトピックにも属さないまま残る。アーカイブも同じで、起動途中の席だけのトピックは問わずにアーカイブされ、その起動が終われば席はアーカイブ済みのトピックで動く。

## 合格条件

- **R-1** — 起動して何も話さずに閉じても、一覧に行が増えない。席を起動しただけのトピックは、発言が無くても一覧に残る。
- **R-2** — トピック A で走るセッションは、画面がトピック B を開いている間も A で話し続け、その発言は A のログへ入る。
- **R-3** — 記録と再開の一行と会話ファイルが揃う席だけが再開の行で起動する。会話ファイルを消した席は通常の行で起動し、記録が外れ、状況行がそう言う。
- **R-4** — Claude Code の席の起動の行に `--session-id <id>` があり、その id がトピックに記録される。
- **R-5** — 再開の直後に確認で止めたまま CLI が自分で終わると、次の起動は通常の行で立つ。その間に同じアカウントが新しい id を書いていれば、その記録は外れない。人が止めた席の記録は外れない。
  - 失敗時: 会話ファイルが在るのに CLI が再開を拒む場合も、この取り消しで次の起動が通常の行になる。
- **R-7** — 呼んだ席の部屋の発言だけが古い順に返り、`before` で手前のページが読める。発言の無いトピックでは「何も言われていない」と返る。
- **R-8** — 発言のあるトピックへ通常起動した席の `instructions` だけが「来る前の発言がある」形になる。
- **R-9** — 確認で取り消すと何も消えない。消すと、そのトピックの席が止まり、ファイル・添付・印・作業記録・索引の項目が消え、他のトピックのものは残る。
  - 失敗時: 途中で失敗すると「項目は在るがファイルが無い」状態が一覧に残り、押し直せば消える。索引の項目だけを消してファイルを残すことはしない（次の読み出しで復活するため）。
- **R-10** — 最初の発言の冒頭が題になり、先に手で付けた名前は変わらない。
- **R-11** — 別のトピックを名指した読み出しはそのトピックの発言を返し、そのトピックの部屋も名簿も変わらない。知らない名前と、部屋に着いていない接続には理由が返る。一覧の各項目は四つの欄だけを持ち（アーカイブ済みを頼んだときはアーカイブ状態を加えた五つ）、発言の本文を含まない。いずれも床に何も置かない。
- **R-13** — 確認で取り消すと何も止まらない。決定すると、そのトピックで走っている席だけが止まり、トピックは一覧に残り、他のトピックの席は止まらない。
- **R-14** — アーカイブしたトピックのファイル・添付・セッション id の記録は元の場所に残り、索引の項目に日時が付く。元に戻すと日時が外れる。アーカイブ済みのトピックに発言が届いても印は外れない。開いているトピックをアーカイブすると新しいトピックへ移り、アーカイブしたトピックの部屋と発言は残る。
- **R-15** — `list_room_topics` を引数なしで呼ぶとアーカイブ済みのトピックが出ない。`include_archived: true` で呼ぶと出て、アーカイブ済みの行に日時、通常の行に null が付く。アーカイブ済みのトピックの `read_room_history` は先頭にその旨と、完了の印ではないことが出る。通常のトピックには出ない。
- **R-16** — 日本語の語句が文の途中に在っても当たる。`100%` で探すと `100%` を含む発言だけが当たる。アーカイブ済みのトピックは当たり、削除したトピックは当たらない。壊れたファイルが一つあっても、ほかのトピックの当たりが返る。
- **R-17** — 過去のトピックの語句で探すと、当たった発言が `message_id` 付きで返り、それを `around` に渡すとその発言と前後が古い順に返る。アーカイブ済みのトピックの当たりにはアーカイブ済みと出る。上限を超えた分は件数で出る。当たりが無ければ無いと返り、読めないトピックがあれば別に出る。床に何も置かない。

## 確認方法

- **R-1** — `topic-index` の `a_title_is_the_first_line_collapsed_and_cut`（題の作り方）。最初の発言までファイルも行も無いこと、起動が新しいトピックを開くことは `src-tauri` の `room::floor_log_requirements_tests::a_topic_is_written_down_by_its_first_post_and_a_launch_opens_a_new_one`。席の起動で索引ができることは未（CI で CLI の席を起動しない）。
- **R-2** — `src-tauri` の `room::floor_log_requirements_tests::opening_another_topic_leaves_the_first_room_as_it_was`。起動先が押した時点のトピックであることと、削除で部屋を捨てることは未（画面と席の起動を通す操作で、CI では走らない）。
- **R-3** — `mcp-config` の `the_transcript_of_a_session_sits_under_the_slug_of_its_directory`、`a_directory_too_long_to_spell_out_names_no_transcript`、`the_transcript_a_kind_names_is_the_layout_of_the_cli_it_names`、`the_resume_line_of_a_kind_names_where_the_id_goes`、`explicit_native_resume_and_missing_transcript`。起動時に再開の線を選び、会話ファイルの無い記録を外し、在り処を知らない種別では外さないことは `src-tauri` の `session::resume_requirements_tests::a_launch_resumes_only_a_conversation_that_is_there_and_drops_a_record_that_is_not`。
- **R-4** — `mcp-config` の `the_claude_code_kind_hands_over_the_session_id_itself`、`a_session_id_is_substituted_wherever_the_account_wrote_it`、`options_with_no_placeholder_declare_no_session_id`、`options_naming_the_placeholder_declare_a_session_id`。
- **R-5** — `topic-index` の `forgetting_a_session_leaves_the_topic_and_the_other_accounts`、`forgetting_takes_only_the_id_it_was_told_about`。終了の観測から外すまでは未（再開で起動した CLI が名簿に現れずに終わることを CI で起こせない）。
- **R-6** — 未（再開を含む席の起動を CI で行わない）。
- **R-7** — `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」（読み出しの往復と `request_id` による対応）。件数の既定と上限は `src-tauri` の `room::requirements_tests::a_pull_pages_fifty_by_default_and_two_hundred_at_most`。
- **R-8** — `sidecar/test/round-trip.test.mjs`「a session seated in a topic that already holds posts is told so」、`mcp-config` の `the_unseen_history_flag_is_written_only_for_a_seat_that_has_one`、`topic-index` の `a_topic_with_posts_is_told_from_one_without_them`。
- **R-9** — `topic-index` の `deleting_takes_the_file_and_the_entry_together`、`refuses_an_id_that_is_not_one_file_name`（一つのファイル名でない id を断ること）、`removing_only_the_entry_lets_the_next_read_resurrect_the_topic`、`deleting_one_topic_leaves_the_others_where_they_were`、`deleting_an_entry_whose_file_is_missing_is_not_a_failure`、`deleting_a_topic_takes_its_attachments_and_only_its_own`、`deleting_a_topic_takes_its_mailboxes_and_only_its_own`、`topic_delete_takes_only_its_work_journal`、`deleting_takes_the_sqlite_file_and_every_old_jsonl`。確認のダイアログ（題の無い行、走っているセッションの名前）は `tests/topic-list.browser.test.mjs`「topic-list R-7 to R-9: …」。席の停止と、開いているトピックを消したときの移り先は未（CI で席を起動しない）。
- **R-10** — `topic-index` の `a_title_is_the_first_line_collapsed_and_cut`、`src-tauri` の `room::floor_log_requirements_tests::a_name_given_by_hand_is_not_taken_by_the_first_post`。
- **R-11** — `src-tauri` の `room::cross_topic_requirements_tests::a_pull_reads_another_topic_only_by_name_and_seats_nothing_there`（読む先の決め方、知らない名前、部屋に着いていない接続、着席しないこと）、`room::cross_topic_requirements_tests::the_topic_list_names_id_title_last_post_and_count_only`（一覧の欄）。件数と最後の発言は `topic-index` の `a_summary_counts_the_posts_and_names_the_last_one_said`。サイドカーの `topic` の送り方・一覧の書き方・自分のトピックの印・床に何も置かないことは `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。Codex の席の承認は `mcp-config` の `codex.rs` のテスト（`list_room_topics` の `approval_mode`）。ファイルを読めないトピックの言い方は未。
- **R-12** — `src-tauri` の `claude_limit::requirements_tests::a_seat_that_goes_on_in_a_copy_is_read_there_and_comes_back_there`、`claude_limit::requirements_tests::a_move_made_while_the_seat_is_starting_outlives_the_launchs_own_record`。
- **R-13** — `tests/topic-list.browser.test.mjs`「topic-list R-7 to R-9: …」（`✕` を走っている行にだけ出すこと、確認のダイアログ、取消では止めず決定でそのトピックの停止を呼ぶこと）。席が実際に止まりトピックが残ることは未（CI で席を起動しない）。
- **R-14** — `topic-index` の `archiving_marks_the_entry_and_moves_nothing`、`archiving_is_set_and_cleared_by_hand_only`、`an_entry_without_the_mark_is_a_normal_topic`。開いているトピックのアーカイブで画面が移り部屋と発言が残ることは `src-tauri` の `room::cross_topic_requirements_tests::archiving_the_open_topic_moves_the_screen_and_keeps_the_topic`。確認のダイアログと停止の順は `tests/topic-list.browser.test.mjs`「topic-list R-14 and R-15: …」。発言が届いても印が外れないことを直接見るテストは未（発言の書き込みは `archived_at` に触れず、外す道は `TopicIndex::unarchive` だけである）。
- **R-15** — `src-tauri` の `room::cross_topic_requirements_tests::an_archived_topic_is_listed_only_when_asked_and_its_pull_says_so`（一覧の絞り込みと状態、読み出しの印）。サイドカーの `include_archived` の送り方・引数の検査・一覧と読み出しの書き方は `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。
- **R-16** — `topic-index` の `a_search_finds_a_phrase_anywhere_newest_first_and_counts_the_rest`、`a_search_takes_wildcards_as_characters`、`an_excerpt_is_cut_on_both_sides_of_the_phrase`、`a_search_tells_an_unreadable_file_from_nothing_found`、`the_first_posts_of_a_topic_go_in_while_it_is_read`（探している間の追記）。アーカイブ済みと削除したトピック、読めなかったトピックを分けることは `src-tauri` の `room_log::requirements_tests::a_search_covers_archived_topics_and_names_the_ones_it_could_not_read`。探している間に画面が操作できることは未（画面のスレッドの外で走らせることは、コードの読みで確かめる）。
- **R-17** — 探す範囲・一つに絞ること・読めなかったトピック・空と長すぎる語句は `src-tauri` の `room_log::requirements_tests::a_search_covers_archived_topics_and_names_the_ones_it_could_not_read`、上限と残りの件数は `room_log::requirements_tests::a_seats_search_is_bounded_and_counts_what_is_left`。`around` のページは `room::requirements_tests::a_page_around_a_post_holds_it_and_what_came_before_and_after`、答えの形は `room::requirements_tests::a_search_answer_carries_its_result_or_its_reason`。`message_id` は `topic-index` の `a_search_finds_a_phrase_anywhere_newest_first_and_counts_the_rest`。名指せるトピックと、部屋に着いていない接続は R-11 のテスト（同じ `history_topic` を通る）。サイドカーの送り方・引数の検査・書き方・床に何も置かないことは `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」。Codex の席の承認は `mcp-config` の `codex.rs` のテスト。実際の席から探して前後を読むことは未（実機で確かめ、issue #785 に残す）。

## 実現

- [crates/topic-index/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/topic-index/src/lib.rs) — 索引、発言の有無、件数と最後の発言（`summary`）、記録の取り消し、削除、アーカイブの印（`Topic::archived_at`）、語句で探す（`search`）
- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — 種別ごとの再開の一行・id の渡し方・会話ファイルの場所（`Cli::transcript_path`）、`PULLCEPT_UNSEEN_HISTORY` の書き込み
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動の解決、再開先の取り消し
- [src-tauri/src/room.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room.rs) — トピックごとの部屋、読み出し（`history`、別トピックの `topic`）、一覧（`topics`）、トピックの席の停止（`room_stop_topic`）、アーカイブ（`room_archive_topic`）、読み出しの印（`with_archive_mark`）、発言の前後のページ（`history_around`）、席の検索（`search`）
- [src-tauri/src/room_log.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/room_log.rs) — トピックの削除、席向けの一覧（`topic_listings`）、アーカイブの書き込み（`set_archived`）と元に戻す（`room_unarchive_topic`）、全トピックの検索（`room_search_topics`、席向けは `seat_search`）
- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `read_room_history`（`topic`、`around`、アーカイブ済みの一行）、`list_room_topics`（`include_archived`）、`search_room_history`、さかのぼりの一行
- [src/screen/topics.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/topics.ts) — 一覧、削除の確認、アーカイブと元に戻す、検索
