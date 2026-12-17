/** A part of a text: plain, a web address, or the number of an issue. */
export type TextPart =
  | { kind: "text"; text: string }
  | { kind: "url"; text: string }
  | { kind: "issue"; text: string; id: number };

/**
 * Finds web addresses and issue numbers such as #12 in a text, so that they can be links.
 *
 * The numbers of pull requests, such as in "pull request #12" and "pi-dashboard#12", are GitHub's.
 */
export function splitText(text: string): TextPart[] {
  const parts: TextPart[] = [];
  const pattern =
    /(https?:\/\/[^\s<>"]+)|(?<![\w#/&-]|\bpull requests? |\bPR )#(\d+)\b/gi;
  let end = 0;
  for (const match of text.matchAll(pattern)) {
    // A full stop or a bracket after an address isn't part of it
    const found = match[1]?.replace(/[.,;:!?)\]'"]+$/, "") ?? match[0];
    if (match.index > end) {
      parts.push({ kind: "text", text: text.slice(end, match.index) });
    }
    parts.push(
      match[1]
        ? { kind: "url", text: found }
        : { kind: "issue", text: found, id: Number(match[2]) }
    );
    end = match.index + found.length;
  }
  if (end < text.length) parts.push({ kind: "text", text: text.slice(end) });
  return parts;
}

/** Shortens GitHub addresses, such as to "pi-dashboard#61". */
export function shortUrl(url: string): string {
  const github =
    /^https:\/\/github\.com\/[^/]+\/([^/]+)\/(?:pull|issues)\/(\d+)\/?$/.exec(
      url
    );
  return github
    ? `${github[1]}#${github[2]}`
    : url.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "");
}

/** Writes a time in the reader's own time zone. */
export function formatTime(time: string): string {
  const date = new Date(time);
  return Number.isNaN(date.getTime())
    ? time
    : date.toLocaleString(undefined, {
        dateStyle: "medium",
        timeStyle: "short",
      });
}

/** Reads the time in a backup's name, such as backlog-2026-12-17T093000Z.sqlite. */
export function backupTime(name: string): string {
  const match = /(\d{4}-\d{2}-\d{2})T(\d{2})(\d{2})(\d{2})Z/.exec(name);
  return match
    ? formatTime(`${match[1]}T${match[2]}:${match[3]}:${match[4]}Z`)
    : name;
}

/** Writes a size in bytes for people. */
export function formatSize(bytes: number): string {
  return bytes < 1024 * 1024
    ? `${Math.max(1, Math.round(bytes / 1024))} KB`
    : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
