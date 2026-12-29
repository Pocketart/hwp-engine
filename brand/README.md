# The brand of rocket-hwp

A rocket carries the letter ㅎ, the first letter of 한글, as its window. It comes out of an egg in two colors. The egg is the
logo of [rhwp](https://github.com/edwardkim/rhwp), where this fork starts.

| File | Use |
| --- | --- |
| `hero.svg` | The top of the first page. It moves, except for people who asked their computer for less motion |
| `social.png` | The picture that other pages show for a link to the repository, 1280 by 640 |
| `logo-dark.svg`, `logo-light.svg` | The rocket with the name, for a dark and for a light page |
| `mark.svg` | The rocket alone |
| `icon.svg` | The rocket on the night sky, for an app |

| Color | Value |
| --- | --- |
| Night, dusk | `#0B1030`, `#2A1B5E` |
| Sun, orange, fire | `#FFD23F`, `#FF7A1A`, `#FF3B2F` |
| Paper, shade | `#FFFFFF`, `#CBD5EE` |

- Write the name in small letters: rocket-hwp.
- Do not change the files by hand. Change `build.mjs`, which draws all of them, and run
  `CHROME=/usr/bin/chromium node brand/build.mjs`. It also writes the icons of the editor.
- The colors of the editor are in `rhwp-studio/src/styles/brand.css`.
- The program, the Rust package and the npm packages keep the name `rhwp`, so that a merge from rhwp stays easy.
