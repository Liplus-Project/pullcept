import type { Topic, TopicSearch, FoundPost, LoggedPost, TopicRef, Participant, SeatedAccount, Account, IconName, SessionView } from "../contracts";
import { invoke } from "@tauri-apps/api/core";
import type { createParticipantDetails } from "../participant-details";
import type { createHtmlPreview } from "../html-preview";
import type { createSessionController } from "../session-controller";

export interface Dependencies {
  icon: (name: IconName) => SVGSVGElement;
  topicListEl: HTMLElement;
  topicNewEl: HTMLButtonElement;
  topicFilterEl: HTMLButtonElement;
  topicHeadingEl: HTMLElement;
  topicMenuEl: HTMLElement;
  participantDetails: ReturnType<typeof createParticipantDetails>;
  topicDeleteDialogEl: HTMLDialogElement;
  topicStopDialogEl: HTMLDialogElement;
  accounts: Account[];
  rosters: Map<string, Participant[]>;
  topics: Topic[];
  currentTopic: TopicRef | null;
  deletingTopic: Topic | null;
  stoppingTopic: Topic | null;
  awaiting: Map<string, Set<string>>;
  shownTopicId: () => string;
  status: (text: string, kind?: "info" | "error") => void;
  dayLabel: (iso: string) => string;
  fullDateTime: (iso: string) => string;
  shortTime: (iso: string) => string;
  drawTopic: (posts: LoggedPost[]) => void;
  renderRoomTitle: () => void;
  renderRoster: (topicId: string, joined: Participant[]) => void;
  htmlPreview: ReturnType<typeof createHtmlPreview>;
  sessions: ReturnType<typeof createSessionController>;
  discardView: (view: SessionView | undefined) => void;
  refreshSeats: (restoreDiagnostics?: boolean) => Promise<void>;
  showTopicTerminals: () => void;
}

