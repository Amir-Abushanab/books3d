/**
 * Book Studio's commentary sample (`?commentary`): two pages set with `commentaryPage()`, a text in
 * the middle and glosses either side and beneath it, as a page of the Talmud is laid out. The text is
 * the opening of Genesis, the glosses passages that bear on it; in English from the King James
 * Version, or (`?rtl`) in Hebrew, unpointed. Both are in the public domain.
 */

import { commentaryPage, type BookContent } from "@books3d/core";

interface Spread {
  main: string;
  inner: string;
  outer: string;
}

const ref = (r: string, t: string) => `<p><b>${r}</b> ${t}</p>`;

const ENGLISH: Spread[] = [
  {
    main: `<p><b>1</b> In the beginning God created the heaven and the earth. <b>2</b> And the earth was without form, and void; and darkness was upon the face of the deep. And the Spirit of God moved upon the face of the waters. <b>3</b> And God said, Let there be light: and there was light. <b>4</b> And God saw the light, that it was good: and God divided the light from the darkness. <b>5</b> And God called the light Day, and the darkness he called Night. And the evening and the morning were the first day.</p>`,
    inner: [
      ref(
        "John 1:1–5.",
        "In the beginning was the Word, and the Word was with God, and the Word was God. The same was in the beginning with God. All things were made by him; and without him was not any thing made that was made. In him was life; and the life was the light of men. And the light shineth in darkness; and the darkness comprehended it not.",
      ),
      ref(
        "Hebrews 11:3.",
        "Through faith we understand that the worlds were framed by the word of God, so that things which are seen were not made of things which do appear.",
      ),
      ref(
        "2 Corinthians 4:6.",
        "For God, who commanded the light to shine out of darkness, hath shined in our hearts, to give the light of the knowledge of the glory of God in the face of Jesus Christ.",
      ),
    ].join(""),
    outer: [
      ref(
        "Psalm 33:6–9.",
        "By the word of the LORD were the heavens made; and all the host of them by the breath of his mouth. He gathereth the waters of the sea together as an heap: he layeth up the depth in storehouses. Let all the earth fear the LORD: let all the inhabitants of the world stand in awe of him. For he spake, and it was done; he commanded, and it stood fast.",
      ),
      ref(
        "Psalm 104:1–2.",
        "Bless the LORD, O my soul. O LORD my God, thou art very great; thou art clothed with honour and majesty. Who coverest thyself with light as with a garment: who stretchest out the heavens like a curtain.",
      ),
      ref(
        "Proverbs 8:22–23.",
        "The LORD possessed me in the beginning of his way, before his works of old. I was set up from everlasting, from the beginning, or ever the earth was.",
      ),
      ref("Job 38:4.", "Where wast thou when I laid the foundations of the earth? declare, if thou hast understanding."),
    ].join(""),
  },
  {
    main: `<p><b>6</b> And God said, Let there be a firmament in the midst of the waters, and let it divide the waters from the waters. <b>7</b> And God made the firmament, and divided the waters which were under the firmament from the waters which were above the firmament: and it was so. <b>8</b> And God called the firmament Heaven. And the evening and the morning were the second day.</p>`,
    inner: [
      ref("Psalm 19:1.", "The heavens declare the glory of God; and the firmament sheweth his handywork."),
      ref("Psalm 148:4.", "Praise him, ye heavens of heavens, and ye waters that be above the heavens."),
      ref(
        "Jeremiah 10:12.",
        "He hath made the earth by his power, he hath established the world by his wisdom, and hath stretched out the heavens by his discretion.",
      ),
      ref(
        "Job 26:7–8.",
        "He stretcheth out the north over the empty place, and hangeth the earth upon nothing. He bindeth up the waters in his thick clouds; and the cloud is not rent under them.",
      ),
    ].join(""),
    outer: [
      ref(
        "Proverbs 8:27–29.",
        "When he prepared the heavens, I was there: when he set a compass upon the face of the depth: When he established the clouds above: when he strengthened the fountains of the deep: When he gave to the sea his decree, that the waters should not pass his commandment: when he appointed the foundations of the earth.",
      ),
      ref("Isaiah 45:7.", "I form the light, and create darkness: I make peace, and create evil: I the LORD do all these things."),
      ref("Psalm 104:2.", "Who coverest thyself with light as with a garment: who stretchest out the heavens like a curtain."),
    ].join(""),
  },
];

const HEBREW: Spread[] = [
  {
    main: `<p>בראשית ברא אלהים את השמים ואת הארץ. והארץ היתה תהו ובהו וחשך על פני תהום ורוח אלהים מרחפת על פני המים. ויאמר אלהים יהי אור ויהי אור. וירא אלהים את האור כי טוב ויבדל אלהים בין האור ובין החשך. ויקרא אלהים לאור יום ולחשך קרא לילה ויהי ערב ויהי בקר יום אחד.</p>`,
    inner: [
      ref(
        "תהלים לג",
        "בדבר ה׳ שמים נעשו וברוח פיו כל צבאם. כנס כנד מי הים נתן באצרות תהומות. ייראו מה׳ כל הארץ ממנו יגורו כל ישבי תבל. כי הוא אמר ויהי הוא צוה ויעמד.",
      ),
      ref("תהלים קד", "ברכי נפשי את ה׳ ה׳ אלהי גדלת מאד הוד והדר לבשת. עטה אור כשלמה נוטה שמים כיריעה."),
    ].join(""),
    outer: [
      ref("משלי ח", "ה׳ קנני ראשית דרכו קדם מפעליו מאז. מעולם נסכתי מראש מקדמי ארץ."),
      ref("תהלים יט", "השמים מספרים כבוד אל ומעשה ידיו מגיד הרקיע."),
      ref("תהלים קמח", "הללוהו שמי השמים והמים אשר מעל השמים."),
    ].join(""),
  },
  {
    main: `<p>ויאמר אלהים יהי רקיע בתוך המים ויהי מבדיל בין מים למים. ויעש אלהים את הרקיע ויבדל בין המים אשר מתחת לרקיע ובין המים אשר מעל לרקיע ויהי כן. ויקרא אלהים לרקיע שמים ויהי ערב ויהי בקר יום שני.</p>`,
    inner: [
      ref("תהלים יט", "השמים מספרים כבוד אל ומעשה ידיו מגיד הרקיע."),
      ref("תהלים קמח", "הללוהו שמי השמים והמים אשר מעל השמים."),
      ref("תהלים קד", "עטה אור כשלמה נוטה שמים כיריעה."),
    ].join(""),
    outer: [
      ref("תהלים לג", "בדבר ה׳ שמים נעשו וברוח פיו כל צבאם. כנס כנד מי הים נתן באצרות תהומות."),
      ref("משלי ח", "ה׳ קנני ראשית דרכו קדם מפעליו מאז. מעולם נסכתי מראש מקדמי ארץ."),
    ].join(""),
  },
];

/** The sample's pages: a title page, then the two commentary pages facing each other. */
export function commentarySample(rtl: boolean, aspect: number): BookContent {
  const spreads = rtl ? HEBREW : ENGLISH;
  const dir = rtl ? "rtl" : "ltr";
  const title = rtl ? "בראשית" : "Genesis";
  return {
    title,
    author: rtl ? "עם פירושים" : "With commentaries",
    dir,
    lang: rtl ? "he" : "en",
    pages: [
      `<h1 style="text-align:center;margin-top:30%">${title}</h1>`,
      ...spreads.map((s, i) => commentaryPage(s, { page: i + 2, dir, aspect, lang: rtl ? "he" : "en" })),
    ],
  };
}
