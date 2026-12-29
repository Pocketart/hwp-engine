# The HFT font format

HFT is the font format of old versions of Hancom Office. This is compatibility research, so that documents with these
fonts work everywhere, also in AI workflows. The engine does not read HFT files yet.

All numbers are little-endian. `u16`, `i16` and `u32` are the usual integers. A **block** begins at the position B. "Em"
is the number of units in the height of a letter. The mark _(guess)_ shows a guess.

## The file

| Position     | Content                                                                                                                    |
| ------------ | -------------------------------------------------------------------------------------------------------------------------- |
| 0x00         | `Han Unified Font File 1.0` and the byte 0x1a                                                                              |
| 0x1a         | the bytes `04 03 02 01 ff 00`, then u32 1 at 0x20                                                                          |
| 0x24         | u32: length of the file                                                                                                    |
| 0x29         | the byte 2 and a u16 of unknown meaning                                                                                    |
| 0x2c, 0x6c   | the name, twice, in Johab, ends with 0                                                                                     |
| 0x8c, 0xcc   | description and copyright, 64 bytes each                                                                                   |
| 0x10c, 0x12c | maker, 32 bytes, and the date as `YYYYMMDD`                                                                                |
| 0x134        | the program that made it, for instance `Human Font for HWP 2.1`. Decides the [scrambling](#scrambled-letters)              |
| 0x17a        | u16: em of the widths (1200, 1024, 1000, 512 or 12). If the em of a letter differs, Hancom enlarges the letter to this one |
| 0x1a0        | u16, bits for the script: 1 Hangul, 2 Latin, 4 Hanja, 8 Japanese, 16 other, 32 symbols                                     |
| 0x1aa        | u32: where the widths begin                                                                                                |
| 0x1ae        | u32: where the widths end and the first section begins                                                                     |

Do not take the style from the name in the head: it can say "Italic" in an upright font. The folder of the fonts has a text
file `hftinfo.dat` (UTF-16) with a part for each script and lines `name=normal,bold,italic,bold italic,maker,…`. **One typeface
is several files,** one for each script. Their names often begin with `HG` (Hangul), `EN` (Latin), `HJ` (Hanja), `JP`
(Japanese) and `SP` (symbols).

## Widths

Several tables, one after another: u32 size, u16 first code, u16 last code, u16 kind, then

- **0:** one u16 for all codes,
- **1:** a u16 for each code,
- **2:** for syllables. Bytes Ki, Kv, Kf, 0, then 3 × 32 bytes: the class of each initial, vowel and final. Then
  Ki · Kv · Kf widths as u16, at the place `(class of initial · Kv + class of vowel) · Kf + class of final`.

A letter outside all tables is as wide as the em. A table can be one value short. Kind 1 can also stand for
syllables: the widths are then in the order of the 2,350 letters, not of the codes.

## Sections and blocks

**A section** begins with: u32 size, u16 the size of text for which it is made, u16 kind (0 dots, 1 outlines), u16 number
of blocks, u32 distance to the first block. The next section begins at start + size. A file can hold several sections with outlines. **A letter
in a later section wins over the same letter in an earlier one.** Inside a section a whole syllable wins over one made of
parts. So a file can have every syllable twice, and Hancom draws the parts if they come later.

**A block:** u32 size, u16 type, u16 first code, u16 last code, u16 count, u16 em, four i16 (box). The rest begins at B + 22.

| Type       | Content                                                                                                                                                               |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0x00, 0x10 | a range of codes                                                                                                                                                      |
| 0x01, 0x11 | a list of codes: u16 length L of the list, then u16 `0xffff` or (L − 4) / 2 codes. `0xffff` means the 2,350 syllables of KS X 1001 in their order. The rest begins L bytes later |
| 0x12       | [parts](#syllables-made-of-parts)                                                                                                                                     |
| 0x04       | parts with positions                                                                                                                                                  |
| 0x13       | whole syllables of old Hangul. It is not known which syllables. Rare                                                                                                  |
| 0x20       | as 0x00, but with 38 more bytes after the offsets. Offsets still count from B + 22. The baseline is 0                                                                 |

First come the offsets, a u32 for each letter, counted from their own beginning. **0 means that the letter does not
exist.** With the bit 0x10 or 0x20 a letter is u16 length and commands. Without it, i16 left, top, width and height stand
before that.

**Codes:**

| Code                         | Letter                                                                                                                |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| 0x20 to 0x7e, 0xa0 to 0xff   | Latin-1. 0x81 to 0x84 are “ ” ‘ ’                                                                                     |
| 0x3400 + 96 · row + column   | symbols of KS X 1001. Row 0 is 0xA1, columns begin at 1                                                               |
| 0x4000 + n                   | the 4,888 Hanja of KS X 1001 in their order                                                                           |
| from 0x8000                  | syllables in Johab                                                                                                    |
| 0x1f00 + n                   | Japanese: U+3040 + n, so 0x1f2f is は and 0x1f75 is サ. Only ー has another place, 0x1fc4                               |
| 0x2190 to 0x22ff             | arrows and mathematics, the same as in Unicode                                                                        |
| the rest of 0x2000 to 0x33ff | Hancom's own symbols. Known: ○ 0x205a, ● 0x2530, △ 0x2058, ▲ 0x2f36, □ 0x2f00, ■ 0x2f06, ◇ 0x2f20, ◆ 0x2f26, ※ 0x203b |
| 0x5318, 0x7e00               | more Hanja. Not known                                                                                                 |

## Syllables made of parts

A type 0x12 block has pieces of syllables in place of letters. At B + 22:

1. u16: distance to the offsets, two flags, bytes with the number of initials (19), vowels (21), finals (27), and 0
2. 3 × 32 u16: how many variants each initial, vowel and final has. Place 0 means "none"
3. bytes Ki, Kv, Kf, 0 and 3 × 32 bytes with classes, as for the widths
4. three tables of K = Ki · Kv · Kf bytes: which variant of the initial, the vowel and the final to take. 0xff is "none"
5. the offsets, which begin at 300 + 3 · K

The numbers of the parts continue: all variants of the first initial, then of the second, and so on. Then come the vowels
and the finals. Initials count from 1, vowels from 1, finals from 0 (no final). A syllable is its two or three parts drawn on top of each
other.

In type 0x04 each part has one form only. Three tables of K × i16 follow the byte tables: how far the initial, the vowel
and the final move to the right. Its parts have a box.

**When you put parts together, be careful with two things:**

- Parts overlap. Fill them by the rule "nonzero", as Hancom's PDFs do. "Even-odd" leaves a white spot at each crossing.
- **Parts of one font are not all drawn in the same direction,** and then "nonzero" leaves white spots too. **Hancom's
  own PDFs have these spots,** so leave them if the page must look the same. To repair them, reverse each outer contour
  that has the wrong direction, together with the contours inside it. Then join the parts. Do this **only to parts**: in
  whole letters an opposite direction can be a white decoration.

**Syllables without a final are shorter in some typefaces**, so "서" seems to hang from the top beside "문". That is their
design: they have one form of each letter for all syllables, 67 in all, and cannot stretch it. Hancom draws them exactly so.

## Drawing commands

A command is one byte. Its numbers follow. All moves are relative to the last point. Curves are cubic.

| Byte       | Numbers                             | Meaning                                                                                                                            |
| ---------- | ----------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| 0          | –                                   | end                                                                                                                                |
| 1, 2, 3    | dx / dy / dx dy                     | move, which also closes the contour                                                                                                |
| 4          | –                                   | close, back to the start of the contour. Can come twice. If a line or curve follows without a move, it belongs to the same contour |
| 5, 6, 7    | dx / dy / dx dy                     | line                                                                                                                               |
| 9          | dx1, dx2, dy2, dy3                  | curve that starts level and ends upright                                                                                           |
| 10         | dy1, dx2, dy2, dx3                  | curve that starts upright and ends level                                                                                           |
| 11         | dx1, dy1, dx2, dy2, dx3, dy3        | curve                                                                                                                              |
| 0x20       | n, n × u16, 0, m, m × u16           | hint, skip                                                                                                                         |
| 0x21       | p groups: a count and as many bytes | hint, skip                                                                                                                         |
| 0x22, 0x23 | one byte                            | hint, skip                                                                                                                         |
| 0x40, 0x42 | two numbers                         | hint, skip                                                                                                                         |
| 0x41, 0x43 | six numbers _(guess)_               | hint, skip                                                                                                                         |

**Numbers** (b is the first byte):

| b            | Value                                 |
| ------------ | ------------------------------------- |
| 0x00 to 0x7b | b                                     |
| 0x7c to 0x7f | 124 + (b − 0x7c) · 256 + next byte    |
| 0x80         | the next two bytes as i16             |
| 0x81 to 0x84 | −(124 + (0x84 − b) · 256 + next byte) |
| 0x85 to 0xff | b − 256                               |

**Baseline:** 0 is the bottom of the letter's square. Hancom puts the baseline 150/1000 em above it, rounded to whole units
(77 of 512, 154 of 1024, 180 of 1200). Only in blocks of type 0x20 it is 0. The TrueType versions of some fonts
sit up to 50/1000 em lower or higher.

**Bold ("굵게"):** the outline of the file for bold if `hftinfo.dat` names one, else the normal one. **In both cases with a
line around it.** The line is 20/1000 em in PDFs from Windows. It is one unit in PDFs from a Mac, and you can hardly see it
in print. If there is no file for bold, a bold letter also takes 50/1000 em more room.

**Italic ("기울임"):** the italic file if there is one. **Otherwise Hancom on a Mac changes nothing:** italic text looks like
normal text. In one older PDF from Windows, the letters have a slant of 1 : 3. Bold and italic together use the file for
both, else the italic one, with the line.

**A syllable that the font does not have** comes from another font: "한컴바탕", "한컴돋움", "굴림", "궁서" and others, by
the kind of typeface. Some fonts have all 11,172 syllables, most have the 2,350 of KS X 1001.

## Scrambled letters

The files of some makers mix the bytes of each letter. They use the method that Adobe published for Type 1 fonts, with
other constants. These are the same in all files of a maker, and nothing depends on a licence, a user or a computer. Each
letter starts again with r = R:

```
plain = c ^ (r >> 8)
r = ((c + r) * 51006 + C) mod 65536
```

| Text at 0x134 begins with | R     | C     |
| ------------------------- | ----- | ----- |
| `Hangul Mapsi`            | 42793 | 59030 |
| `Hanyang outline`         | 59029 | 36768 |

A letter that is the single byte 0 is empty and not mixed. Decide for each block. It is
mixed if fewer than 90 % of its letters begin with 0 to 3, 0x20 to 0x23 or 0x40 to 0x43.

## Not known

- dots: some files have nothing else, and Hancom's PDFs contain pictures for them
- old Hangul
- the codes that this page names as not known
- files for vertical text (`…V`)
- the two flags of parts
- the u16 at 0x2a