export function createTopics(deps: Dependencies) {

  const topicDeleteMessageEl = document.getElementById("topic-delete-message") as HTMLElement;
  const topicDeleteSessionsEl = document.getElementById("topic-delete-sessions") as HTMLElement;
  const topicStopMessageEl = document.getElementById("topic-stop-message") as HTMLElement;
  const topicStopSessionsEl = document.getElementById("topic-stop-sessions") as HTMLElement;
  const topicStopCommitEl = document.getElementById("topic-stop-commit") as HTMLButtonElement;

  const topicSearchEl = document.getElementById("topic-search") as HTMLInputElement;

  /** Why the index could not be read, until one arrives. */
  let readFailure: string | null = null;

  /**
   * Which topics the list shows (#775): the normal ones, or the archived ones.
   * Chosen from the filter menu beside ＋, and the heading says which.
   * The screen's own state: a reload shows the normal ones again.
   */
  let showing: "normal" | "archived" = "normal";

  /**
   * What the search field's phrase found (#783), or why the search failed;
   * null while nothing is searched for, and the list is the list.
   */
  let search: { phrase: string; answer: TopicSearch | string } | null = null;

  /** Counts the searches asked for, so an answer to an earlier one is dropped. */
  let searchTurn = 0;
  let searchTimer: number | undefined;

  /**
   * True while `#topic-stop-dialog` is standing open for an archive (#775):
   * the topic is archived once its seats are stopped. Set on every open, so a
   * stale value never reaches the ✕'s own question.
   */
  let stopThenArchive = false;

  /**
   * The topics, newest first, with the current one marked.
   *
   * Newest first because that is the end a list of conversations is read from.
   * The file keeps them in the order they happened, which is the order an append
   * produces; the reversal is a reading decision rather than a storage one.
   *
   * A topic the index does not carry is not drawn as a row (#125, 決定1). A launch
   * opens a new topic and writes nothing until something is said in it, so at the
   * top of every run there is exactly one topic in the room and not in the list
   * (#115) — and this list used to put a row there for it. The row named a
   * conversation nobody had started; 新規 above the list names the place one
   * starts, which is the true thing about that state, and it is drawn as picked
   * while the room is in it (#125, AI 判断4). Without that the room would be
   * somewhere no part of the list showed, which is the fault the row was avoiding.
   *
   * Every row here is therefore a row of the index, which is what lets the
   * menu's 削除 reach the ones with no title (#125, 決定2 — see `topicRow`).
   */
  function renderTopics(): void {
    deps.topicListEl.replaceChildren();

    // Archived or not is the entry's mark and nothing else (#775). Whether the
    // room is in a topic the index carries is asked of the whole index: an
    // archived topic left open is a row of the other view, not 新規.
    const listed = [...deps.topics]
      .reverse()
      .filter((one) => (showing === "archived") === Boolean(one.archived_at));
    const current = deps.currentTopic;
    const unlisted = current !== null && !deps.topics.some((one) => one.topic_id === current.topic_id);
    deps.topicNewEl.classList.toggle("current", unlisted);
    // A launch realises its topic, so a session running in a topic the list does
    // not carry is the moment between ▶ and the launch answering. 新規 is where
    // that topic is drawn, so the mark goes there for that moment (#141).
    deps.topicNewEl.classList.toggle("running", unlisted && current !== null && runsIn(current.topic_id));
    deps.renderRoomTitle();
    deps.topicHeadingEl.textContent =
      search !== null ? "検索結果" : showing === "archived" ? "アーカイブ済み" : "トピック";

    if (search !== null) {
      renderFound(search.phrase, search.answer);
      return;
    }

    if (listed.length === 0) {
      const empty = document.createElement("li");
      empty.className = "empty";
      empty.textContent =
        readFailure !== null
          ? `トピックを読めませんでした: ${readFailure}`
          : showing === "archived"
            ? "アーカイブ済みのトピックなし"
            : "トピックなし";
      deps.topicListEl.appendChild(empty);
      return;
    }

    for (const topic of listed) deps.topicListEl.appendChild(topicRow(topic));
  }

  /**
   * What a search found, in the list's place (#783): the list's own rows, in
   * the list's order, each with the posts found in it. Archived topics are
   * among them and say so.
   *
   * Drawn from the list as it stands now, so a topic deleted or renamed since
   * the search ran is gone or renamed here too. A topic that could not be read
   * is said, apart from nothing having been found.
   */
  function renderFound(phrase: string, answer: TopicSearch | string): void {
    const say = (text: string): void => {
      const line = document.createElement("li");
      line.className = "empty";
      line.textContent = text;
      deps.topicListEl.appendChild(line);
    };
    if (typeof answer === "string") {
      say(`検索できませんでした: ${answer}`);
      return;
    }
    const topics = [...deps.topics].reverse();
    const unread = topics.flatMap((topic) => {
      const one = answer.unread.find(({ topic_id }) => topic_id === topic.topic_id);
      return one ? [`「${topicName(topic)}」を読めませんでした: ${one.reason}`] : [];
    });
    let any = false;
    for (const topic of topics) {
      const found = answer.found.find(({ topic_id }) => topic_id === topic.topic_id);
      if (!found) continue;
      any = true;
      const row = topicRow(topic);
      row.classList.add("found");
      const pick = row.querySelector(".pick") as HTMLElement;
      if (topic.archived_at) {
        const mark = document.createElement("span");
        mark.className = "archived-mark";
        mark.textContent = "アーカイブ済み";
        pick.appendChild(mark);
      }
      for (const post of found.posts) pick.appendChild(foundPost(post));
      if (found.count > found.posts.length) {
        const rest = document.createElement("span");
        rest.className = "rest";
        rest.textContent = `ほか ${found.count - found.posts.length} 件`;
        pick.appendChild(rest);
      }
      deps.topicListEl.appendChild(row);
    }
    if (!any) {
      say(
        unread.length > 0
          ? `読めたトピックには「${phrase}」を含む発言なし`
          : `「${phrase}」を含む発言なし`,
      );
    }
    for (const line of unread) say(line);
  }

  /** One post found: who and when, and the text around the phrase. */
  function foundPost(post: FoundPost): HTMLElement {
    const one = document.createElement("span");
    one.className = "found-post";
    const meta = document.createElement("span");
    meta.className = "found-meta";
    meta.textContent = `${post.speaker} ${deps.dayLabel(post.ts)} ${deps.shortTime(post.ts)}`;
    meta.title = deps.fullDateTime(post.ts);
    const text = document.createElement("span");
    text.className = "found-text";
    const hit = document.createElement("mark");
    hit.textContent = post.hit;
    text.append(post.before, hit, post.after);
    one.append(meta, text);
    return one;
  }

  /** Ask for what the field says now. An empty field is the list again. */
  async function runSearch(): Promise<void> {
    const turn = ++searchTurn;
    const phrase = topicSearchEl.value.trim();
    if (phrase === "") {
      if (search === null) return;
      search = null;
      renderTopics();
      return;
    }
    let answer: TopicSearch | string;
    try {
      answer = await invoke<TopicSearch>("room_search_topics", { phrase });
    } catch (err) {
      answer = String(err);
    }
    // The field moved on while this one was out.
    if (turn !== searchTurn) return;
    search = { phrase, answer };
    renderTopics();
  }

  /** Empty the field and put the list back. */
  function clearSearch(): void {
    window.clearTimeout(searchTimer);
    topicSearchEl.value = "";
    void runSearch();
  }

  /**
   * The search field (#783). It searches as it is typed in, after a short
   * pause, and not while an IME is still composing: half a reading is not a
   * phrase. Escape empties it.
   */
  function wireTopicSearch(): void {
    const soon = (): void => {
      window.clearTimeout(searchTimer);
      if (topicSearchEl.value.trim() === "") void runSearch();
      else searchTimer = window.setTimeout(() => void runSearch(), 200);
    };
    topicSearchEl.addEventListener("input", (event) => {
      if (!(event as InputEvent).isComposing) soon();
    });
    topicSearchEl.addEventListener("compositionend", soon);
    topicSearchEl.addEventListener("keydown", (event) => {
      if (event.isComposing || event.key !== "Escape") return;
      event.preventDefault();
      clearSearch();
    });
  }

  /**
   * Show the normal topics or the archived ones (#775). The heading says which
   * (`renderTopics`): while the archived ones are shown it is アーカイブ済み,
   * so a list of put-away topics is never read as the topics in play.
   *
   * Picking either is asking for that list, so a search standing in its place
   * is over (#783).
   */
  function showTopics(which: "normal" | "archived"): void {
    showing = which;
    clearSearch();
    renderTopics();
  }

  /**
   * The filter menu (#775), opened from ≡ beside ＋: 通常のトピック and
   * アーカイブ済み, the one shown checked. Drawn in `#topic-menu`, the topic
   * menu's element, so it closes the ways that menu does. Operations on the
   * whole list added later (an order, say) go into this same menu.
   */
  function openTopicFilterMenu(): void {
    const choice = (label: string, which: "normal" | "archived"): HTMLButtonElement => {
      const item = document.createElement("button");
      item.type = "button";
      item.setAttribute("role", "menuitemradio");
      item.setAttribute("aria-checked", String(showing === which));
      item.tabIndex = -1;
      // The check stands where the other menus' drawings stand; the unchecked
      // item keeps the column with an empty drawing, so the words line up.
      const mark = deps.icon("check");
      if (showing !== which) mark.style.visibility = "hidden";
      item.append(mark, label);
      item.addEventListener("click", () => {
        closeTopicMenu();
        showTopics(which);
      });
      return item;
    };
    const normal = choice("通常のトピック", "normal");
    const archived = choice("アーカイブ済み", "archived");
    deps.topicMenuEl.replaceChildren(normal, archived);
    deps.topicMenuEl.setAttribute("aria-label", "表示するトピック");
    deps.topicMenuEl.hidden = false;
    const at = deps.topicFilterEl.getBoundingClientRect();
    const x = Math.max(0, Math.min(at.left, window.innerWidth - deps.topicMenuEl.offsetWidth - 4));
    const y = Math.max(0, Math.min(at.bottom + 2, window.innerHeight - deps.topicMenuEl.offsetHeight - 4));
    deps.topicMenuEl.style.left = `${x}px`;
    deps.topicMenuEl.style.top = `${y}px`;
    (showing === "archived" ? archived : normal).focus();
  }

  /**
   * One row of the list: the row opens the topic, ✕ stops the seats running in
   * it, and the right-click menu holds 名前を変更, アーカイブ or 元に戻す (#775),
   * and 削除 (#773).
   *
   * ✕ is drawn only on a row with a session running in it. It used to delete
   * the topic, and the act people reached for from the list was stopping what
   * ran there: a topic is left running when the screen moves away (#141,
   * decision 2), and the list is where those topics are seen (AI 判断5). A row
   * with nothing to stop has nothing for ✕ to do, so it has no ✕.
   *
   * 削除 is in the menu on every row, a row with no title included (#125,
   * 決定2): the orphan whose file is gone (#117) and the entry a launch wrote
   * without speaking (`record_session`) are both rows someone wants gone.
   */
  function topicRow(topic: Topic): HTMLLIElement {
    const row = document.createElement("li");
    row.className = "topic";
    if (topic.topic_id === deps.currentTopic?.topic_id) row.classList.add("current");

    const pick = document.createElement("button");
    pick.type = "button";
    pick.className = "pick";

    const name = document.createElement("span");
    name.className = topic.title ? "name" : "name unnamed";
    name.textContent = topicName(topic);
    pick.appendChild(name);

    // Sessions are left running when the topic is (#141, decision 2), so a topic
    // not on the glass can be holding one — and a session nobody can see running
    // is one nobody remembers to end. The list is the one place every topic is
    // on screen at once, which is why the mark is here (AI 判断5).
    if (runsIn(topic.topic_id)) {
      row.classList.add("running");
      const mark = document.createElement("span");
      mark.className = "running-mark";
      mark.textContent = "●";
      mark.title = "セッションが走っています";
      mark.setAttribute("aria-label", "セッションが走っています");
      pick.appendChild(mark);
    }

    const when = document.createElement("span");
    when.className = "when";
    // The day only, short (#225): 今日, or 9月28日. A list of topics spans
    // months, and the day is the part that places one; the clock is on the
    // tooltip for when it is wanted.
    when.textContent = deps.dayLabel(topic.created_at);
    when.title = deps.fullDateTime(topic.created_at);
    pick.appendChild(when);

    pick.addEventListener("click", () => void openTopic(topic));
    // Renamed where it is read. The generated title is a starting point in an
    // editable field, the same thing an account's name is (#115, decision 9).
    pick.addEventListener("dblclick", (event) => {
      event.preventDefault();
      beginRename(row, topic);
    });
    row.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openTopicMenu(
        topic,
        { x: event.clientX, y: event.clientY },
        () => beginRename(row, topic),
        {
          // A normal topic is put away; an archived one is taken back out,
          // which is the only way out of the archive (#775).
          shelve: topic.archived_at
            ? { label: "元に戻す", icon: "undo", act: () => void unarchiveTopic(topic) }
            : { label: "アーカイブ", icon: "archive", act: () => void archiveTopic(topic) },
          remove: () => void openTopicDeleteDialog(topic),
        },
      );
    });

    row.appendChild(pick);
    if (stoppableIn(topic.topic_id)) row.appendChild(stopButton(topic));
    return row;
  }

  /**
   * Whether a topic holds a seat: a session running in it, or a launch into it
   * still in flight.
   *
   * The launch counts. It is about to be a running session, and a mark that
   * arrived only once the CLI had spawned would say nothing about the one
   * pressed ▶ just now in a topic that was then left.
   */
  function runsIn(topicId: string): boolean {
    return [...deps.sessions.allSeats()].some((seat) => seat.topic_id === topicId);
  }

  /**
   * Whether a topic holds a session ✕ could stop.
   *
   * Narrower than `runsIn`: a seat whose launch is still in flight has no
   * terminal yet, and the stop does not reach it (`room_stop_topic`). A ✕ over
   * a topic holding only that would ask a question and then stop nothing.
   */
  function stoppableIn(topicId: string): boolean {
    return [...deps.sessions.allSeats()].some((seat) => seat.session !== null && seat.topic_id === topicId);
  }

  /**
   * What a topic is called on the screen.
   *
   * A row the index carries with nothing said in it has no title, and the screen
   * calls it 未記入 (#125, AI 判断3) — everywhere it is named, so that a sentence
   * about it never comes out as 「」. Said rather than left blank: blank is also
   * what a row would look like if its title had failed to read.
   *
   * Not written into the index. The word is what the screen says about an empty
   * title, not a title, which is why renaming such a row opens on an empty field
   * rather than on this.
   */
  function topicName(topic: Topic): string {
    return topic.title || "未記入";
  }

  /** The ✕ on one row. It asks; `#topic-stop-dialog` is where it is answered. */
  function stopButton(topic: Topic): HTMLButtonElement {
    const stop = document.createElement("button");
    stop.type = "button";
    stop.className = "stop";
    stop.appendChild(deps.icon("close"));
    stop.title = `「${topicName(topic)}」で動いている席を止める`;
    stop.setAttribute("aria-label", `トピック「${topicName(topic)}」で動いている席を止める`);
    stop.addEventListener("click", () => void openTopicStopDialog(topic));
    return stop;
  }

  /**
   * Rename one topic in place.
   *
   * Escape and losing focus both mean 取消, Enter means 決定 — the three ways out
   * the account form has. `done` puts back what the field stood over on every
   * path, so none of them leaves half an edit applied.
   *
   * The list's rows and the title bar's heading (#469) both open this one field:
   * two places that edit one name answer the same three keys.
   */
  function renameField(topic: Topic, done: () => void): HTMLInputElement {
    const field = document.createElement("input");
    field.type = "text";
    field.className = "rename";
    field.value = topic.title;
    field.spellcheck = false;

    let settled = false;
    const cancel = (): void => {
      if (settled) return;
      settled = true;
      done();
    };
    const commit = (): void => {
      if (settled) return;
      settled = true;
      const title = field.value.trim();
      if (!title || title === topic.title) {
        done();
        return;
      }
      void invoke("room_rename_topic", { topicId: topic.topic_id, title })
        .then(() => deps.status(`トピックを「${title}」にしました。`))
        .catch((err) => deps.status(`トピック名を変えられませんでした: ${err}`, "error"))
        // The list arrives on `room-topics` when the rename lands. This redraw is
        // for the path where it did not: a field left standing over a failed
        // rename is an edit that looks like it took.
        .finally(done);
    };

    field.addEventListener("keydown", (event) => {
      if (event.isComposing) return;
      if (event.key === "Enter") {
        event.preventDefault();
        commit();
      } else if (event.key === "Escape") {
        event.preventDefault();
        cancel();
      }
    });
    field.addEventListener("blur", () => cancel());
    return field;
  }

  /** Rename one topic from its row in the list. */
  function beginRename(row: HTMLLIElement, topic: Topic): void {
    const field = renameField(topic, () => renderTopics());
    row.replaceChildren(field);
    field.focus();
    field.select();
  }

  /**
   * A topic's right-click menu (#479): 名前を変更, for the row in the list and
   * for the title bar's heading alike. `rename` is the one each place opens its
   * own field with.
   *
   * The list's row gives `row` (the title bar's heading does not): アーカイブ
   * or 元に戻す (#775) under 名前を変更, and 削除 (#773). 削除 stands apart below
   * a divider in the danger colour, as 終了 does in an account's menu: the one
   * item that cannot be taken back. It still only asks — the question is
   * `#topic-delete-dialog`.
   *
   * Its own element beside `#account-menu`, drawn the same way, because that
   * menu's state is an account's — what it marks and where Escape returns the
   * focus are a roster row's.
   */
  function openTopicMenu(
    topic: Topic,
    at: { x: number; y: number },
    rename: () => void,
    row?: {
      shelve: { label: string; icon: IconName; act: () => void };
      remove: () => void;
    },
  ): void {
    const menuItem = (label: string, icon: SVGSVGElement, act: () => void): HTMLButtonElement => {
      const item = document.createElement("button");
      item.type = "button";
      item.setAttribute("role", "menuitem");
      item.tabIndex = -1;
      item.append(icon, label);
      item.addEventListener("click", () => {
        closeTopicMenu();
        act();
      });
      return item;
    };
    const item = menuItem("名前を変更", deps.icon("edit"), rename);
    deps.topicMenuEl.replaceChildren(item);
    if (row) {
      const divider = document.createElement("div");
      divider.setAttribute("role", "separator");
      const removeItem = menuItem("削除", deps.icon("close"), row.remove);
      removeItem.classList.add("danger");
      deps.topicMenuEl.append(
        menuItem(row.shelve.label, deps.icon(row.shelve.icon), row.shelve.act),
        divider,
        removeItem,
      );
    }
    deps.topicMenuEl.setAttribute("aria-label", `トピック「${topicName(topic)}」の操作`);
    deps.topicMenuEl.hidden = false;
    const x = Math.max(0, Math.min(at.x, window.innerWidth - deps.topicMenuEl.offsetWidth - 4));
    const y = Math.max(0, Math.min(at.y, window.innerHeight - deps.topicMenuEl.offsetHeight - 4));
    deps.topicMenuEl.style.left = `${x}px`;
    deps.topicMenuEl.style.top = `${y}px`;
    item.focus();
  }

  function closeTopicMenu(): void {
    if (deps.topicMenuEl.hidden) return;
    deps.topicMenuEl.hidden = true;
    deps.topicMenuEl.replaceChildren();
  }

  /**
   * Put a topic back in the room.
   *
   * The room is told first and the posts are read second: the room decides where
   * the next post is written down, and drawing a topic the room is not in would
   * show one conversation while another was being recorded.
   *
   * Nothing is launched. A topic opens whether or not the sessions it held can be
   * resumed, and resuming one is a press of ▶ on its row afterwards (#115,
   * decision 6).
   *
   * Nothing is stopped either (#141, decision 2). The topic being left keeps its
   * sessions running and its terminals filling; what changes is which topic's
   * conversation, roster and terminals are on the glass (`enterTopic`).
   */
  async function openTopic(topic: Topic): Promise<void> {
    if (topic.topic_id === deps.currentTopic?.topic_id) return;
    try {
      await invoke("room_select_topic", {
        topicId: topic.topic_id,
        createdAt: topic.created_at,
      });
      await enterTopic({ topic_id: topic.topic_id, created_at: topic.created_at });
      deps.drawTopic(await invoke<LoggedPost[]>("room_topic_log", { topicId: topic.topic_id }));
      deps.status(`トピック「${topicName(topic)}」を開きました。`);
    } catch (err) {
      deps.status(`トピックを開けませんでした: ${err}`, "error");
    }
  }

  /**
   * Put one topic on the glass: its roster, its terminals, and its place in the
   * list. The conversation is the caller's to draw, since where it comes from
   * differs — a topic's log, or nothing for a topic just made.
   *
   * The roster is asked for rather than taken from what this screen last heard,
   * because a room made by opening its topic has had no event yet, and one heard
   * long ago may have moved while the event was missed.
   */
  async function enterTopic(topic: TopicRef): Promise<void> {
    deps.htmlPreview.clear();
    // The pane being watched in the topic being left, kept for coming back.
    const leaving = deps.shownTopicId();
    if (leaving !== "") deps.sessions.rememberSelection(leaving);
    deps.currentTopic = topic;
    deps.participantDetails.topicChanged();
    void deps.participantDetails.refresh();
    try {
      deps.renderRoster(
        topic.topic_id,
        await invoke<Participant[]>("room_participants", { topicId: topic.topic_id }),
      );
    } catch {
      // What this screen last heard of that room stands, or nothing: a roster
      // that failed to read is not a reason to leave the topic half opened.
    }
    deps.showTopicTerminals();
    renderTopics();
  }

  /**
   * Ask whether one topic is to be deleted. Nothing is deleted until answered.
   *
   * The question names what goes: the posts, and the way back into the sessions
   * that were in it. Both are gone for good — the log is not in git and nothing
   * copies it — which is why this is a dialog and not the menu item's click
   * alone (#119, 決定1から導かれること).
   *
   * The sessions running in the topic are named on their own line, and only when
   * there are any: deleting the topic ends them (#119, decision 4), and a
   * question that spoke only about the log would make a stopped session an
   * ambush. Asked of the app rather than read off `seated`, for the reason
   * `runningSeatNames` asks: the app is what would end them, and this screen's
   * copy is only as fresh as whatever last refreshed it.
   */
  async function openTopicDeleteDialog(topic: Topic): Promise<void> {
    // A question is already standing, so this one is not opened. Without it the
    // two interleave across the read below: the second click overwrites the first
    // one's topic and its sentence, then the first read returns and opens the
    // dialog carrying one topic's name over the other's sessions. `deletingTopic`
    // is cleared on every path out of the dialog, so nothing is wedged by it.
    if (deps.deletingTopic) return;
    deps.deletingTopic = topic;
    topicDeleteMessageEl.textContent =
      `トピック「${topicName(topic)}」を削除します。` +
      `発言の記録と、セッションへの戻り道が消えます。取り消せません。`;

    const running = await runningNamesInTopic(topic.topic_id);
    topicDeleteSessionsEl.hidden = running.length === 0;
    topicDeleteSessionsEl.textContent =
      running.length === 0
        ? ""
        : `${running.join("、")} のセッションも終了します。`;

    // Opened after the read, so the question is whole the first time it is on the
    // glass. A dialog that grew a line while it was open would be one the person
    // may have already answered without it.
    deps.topicDeleteDialogEl.showModal();
  }

  /**
   * The names of the accounts whose sessions are running in one topic.
   *
   * A seat carries the topic it was started into, so this is the topic's own
   * sessions and not every seat there is: an account that ran here once may be
   * running in another topic now (#119, decision 4; #141).
   *
   * On a failed read this screen's own copy stands, for the reason
   * `runningSeatNames` keeps it: a read that failed says nothing about who is
   * running, and answering "nobody" would put the person in front of a question
   * that does not mention the sessions it is about to end.
   */
  async function runningNamesInTopic(topicId: string): Promise<string[]> {
    let held: SeatedAccount[];
    try {
      held = await invoke<SeatedAccount[]>("seated_accounts");
    } catch {
      held = [...deps.sessions.allSeats()];
    }
    return held
      .filter((seat) => seat.session !== null && seat.topic_id === topicId)
      .map(
        (seat) =>
          deps.accounts.find((one) => one.id === seat.account_id)?.name.trim() || seat.account_id,
      );
  }

  /** Leave the question unanswered. Escape lands here too, by the close handler. */
  function closeTopicDeleteDialog(): void {
    deps.deletingTopic = null;
    if (deps.topicDeleteDialogEl.open) deps.topicDeleteDialogEl.close();
  }

  /** The answer that acts. */
  function confirmTopicDeleteDialog(): void {
    const topic = deps.deletingTopic;
    closeTopicDeleteDialog();
    if (topic) void deleteTopic(topic);
  }

  /**
   * Ask whether the seats running in one topic are to stop (#773). Nothing stops
   * until answered.
   *
   * Asked for the reason 終了 on a row is asked (#71): a session stopped
   * mid-answer cannot be taken back, and ✕ sits beside the click that merely
   * opens the topic. The sessions are named, read from the app as the delete's
   * question reads them (`runningNamesInTopic`).
   *
   * Nothing running by the time the app answers means the ✕ was drawn over a
   * copy that had not heard yet: no question is put, and the list is redrawn
   * so the ✕ goes too.
   */
  async function openTopicStopDialog(topic: Topic, archive = false): Promise<void> {
    // One question at a time, for the reason `openTopicDeleteDialog` gives.
    if (deps.stoppingTopic) return;
    deps.stoppingTopic = topic;
    stopThenArchive = archive;
    const running = await runningNamesInTopic(topic.topic_id);
    if (running.length === 0) {
      deps.stoppingTopic = null;
      await deps.refreshSeats();
      // Nothing left to stop, so nothing to ask before the archive either.
      if (archive) await shelveTopic(topic);
      return;
    }
    topicStopMessageEl.textContent = archive
      ? `トピック「${topicName(topic)}」をアーカイブする前に、動いている席をすべて止めます。` +
        `トピックと発言は残ります。`
      : `トピック「${topicName(topic)}」で動いている席をすべて止めます。` +
        `トピックと発言は残ります。`;
    topicStopSessionsEl.textContent = `${running.join("、")} のセッションを終了します。`;
    topicStopCommitEl.textContent = archive ? "停止してアーカイブ" : "停止";
    deps.topicStopDialogEl.showModal();
  }

  /** Leave the question unanswered. Escape lands here too, by the close handler. */
  function closeTopicStopDialog(): void {
    deps.stoppingTopic = null;
    if (deps.topicStopDialogEl.open) deps.topicStopDialogEl.close();
  }

  /**
   * The answer that acts. For an archive (#775) the seats are stopped first and
   * the topic archived after; 取消 and Escape leave both undone.
   */
  function confirmTopicStopDialog(): void {
    const topic = deps.stoppingTopic;
    const archive = stopThenArchive;
    closeTopicStopDialog();
    if (topic) void stopTopic(topic).then((stopped) => (archive && stopped ? shelveTopic(topic) : undefined));
  }

  /**
   * Stop every session running in one topic (`room_stop_topic`). The topic, its
   * posts and its terminals stay: each terminal shows its session ended, as
   * after the row's 終了, and ▶ starts it again into the same topic.
   *
   * The seats are re-read either way, which redraws the list without the ✕ and
   * the running mark. Answers whether the stop went through, so an archive
   * waiting on it (#775) is not taken over seats still running.
   */
  async function stopTopic(topic: Topic): Promise<boolean> {
    let stopped = false;
    try {
      await invoke("room_stop_topic", { topicId: topic.topic_id });
      deps.status(`トピック「${topicName(topic)}」の席を止めました。`);
      stopped = true;
    } catch (err) {
      deps.status(`トピックの席を止められませんでした: ${err}`, "error");
    }
    await deps.refreshSeats();
    return stopped;
  }

  /**
   * Archive one topic (#775), asking first only when seats run in it.
   *
   * Archiving does not stop work by itself: a topic with a session running in
   * it gets ✕'s own question (`#topic-stop-dialog`), and is archived only once
   * the person has agreed to stop its seats. 取消 archives nothing, and the
   * topic stays in the normal list. A topic with nothing running is archived
   * at once: archiving moves nothing and is taken back by 元に戻す.
   */
  async function archiveTopic(topic: Topic): Promise<void> {
    if (stoppableIn(topic.topic_id)) {
      await openTopicStopDialog(topic, true);
      return;
    }
    await shelveTopic(topic);
  }

  /**
   * Mark one topic archived (`room_archive_topic`), and follow the screen
   * where the app moved it.
   *
   * The open topic archived moves the screen where a delete moves it — a new
   * topic, drawn as `deleteTopic` draws it — since the topic left the list on
   * the glass. Its terminals stay filed under it: the topic still exists, and
   * opening it from アーカイブ済み leads back to them.
   */
  async function shelveTopic(topic: Topic): Promise<void> {
    try {
      const moved = await invoke<TopicRef | null>("room_archive_topic", { topicId: topic.topic_id });
      if (moved) {
        await enterTopic(moved);
        deps.drawTopic([]);
      }
      renderTopics();
      deps.status(`トピック「${topicName(topic)}」をアーカイブしました。`);
    } catch (err) {
      deps.status(`トピックをアーカイブできませんでした: ${err}`, "error");
    }
  }

  /**
   * Put an archived topic back among the normal ones (#775): 元に戻す, the only
   * way it comes back. The list arrives on `room-topics`.
   */
  async function unarchiveTopic(topic: Topic): Promise<void> {
    try {
      await invoke("room_unarchive_topic", { topicId: topic.topic_id });
      deps.status(`トピック「${topicName(topic)}」を元に戻しました。`);
    } catch (err) {
      deps.status(`トピックを元に戻せませんでした: ${err}`, "error");
    }
  }

  /**
   * Delete one topic.
   *
   * The app answers with the topic the room moved to, or null when the room was
   * somewhere else and did not move. Deleting the open topic leaves the room in a
   * new one, which is the state a launch already produces — an empty room, in a
   * topic not yet in the index (#119, decision 6) — so what is drawn for it is
   * what `startNewTopic` draws: no row, and 新規 picked (#125, 決定1).
   *
   * The list itself arrives on `room-topics`; this redraw is for the current
   * topic, which is this screen's own value and is not in that payload.
   *
   * The seats are re-read either way. Sessions running in the topic were ended by
   * the delete, and the panel is drawn from a copy that does not know it yet.
   *
   * The topic's terminals go with it. Their sessions were ended by the delete, and
   * a terminal filed under a topic that no longer exists is one no list row and
   * no tab could ever lead back to (#141).
   */
  async function deleteTopic(topic: Topic): Promise<void> {
    try {
      const moved = await invoke<TopicRef | null>("room_delete_topic", {
        topicId: topic.topic_id,
      });
      for (const view of [...deps.sessions.allViews()]) {
        if (view.topicId === topic.topic_id) deps.discardView(view);
      }
      if (moved) {
        await enterTopic(moved);
        deps.drawTopic([]);
      }
      // After the move, which records what the topic being left was showing.
      deps.rosters.delete(topic.topic_id);
      deps.awaiting.delete(topic.topic_id);
      deps.sessions.forgetSelection(topic.topic_id);
      renderTopics();
      deps.status(`トピック「${topicName(topic)}」を削除しました。`);
    } catch (err) {
      deps.status(`トピックを削除できませんでした: ${err}`, "error");
    }
    await deps.refreshSeats();
  }

  /**
   * Cut here: a new topic, and an empty room.
   *
   * The boundary is drawn by hand and by nothing else. Starting the app opens one
   * too, but the two are independent — one run may hold several topics, and one
   * topic may span several runs (#115, decision 1).
   *
   * The topic being left keeps running (#141, decision 2): its sessions, its
   * terminals and its room all stay, and it is reached again from the list.
   */
  async function startNewTopic(): Promise<void> {
    try {
      await enterTopic(await invoke<TopicRef>("room_new_topic"));
      deps.drawTopic([]);
      deps.status("新しいトピックを始めました。");
    } catch (err) {
      deps.status(`新しいトピックを始められませんでした: ${err}`, "error");
    }
  }

  /**
   * Say on the topic list why it has nothing to show, or stop saying it (null)
   * once the index has arrived. Kept rather than drawn once: the list is redrawn
   * for reasons that say nothing about the index, the seats among them (#713).
   */
  function topicsFailed(reason: string | null): void {
    readFailure = reason;
    renderTopics();
  }

  return { topicName, renameField, openTopicMenu, openTopicFilterMenu, renderTopics, startNewTopic, closeTopicMenu, closeTopicDeleteDialog, confirmTopicDeleteDialog, closeTopicStopDialog, confirmTopicStopDialog, topicsFailed, wireTopicSearch };
}
