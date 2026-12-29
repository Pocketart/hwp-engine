# The brand of rocket-hwp

A rocket carries the letter `ㅎ`, the first letter of `한글`, as its window. It comes out of an egg in two colors. The egg is the
logo of [rhwp](https://github.com/edwardkim/rhwp), where this fork starts.

**[CI-GUIDE.pdf](CI-GUIDE.pdf) is the complete guide, in Korean and English.** It has the rules for the symbol, the names, the
free space around them, the smallest sizes, the colors and the backgrounds, with examples of wrong use.

<img src="logo-plate.svg" alt="rocket-hwp" height="90"> <img src="logo-ko-plate.svg" alt="로켓한글" height="90">

| File | Use |
| --- | --- |
| `logo-light`, `logo-dark` | The rocket with the name, for a light and for a dark page |
| `logo-ko-light`, `logo-ko-dark` | The same with the Korean name |
| `logo-plate`, `logo-ko-plate` | The same on a piece of night sky, for a page that can be dark or light |
| `logo-mono-…`, `logo-ko-mono-…`, `mark-mono-…` | One color, for a print or an engraving |
| `stacked-light`, `stacked-dark` | The rocket above both names, for a narrow place |
| `word-light`, `word-dark`, `word-ko-light`, `word-ko-dark` | The name alone |
| `mark` | The rocket alone, without a background |
| `icon`, `icon-square`, `icon-small` | The icon of an app. `icon-square` is for systems that cut the corners, `icon-small` for 48 pixels or less |
| `hero`, `hero-still` | The top of the first page, with and without motion |
| `social` | The picture that other pages show for a link. GitHub accepts only `social.png` |

All drawings are SVG and need no font. The PNG and ICO files are made from them.

| Color | Value |
| --- | --- |
| Night, dusk | `#0B1030`, `#2A1B5E` |
| Sun, orange, fire | `#FFD23F`, `#FF7A1A`, `#FF3B2F` |
| Paper, shade | `#FFFFFF`, `#CBD5EE` |

- Write the name in small letters: rocket-hwp. The Korean name is one word: `로켓한글`.
- Do not change the files by hand. Change `build.mjs`, which draws all of them, and run
  `CHROME=/usr/bin/chromium node brand/build.mjs`. It also writes the icons of the editor. Then run `brand/guide.mjs` in
  the same way for the guide.
- The colors of the editor are in `rhwp-studio/src/styles/brand.css`.
- The program, the Rust package and the npm packages keep the name `rhwp`, so that a merge from rhwp stays easy.
