/**
 * The Quran's text and the layout of its pages, as Tanzil (https://tanzil.net) publishes them: the
 * Uthmani text (`public/quran/quran-uthmani.txt`, Tanzil Quran Text, Uthmani, version 1.1, CC BY 3.0,
 * verbatim: changing it is not allowed) and Tanzil's Quran metadata (`public/quran/quran-data.js`,
 * CC BY 3.0, verbatim): the suras' names, the 604 pages of the common 15-line Hafs mushaf by the ayah
 * each begins at, the juz', the hizb quarters and the sajdas. Both files are kept byte for byte as
 * downloaded, with their copyright notices, and only read here: nothing is written back into the text.
 */

/** A sura: its Arabic name as the metadata gives it, its number of ayat, and whether it is Meccan. */
interface Sura {
  name: string;
  ayat: number;
  meccan: boolean;
}

/** An ayah's place: its sura and its number in the sura, from 1. */
export type Place = readonly [sura: number, aya: number];

export interface Quran {
  suras: Sura[];
  /** The text of each ayah, verbatim, by sura (`text[s - 1][a - 1]`). */
  text: string[][];
  /** Where each of the 604 pages begins (page `p` at `pages[p - 1]`). */
  pages: Place[];
  /** Where each of the 30 juz' begins. */
  juz: Place[];
  /** Where each of the 240 hizb quarters begins (four to a hizb, two hizbs to a juz'). */
  quarters: Place[];
  /** The ayat with a sajda. */
  sajdas: Place[];
}

/** The shape every download is checked against. */
export const SURAS = 114;
export const AYAT = 6236;
export const PAGES = 604;

/** Splits Tanzil's text file (`sura|aya|text` lines, then its copyright block) into ayat, checking it whole. */
export function parseText(file: string): string[][] {
  const text: string[][] = [];
  let count = 0;
  for (const line of file.split("\n")) {
    const m = /^(\d+)\|(\d+)\|(.*)$/.exec(line);
    if (!m) continue;
    const [s, a] = [Number(m[1]), Number(m[2])];
    const sura = (text[s - 1] ??= []);
    if (a !== sura.length + 1) throw new Error(`quran text: ${s}:${a} out of order`);
    sura.push(m[3] ?? "");
    count++;
  }
  if (text.length !== SURAS || count !== AYAT) throw new Error(`quran text: ${text.length} suras and ${count} ayat, not ${SURAS} and ${AYAT}`);
  if (!file.includes("Tanzil Quran Text")) throw new Error("quran text: its copyright block is missing");
  return text;
}

/** One value of the metadata's arrays: a number, a string, or an array of them. */
type Value = number | string | Value[];

/**
 * The arrays in Tanzil's metadata file (`QuranData.Name = [ … ];`), read as data: numbers, strings
 * in single or double quotes, nested arrays and `//` comments. Nothing in the file is run.
 */
function parseMetadata(file: string): Record<string, Value[]> {
  const out: Record<string, Value[]> = {};
  const re = /QuranData\.(\w+)\s*=\s*\[/g;
  for (let m = re.exec(file); m; m = re.exec(file)) {
    let i = re.lastIndex;
    const stack: Value[][] = [[]];
    while (stack.length) {
      const c = file[i];
      if (c === undefined) throw new Error(`quran metadata: ${m[1]} is not closed`);
      if (c === "/" && file[i + 1] === "/") {
        i = file.indexOf("\n", i);
        if (i < 0) i = file.length;
      } else if (c === "[") {
        const a: Value[] = [];
        stack.at(-1)?.push(a);
        stack.push(a);
        i++;
      } else if (c === "]") {
        const done = stack.pop();
        if (!stack.length && done) out[m[1] ?? ""] = done;
        i++;
      } else if (c === "'" || c === '"') {
        const end = file.indexOf(c, i + 1);
        stack.at(-1)?.push(file.slice(i + 1, end));
        i = end + 1;
      } else if (/[-\d]/.test(c)) {
        const n = /^-?\d+(\.\d+)?/.exec(file.slice(i, i + 24))?.[0] ?? "";
        stack.at(-1)?.push(Number(n));
        i += Math.max(1, n.length);
      } else i++;
    }
    re.lastIndex = i;
  }
  return out;
}

/** The metadata's `[sura, aya]` list (its first entry is an empty placeholder, as the file numbers from 1). */
function places(meta: Record<string, Value[]>, name: string, n: number): Place[] {
  const list = (meta[name] ?? []).slice(1).filter((v): v is number[] => Array.isArray(v) && v.length >= 2) as number[][];
  if (list.length < n) throw new Error(`quran metadata: ${name} has ${list.length} entries, not ${n}`);
  return list.slice(0, n).map(([s, a]) => [s ?? 0, a ?? 0] as const);
}

export function quranFrom(textFile: string, metaFile: string): Quran {
  const text = parseText(textFile);
  const meta = parseMetadata(metaFile);
  // The list ends with a marker past the last sura (`[6236, 1]`).
  const suras = (meta.Sura ?? []).slice(1, SURAS + 1).map((v) => {
    const [, ayat, , , name, , , type] = v as Value[];
    return { name: String(name), ayat: Number(ayat), meccan: type === "Meccan" };
  });
  if (suras.length !== SURAS || suras.some((s, i) => s.ayat !== text[i]?.length)) throw new Error("quran metadata: the suras don't match the text");
  const q: Quran = {
    suras,
    text,
    pages: places(meta, "Page", PAGES),
    juz: places(meta, "Juz", 30),
    quarters: places(meta, "HizbQaurter", 240),
    sajdas: places(meta, "Sajda", 15),
  };
  // The page list's end marker: the ayah after the last one.
  const end = (meta.Page ?? [])[PAGES + 1];
  if (!Array.isArray(end) || end[0] !== SURAS + 1) throw new Error("quran metadata: the pages don't end after the last sura");
  return q;
}

/** Fetches the text and the metadata from `base` (a folder URL ending in `/`). */
export async function loadQuran(base: string): Promise<Quran> {
  const get = async (name: string) => {
    const r = await fetch(new URL(name, base));
    if (!r.ok) throw new Error(`${name}: ${r.status}`);
    return r.text();
  };
  const [text, meta] = await Promise.all([get("quran-uthmani.txt"), get("quran-data.js")]);
  return quranFrom(text, meta);
}
