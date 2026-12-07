/**
 * The Analects' text, as Project Gutenberg's eBook #23839 («論語», traditional characters, public
 * domain) gives it: `public/analects/pg23839.txt`, kept byte for byte as downloaded, its header and
 * licence with it, and only read here. Its 20 books (篇), each headed «學而第一» and so on, hold
 * numbered chapters (章) of the text with modern punctuation; a printed thread-bound edition of the
 * plain text (白文) has none, so the punctuation is left out of the characters laid on the page.
 *
 * Two things in the eBook are mended as it is read, nothing else: nine of its lines hold two chapters
 * (the second's number in the middle of the line), which are split; and seven characters it lacks,
 * rare ones left as spaces, are filled in as Chinese Wikisource's text of the Analects has them
 * (`FILLS`).
 */

/** A book (篇) of the Analects: its heading as the text gives it («學而第一») and its chapters. */
export interface Pian {
  title: string;
  /** Each chapter's text as the file has it, punctuation and all. */
  chapters: string[];
}

/** The shape the file is checked against. */
export const PIANS = 20;
export const CHAPTERS = 501;

/**
 * The characters the eBook leaves out (a space in their place), with what comes before each, as
 * Chinese Wikisource's «論語» has them: 子罕 «韞櫝而藏諸», 先進 «以為之槨» and «有棺而無槨»
 * (the first twice), 衛靈公 «莊以蒞之» (twice), 微子 «播鼗武».
 */
export const FILLS: readonly (readonly [before: string, missing: string])[] = [
  ["韞", "櫝"],
  ["以為之", "槨"],
  ["有棺而無", "槨"],
  ["莊以", "蒞"],
  ["播", "鼗"],
];

/** A chapter's text with the characters the eBook lacks filled in. */
const filled = (text: string): string => FILLS.reduce((t, [before, missing]) => t.replaceAll(`${before} `, before + missing), text);

/** Modern punctuation in the file, which a plain-text woodblock edition doesn't print. */
export const PUNCTUATION = /[：「」『』，？；。！、]/g;

/** The characters printed for a chapter: its text without the punctuation. */
export const bare = (chapter: string): string => chapter.replace(PUNCTUATION, "");

/** Reads the eBook's text between its start and end lines into its 20 books, checking it whole. */
export function parseAnalects(file: string): Pian[] {
  const start = file.indexOf("*** START OF THE PROJECT GUTENBERG EBOOK");
  const end = file.indexOf("*** END OF THE PROJECT GUTENBERG EBOOK");
  if (start < 0 || end < start) throw new Error("analects: the eBook's start and end lines are missing");
  const pians: Pian[] = [];
  for (const raw of file.slice(start, end).split("\n").slice(1)) {
    const line = raw.trim();
    const heading = /^\p{Script=Han}+第[一二三四五六七八九十]+$/u.exec(line);
    const chapter = /^(\d+)\. (.+)$/.exec(line);
    if (heading) pians.push({ title: line, chapters: [] });
    else if (chapter) {
      // The eBook's own numbers aren't used: they skip and repeat in places (述而 goes from 24 to
      // 26; 先進, 顏淵 and 陽貨 each number two chapters alike), the text itself whole.
      const pian = pians.at(-1);
      if (!pian) throw new Error(`analects: chapter ${chapter[1]} before the first book`);
      // A line holding two chapters: the next one's number in the middle («… 30. 唐…»).
      pian.chapters.push(...filled(chapter[2] ?? "").split(/ ?\d+\. ?/));
    }
  }
  const chapters = pians.reduce((n, p) => n + p.chapters.length, 0);
  if (pians.length !== PIANS || chapters !== CHAPTERS)
    throw new Error(`analects: ${pians.length} books and ${chapters} chapters, not ${PIANS} and ${CHAPTERS}`);
  for (const p of pians)
    for (const c of p.chapters) if (/[^\p{Script=Han}]/u.test(bare(c))) throw new Error(`analects: unexpected characters in ${p.title}: ${c}`);
  return pians;
}
