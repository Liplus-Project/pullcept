import type { TextPiece } from "./contracts";

/**
 * Where a link may begin, and how far it runs before its end is trimmed
 * (#349): an `http://` / `https://` URL, a drive path (`C:\…`, `D:/…`) or a
 * UNC path (`\\server\share\…`). A relative path is not a link, and no other
 * scheme is.
 *
 * A link is one run of text: it stops at whitespace, at what a path cannot
 * hold, at a backquote (a path written as code), and at the Japanese
 * punctuation that closes a phrase — 、。「」『』【】 — which a name almost
 * never carries and a sentence written straight after a path always does.
 * Other full-width characters are part of a path. Not preceded by a letter or
 * a digit, so a drive path is not found inside a word, nor inside a URL or a
 * longer path.
 */
const LINK_PATTERN =
  /(?<![\w])https?:\/\/[^\s<>"`、。「」『』【】]+|(?<![\w/\\])[a-z]:[\\/][^\s<>"|*?:`、。「」『』【】]*|(?<![\w/\\])\\\\[^\s\\/<>"|*?:`、。「」『』【】]+\\[^\s<>"|*?:`、。「」『』【】]+/gi;

/** What a link does not end on: the punctuation after it in a sentence. */
const LINK_TRAILING = new Set([...".,;:!?'\"*>。、，．：；！？〉》」』】"]);

/** A closing bracket, by the opening one it is kept with. */
const LINK_CLOSERS: Record<string, string> = { ")": "(", "）": "（", "]": "[", "］": "［", "}": "{", "｝": "｛" };

/**
 * A link with the punctuation after it taken off (#349). A closing bracket is
 * taken off only when it closes nothing in the link, so `…/Foo_(bar)` keeps its
 * own and `（C:\資料）` gives back the sentence's.
 */
function trimLinkEnd(candidate: string): string {
  let end = candidate.length;
  while (end > 0) {
    const last = candidate[end - 1];
    if (LINK_TRAILING.has(last)) {
      end--;
      continue;
    }
    const open = LINK_CLOSERS[last];
    if (!open) break;
    const kept = candidate.slice(0, end);
    if (kept.split(open).length >= kept.split(last).length) break;
    end--;
  }
  return candidate.slice(0, end);
}

/**
 * The words of a post as text and links, in order (#349): the pure half of
 * `linkifyText`. Joined back, the pieces are `text` exactly.
 */
export function linkPieces(text: string): TextPiece[] {
  const pieces: TextPiece[] = [];
  const say = (kind: TextPiece["kind"], part: string) => {
    if (!part) return;
    const last = pieces[pieces.length - 1];
    if (kind === "text" && last?.kind === "text") last.text += part;
    else pieces.push({ kind, text: part });
  };
  let from = 0;
  for (const match of text.matchAll(LINK_PATTERN)) {
    const at = match.index ?? 0;
    const link = trimLinkEnd(match[0]);
    const url = /^https?:\/\//i.test(link);
    // Trimmed down to no host, or to a server with no share, it is no link;
    // nor is `\\.\`, which names a device and not a server.
    const whole = url ? /^https?:\/\/[^/\\]/i.test(link) : !link.startsWith("\\\\") || /^\\\\(?!\.\\)[^\\]+\\[^\\]/.test(link);
    if (!whole) continue;
    say("text", text.slice(from, at));
    say(url ? "url" : "path", link);
    from = at + link.length;
  }
  say("text", text.slice(from));
  return pieces;
}
