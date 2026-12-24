// The search over the text of every page: small enough to go through all of it at each key.

/** A page: its address, its title, and its sections as anchor, heading and text. */
export type Entry = [address: string, title: string, sections: [id: string, heading: string, text: string][]];

export type Found = { address: string; page: string; heading: string; around: string; words: string[] };

/** What a word counts for by where it stands. */
const WEIGHT = { page: 12, heading: 8, text: 1 };

export const wordsOf = (query: string): string[] => query.toLowerCase().split(/\s+/).filter(Boolean);

/** The sections that hold every word, the best first. */
export function search(entries: Entry[], query: string, most = 12): Found[] {
  const words = wordsOf(query);
  if (words.length === 0) return [];
  const found: (Found & { score: number })[] = [];
  for (const [address, page, sections] of entries) {
    const title = page.toLowerCase();
    for (const [i, [id, heading, text]] of sections.entries()) {
      const [head, body] = [heading.toLowerCase(), text.toLowerCase()];
      const scores = words.map(
        (w) =>
          (title === w ? 40 : 0) +
          weigh(i === 0 ? title : "", w, WEIGHT.page) +
          weigh(head, w, WEIGHT.heading) +
          weigh(body, w, WEIGHT.text),
      );
      if (scores.includes(0)) continue;
      const score = scores.reduce((a, b) => a + b, 0);
      found.push({
        address: i === 0 ? address : `${address}#${id}`,
        page,
        heading: i === 0 ? "" : heading,
        around: around(text, words),
        words,
        score,
      });
    }
  }
  return found.sort((a, b) => b.score - a.score).slice(0, most);
}

/** A word counts once more when it starts there as a word of its own, and hardly more when it comes often. */
function weigh(text: string, word: string, weight: number): number {
  const first = text.indexOf(word);
  if (first === -1) return 0;
  const starts = first === 0 || /[^\p{L}\p{N}]/u.test(text[first - 1] ?? "");
  const often = Math.min(3, text.split(word).length - 2);
  return weight * (starts ? 2 : 1) + often * 0.3;
}

/** The text around the first word that is in it. */
function around(text: string, words: string[]): string {
  const low = text.toLowerCase();
  const first = Math.min(...words.map((w) => low.indexOf(w)).filter((i) => i >= 0), text.length);
  const from = Math.max(0, text.lastIndexOf(" ", Math.max(0, first - 40)) + 1);
  const piece = text.slice(from, from + 150);
  return `${from > 0 ? "…" : ""}${piece}${from + 150 < text.length ? "…" : ""}`;
}
