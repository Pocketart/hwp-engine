# How we write

**All documentation is in English**, in **ASD-STE100 Simplified Technical English (STE)** at about 70 to 80 percent. The
owner requires this. Many readers are not native speakers, and agents read these texts each time they work.

**Where it applies:** documents, new code comments, commit messages, pull requests, reports, and the output of scripts.

**Where it does not apply:** quotations, licences, notices of other people, the text of sample documents, and Korean
comments in source files that rhwp also changes. Do not translate these comments, because each translated line makes the
next merge more difficult.

## The rules

1. **Write short sentences.** An instruction has 20 words or fewer. A description has 25 words or fewer.
2. **Write one idea in each sentence.** Write one instruction in each sentence.
3. **Use the active voice.** Say who does it: "The engine breaks the page", not "The page is broken".
4. **Start an instruction with the verb:** "Run the tests." Do not write "The tests should be run."
5. **Use simple tenses:** "The row moves to the next page." Do not write "The row will have been moved."
6. **Use one word for one thing.** Do not change the word to make the text more interesting. See [Words](#words).
7. **Put the condition first:** "If the row is higher than the page, divide it."
8. **Put the result or the instruction first, then the reason.** Leave out a reason that is clear.
9. **Do not write more than three nouns in a row.** Write "the height of a row in a table", not "the table row height
   value".
10. **Keep the small words:** "the", "a", "that". Do not write contractions such as "don't".
11. **Do not use idioms, jokes or metaphors.** Do not use semicolons.
12. **Use a list** for three or more items or steps. Use a table to compare.
13. **Keep a paragraph to six sentences.** The first sentence says what the paragraph is about.

## Keep it short

- A document says what is true now. Git keeps the history. Delete text about how we got there.
- Write each fact in one place, and link to it from other places.
- Do not explain what the reader can see in the code.
- Do not write about a problem that a reader cannot have.
- Before you add a paragraph, look for one that you can replace.
- If a document has more than 3,000 words, split it, or delete a part. Descriptions of a file format can be longer.

## What the other 20 to 30 percent allows

- Technical names and technical verbs: "commit", "merge", "parse", "render".
- Words that are not in the STE dictionary, if a reader with basic English knows them.
- A longer sentence, if two short ones are more difficult to understand.
- The passive voice, if nobody knows who does it, or if it is not important.

## Words

| Use this              | For                                                    | Do not use                          |
| --------------------- | ------------------------------------------------------ | ----------------------------------- |
| document              | one HWP or HWPX file and its content                   | doc, form (if it has no fields)     |
| page                  | one page of a document                                 | sheet, side                         |
| line                  | the text on one baseline                               | row (this is in a table)            |
| row, cell             | the parts of a table                                   | line, box                           |
| nested table          | a table in a cell of another table                     | inner table, sub-table              |
| break                 | the place where a line or a page ends                  | wrap, split                         |
| lay out               | to find the place of each letter, line and object      | typeset, compose, flow              |
| paint                 | to draw a page or a part of it on a canvas             | rasterize, blit                     |
| Hancom's program      | the word processor of Hancom                           | Hangul (this is the script), Hanword |
| rhwp                  | the project that this fork comes from                  | upstream, original, parent          |
| do, make, start, stop | the usual verbs                                        | carry out, perform, commence, cease |
| if                    | a condition                                            | in case, provided that, whenever    |
| because               | a reason                                               | since, as, due to the fact that     |

## Examples

| Before | After |
| --- | --- |
| Whenever the height of a row exceeds what is left it gets pushed over, unless splitting has been enabled. | If a row does not fit, it moves to the next page. If the table permits it, the engine divides the row. |
| Baseline deviations were observed to be negligible after the fix was applied. | After the repair, each line is less than 0.1 mm from its place in the PDF. |
| Since the width table gets consulted first, the installed font won't matter. | The engine uses its own table of widths first. The installed font does not change the line breaks. |

## Check your text

```bash
node scripts/writing.mjs                # all documents of this repository
node scripts/writing.mjs docs/MERGING.md   # one document, also with its passive sentences
```

The command fails if a document has too many long sentences, too much passive voice, a contraction, or Korean text. Korean
text is correct only as a quotation of document content, a menu item or the name of a font. Put it in quotation marks, in
`code`, or in brackets after its English meaning.

There is no server that checks this. **Run the command before each push.** `git config core.hooksPath .githooks` does it
for you: the hook takes less than a second.
