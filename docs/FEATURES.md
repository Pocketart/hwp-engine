# Functions of rhwp and rocket-hwp

This page compares the editor of [rhwp](https://github.com/edwardkim/rhwp) with the editor of this fork, one function at a time.
[FORK.md](../FORK.md) has each change of the fork with its test. [BENCHMARKS.md](BENCHMARKS.md) has the speed.

| | rhwp | rhwp, branch `devel` | rocket-hwp |
| --- | --- | --- | --- |
| Commit | [`915ddb6e8`](https://github.com/edwardkim/rhwp/commit/915ddb6e8) | [`a28e2f406`](https://github.com/edwardkim/rhwp/commit/a28e2f406) | [`80da02728c`](https://github.com/Pocketart/rocket-hwp/commit/80da02728c) |
| Date of the commit | 25 December 2026 | 1 January 2027 | 1 January 2027 |

The comparison is of 1 January 2027. On this day, the first commit was the newest one on `main` of rhwp. Its editor is the one of release
0.9.3, and this fork started from it. rhwp makes its next version on `devel`.

<!-- features groups -->
| Group | Functions | rhwp: yes | rocket-hwp: yes | rhwp: partly | rocket-hwp: partly |
| --- | ---: | ---: | ---: | ---: | ---: |
| File | 24 | 8 | **11** | 3 | 2 |
| Edit | 23 | 7 | **13** | 6 | 5 |
| View | 23 | 9 | **15** | 2 | 1 |
| Insert | 23 | 4 | **7** | 5 | 7 |
| Format | 23 | 10 | **14** | 6 | 4 |
| Page | 16 | 3 | **10** | 6 | 1 |
| Table | 29 | 11 | **16** | 8 | 6 |
| Picture and shape | 32 | 11 | **15** | 6 | 5 |
| Review | 10 | 3 | **4** | 0 | 0 |
| Tools | 7 | 1 | 1 | 1 | 1 |
| Reference | 16 | 4 | **9** | 0 | 1 |
| Print and export | 11 | 2 | **3** | 4 | 4 |
| Side panels | 12 | 0 | **7** | 0 | 2 |
| Status bar | 8 | 2 | **5** | 3 | 0 |
| **All** | 257 | 75 | **130** | 50 | 39 |
<!-- end -->

<!-- features states -->
| State | rhwp | rhwp, branch `devel` | rocket-hwp |
| --- | ---: | ---: | ---: |
| Yes | 75 | 77 | 130 |
| Partly | 50 | 50 | 39 |
| Engine | 26 | 26 | 10 |
| No | 101 | 99 | 73 |
| – | 5 | 5 | 5 |
<!-- end -->

## How we counted

- The list has 257 functions. One row is one function that a person finds in HWP for Mac 12.30.0: in a menu, a tool bar, a panel or with a key.
- **The list is the plan of this fork.** rhwp has its own plan, and it can do things that the list does not have.
- Each row counts the same, also a rare function.
- We read the code of both editors. For this page, we did not try each function by hand.
- Both columns are for the editor in the browser. The apps of rhwp are not in them.
- An asterisk (\*) means that we were not sure. rhwp then has the better of the two states.

| State | Meaning |
| --- | --- |
| Yes | A person can use the function. The note can name a small gap |
| Partly | A part is missing. The note names it |
| Engine | The engine or the command line can do it, but the editor has no entry that works |
| No | Neither the editor nor the engine has it |
| – | A browser does not permit it |

An entry that is always disabled does not count. A side panel counts only if it stays open beside the page.

## What rhwp has and this fork does not

- **Extensions** for Chrome, Edge and Firefox, code for one in Safari, and a viewer for VS Code.
- **Apps**: editors for Linux (GTK 4) and Windows (WinUI 3), and a desktop program for agents. They have functions of their own. For
  example, the editor for Linux saves a picture of a document as a file.
- **Packages** on npm (`@rhwp/core`, `@rhwp/editor`) and on crates.io (`rhwp`), and code for Flutter, Swift and C#.
- **Programs that are ready to use.** Each release has the command line for Linux, macOS and Windows. You must build this fork yourself.
- **An AI assistant** in a panel beside the page. This fork removed it on purpose, because it sends parts of a document to a provider.
- **Skills and settings for coding agents** in the repository.
- **Many people.** More than 40 people from outside have changed rhwp, and it accepts more changes. One person maintains this fork.

## What rhwp got after the fork

These functions are on `devel` and in no release yet. This fork takes no new versions of rhwp, so it does not get them.

<!-- features devel -->
| Function | rhwp | rhwp, branch `devel` | rocket-hwp |
| --- | --- | --- | --- |
| Date and time as text or as a field | No | Engine | **Partly** |
| Equal height and width | Engine | **Yes** | Engine |
| Front and back, four commands | Partly | Yes | Yes |
| Type and look of a chart | No | **Partly** | No |
<!-- end -->

`devel` also has functions that are not in the list:

- Menu entries for a space with a fixed width, and for a space that keeps two words on one line.
- A choice between Korean and English in the settings. This fork has a choice of 17 languages.
- In the engine only: marks for an index at the end of a document.

## What the rows do not show

| | rhwp | rocket-hwp | Proof |
| --- | --- | --- | --- |
| Languages of the interface | 2 | **17** | [A test](../rhwp-studio/tests/i18n-catalogs.test.ts) refuses a missing text |
| Lines on no page, in 100 documents with random long tables | 4,101 of 17,323 | **0** | [Layout](../README.md#layout), `measure/tables.mjs` |
| Lines on the same page as in Hancom's program, in 1,540 samples | 97.71 % | 97.71 % | [Layout](../README.md#layout), `measure/layout.py` |
| The work of 20 people in one document | 37 seconds | **1.9 seconds** | [Several people](BENCHMARKS.md#5-several-people-in-one-document) |
| Two edits of the same place become one | No | No | [What fails](BENCHMARKS.md#6-what-fails-and-what-is-not-supported) |
| Commands and tools for agents | The same | The same | `rhwp capabilities` |

## All functions

Bold shows the better state. `Here` in a note is this fork.

<!-- features rows -->
### File

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| New document | `새 문서` | Yes | Yes |  |
| Templates | `문서마당...` | No | No |  |
| Open HWP and HWPX | `불러오기...` | Yes | Yes |  |
| Open other formats | `불러오기: 다른 형식` | No | No | Both open HWP, HWPX, HML and PDF. A Word file or a text file is missing. |
| Save | `저장하기` | Yes | Yes |  |
| Save as | `다른 이름으로 저장하기...` | Yes | Yes |  |
| Save the selection as a file | `블록 저장...` | No | No |  |
| Title, author, subject, keywords | `문서 정보 > 문서 요약` | Engine | **Yes** |  |
| Counts of characters, words, pages, tables | `문서 정보 > 문서 통계` | Engine | **Yes** |  |
| Lists of used fonts and pictures | `문서 정보 > 글꼴 정보, 그림 정보` | Engine | Engine | Engine: only the pictures. |
| Copyright mark | `CCL 넣기..., 문서 정보 > 저작권` | Engine | Engine | Both engines read the mark, but cannot write it. |
| Recent documents, with an entry that clears the list | `최근 사용 문서, 메뉴 지우기` | Yes | Yes |  |
| Close the document | `문서 닫기` | – | – |  |
| Several documents in one window | `문서 탭` | – | – |  |
| Choose the program that the layout must match | `호환 문서` | No | No |  |
| Set a password | `문서 암호 설정...` | Yes | Yes |  |
| Change or remove the password | `문서 암호 변경 및 해제...` | Partly | **Yes** | rhwp: only in the window `다른 이름으로 저장`. |
| Unlock a distribution document | `배포용 문서 암호 변경/해제...` | Partly | Partly | Both open such a document for edits. Neither can change its password. |
| Prevent print and copy | `문서 보안 설정...` | No | No |  |
| Autosave and recovery | `자동 저장` | Yes | Yes |  |
| Keep a backup file on save | `백업 파일 만들기` | No | No |  |
| About | `한글 정보` | Yes | Yes |  |
| Help | `도움말` | Partly\* | Partly | Both have a search of the commands. This fork also has a list of the keys. A manual is missing. |
| Preview in Finder | `Quick Look` | – | – |  |

### Edit

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Undo and redo | `되돌리기, 다시 실행` | Yes | Yes |  |
| Cut, copy and paste | `오려 두기, 복사하기, 붙이기` | Yes | Yes |  |
| Paste special: choose the format | `골라 붙이기...` | No | **Partly** | Here: keep the format, take the format of the place, or only the text. A picture is missing. |
| Paste and take the style of the place | `붙여넣고 스타일 적용` | Partly\* | **Yes** | rhwp: only plain text, with the key of the browser. |
| Paste cells: left, right, up, down, overwrite, content only, table in cell | `셀 붙이기` | No | **Yes** |  |
| Format painter | `모양 복사...` | Partly | Partly | Both copy the format of letters and paragraphs. This fork also copies the format of cells. The choice of the parts is missing. |
| Delete | `지우기` | Yes | Yes |  |
| Remove control codes | `조판 부호 지우기...` | Engine | **Yes** |  |
| Select all | `모두 선택` | Yes | Yes |  |
| Change Hangul to Hanja | `한자로 바꾸기..., 한글/한자 변환...` | No | No |  |
| Change Hanja to Hangul | `한글로 바꾸기...` | No | No |  |
| Find | `찾기` | Partly | **Yes** | rhwp: not in headers, footers and notes, and without a list of the results. |
| Whole word, several words, ignore spaces, wildcards, Hanja | `찾기 선택 사항` | No | **Partly** | Here: whole words. The other choices are missing. |
| Find and replace | `찾아 바꾸기` | Partly | **Yes** | rhwp: not in headers, footers and notes. Here: in a note only all places at once. |
| Find next and previous | `다음 찾기, 이전 찾기` | Yes\* | Yes |  |
| Go to | `찾아가기...` | Partly | Partly | Both go to a page or a bookmark. A section, a line and a style are missing. |
| Sort paragraphs or rows | `정렬...` | No | **Partly** | Here: three fields and eight kinds. The kinds `단어` and `고어 정렬` are missing. |
| Select from the caret with the keys | `블록` | Yes | Yes |  |
| Select a column of characters | `칸 단위 블록` | No | No |  |
| Insert and overwrite | `삽입/수정` | Yes | Yes |  |
| Delete a word, a line, the rest of a line | `한 단어 지우기, 한 줄 지우기, 줄 뒤 지우기` | Partly | **Yes** | rhwp: a word, and on a Mac the text before the caret. A line and the rest of a line are missing. |
| Move the paragraph up or down | `문단 위로 이동, 문단 아래로 이동` | No | No |  |
| Contacts, dictation, emoji | `자동 완성, 받아쓰기 시작, 특수 문자` | – | – |  |

### View

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Zoom | `화면 확대/축소` | Yes | Yes |  |
| Pages side by side | `쪽 모양: 한 쪽, 두 쪽, 맞쪽, 여러 쪽` | Yes | Yes |  |
| Show the page or only the text | `쪽 윤곽` | No | No |  |
| Control codes | `조판 부호` | Yes | Yes |  |
| Paragraph marks | `문단 부호` | Yes | Yes |  |
| Correction marks | `교정 부호` | No | No |  |
| Transparent lines | `투명 선` | Yes | Yes |  |
| Show or hide the pictures | `그림` | Engine | **Yes** |  |
| Show memos and their lines | `메모 보이기/숨기기, 메모 안내선 표시` | Yes | Yes |  |
| Show the sound above Hanja | `한자 발음 표시` | No | No |  |
| Show the page in gray or in own colors | `컬러/회색조` | No | No |  |
| Show and hide the tool bars | `도구 상자 > 기본, 서식` | Yes | Yes |  |
| Put own tools in the tool bar | `도구 상자 > 사용자 설정...` | No | No |  |
| Rulers on or off | `문서 창 > 가로 눈금자, 세로 눈금자` | No | **Yes** |  |
| Status bar and scroll bars on or off | `문서 창 > 상황 선, 이동 막대` | No | **Yes** |  |
| Open the side panels | `작업 창 열기` | Partly\* | **Yes** | rhwp: only the panel of the AI assistant. Here: five panels at the right and three at the left. |
| Full screen | `전체 화면` | No | **Yes** |  |
| Colors of the program | `스킨 설정...` | Yes | Yes |  |
| Table tools while the caret is in a table | `상황에 맞는 도구: 표` | No | **Yes** |  |
| Header tools: previous, next, delete, number, close | `상황에 맞는 도구: 머리말/꼬리말` | Yes | Yes |  |
| Small tool bar near the selection | `선택 옆의 작은 도구 모음` | No | No |  |
| Context menu of the text | `오른쪽 단추 메뉴: 본문` | Partly | Partly | The paste with a choice and the spell check are missing in both. This fork has more entries, for example styles. |
| Tabs from the ruler: left, right, centre, decimal, delete all | `눈금자의 오른쪽 단추 메뉴` | No | No |  |

### Insert

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Picture from a file | `그림...` | Yes | Yes |  |
| Photos library, camera and scan | `사진..., iPhone 또는 iPad에서 삽입` | – | – |  |
| Text from a picture (OCR) | `그림에서 글자 가져오기` | No | No |  |
| Shapes | `도형` | Partly | Partly | Both draw lines, rectangles, ellipses, polygons, arcs and connectors. Curves, block arrows, stars and callouts are missing. |
| Ready styles for shapes | `도형 스타일` | No | No |  |
| New chart | `차트 만들기` | No | No | Both change the data of a chart, but cannot make a chart. |
| Equation | `수식...` | Partly | Partly | Not in a table. |
| Text box | `가로 글상자` | Yes | Yes |  |
| Text box with vertical text | `세로 글상자` | No | No |  |
| Text art | `글맵시...` | No | No | Both show it, but cannot make it. |
| Fill-in field | `필드 입력... > 누름틀` | Yes | Yes |  |
| Fields that fill themselves | `필드 입력... > 문서 요약, 사용자 정보, 만든 날짜, 문서 경로` | No | No |  |
| Line across the paragraph | `문단 띠` | No | **Partly** | rhwp: the entry is always disabled. Here: the line keeps its width when the column changes. |
| Caption at eight places, or none | `캡션 넣기` | Yes\* | Yes | rhwp: in the properties window. Its nine entries in the menu are always disabled. |
| Saved text blocks | `상용구 내용..., 상용구 등록...` | No | No |  |
| Page number, page count and file name as text | `현재 쪽 번호, 전체 쪽수, 파일 이름` | Partly | Partly | rhwp: only in headers and footers. Here: also in the text, but page numbers not in cells and notes. |
| Date, author and title as text | `마지막 저장한 날짜, 만든 사람, 문서 제목` | No | No |  |
| Date and time as text or as a field | `날짜/시간 문자열, 코드, 형식...` | No | **Partly** | Here: the list of the forms is missing. |
| Characters in a circle or a box | `글자 겹치기...` | Engine | **Yes** |  |
| Small text above a word | `덧말 넣기...` | Engine | **Yes** |  |
| Insert a complete document | `문서 끼워 넣기...` | Engine\* | **Yes** | rhwp: the engine copies paragraphs of another document. |
| Symbols | `문자표...` | Partly | Partly | Both have the blocks of Unicode. The table of Hancom is missing. |
| Link | `하이퍼링크...` | Partly | Partly | Both link to a web address. A bookmark, a file and an e-mail address are missing. |

### Format

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Character shape dialog | `글자 모양...` | Yes | Yes |  |
| Simple text effects | `진하게, 기울임, 밑줄, 취소선, 첨자, 외곽선, 양각, 음각` | Yes | Yes |  |
| Font, language, size and colors | `글꼴, 언어, 크기, 글자 색, 형광펜` | Yes | Yes |  |
| Keys for the color of the text | `글자 색 단축키` | No | No |  |
| Width of characters and space between them | `장평, 자간` | Yes | Yes |  |
| Paragraph shape dialog | `문단 모양...` | Partly | Partly | The smallest space between words and the line grid are missing. |
| Alignment, six kinds | `정렬` | Yes | Yes |  |
| Line spacing | `줄 간격` | Yes | Yes |  |
| Change the indent | `왼쪽 여백 줄이기, 왼쪽 여백 늘이기` | Partly | **Yes** | rhwp: only in the paragraph window and on the ruler. |
| Hang the paragraph at the caret | `빠른 내어 쓰기` | Yes | Yes |  |
| Tabs of the paragraph | `탭 설정` | Yes | Yes |  |
| Large first letter | `문단 첫 글자 장식...` | No | No |  |
| Numbering: ready sets and own format | `문단 번호 모양...` | Partly | Partly | Both have four sets. An own format for each of the ten levels is missing. |
| Numbering and bullets on or off | `문단 번호 적용/해제, 글머리표 적용/해제` | Yes | Yes |  |
| Own, check and picture bullets | `글머리표: 사용자 정의, 확인용, 그림` | Partly | Partly | Both have a fixed list of bullets. |
| Numbering of the headings | `개요 번호 모양...` | Engine | Engine |  |
| Make a paragraph a heading | `개요 적용/해제` | Partly | **Yes** | rhwp: only with a style or in the paragraph window. |
| Level up or down | `한 수준 증가, 한 수준 감소` | Yes | Yes |  |
| Styles: list, new, change, delete, apply | `스타일...` | Partly | Partly | The order of the styles and a style from the selection are missing. |
| Keys for the first ten styles | `스타일 단축키` | No | **Yes** |  |
| Copy styles from another document | `스타일 내보내기, 스타일 가져오기` | No | No |  |
| Remove the direct format | `보통 모양` | No | **Yes** |  |
| Keys for the left and right margin and the first line | `여백 단축키` | No | No |  |

### Page

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Page setup | `편집 용지...` | Partly | **Yes** | rhwp: the choice of the sections has no effect. |
| Page border and background | `쪽 테두리/배경` | Partly | Partly | Gradients, pictures, and odd or even pages are missing. |
| Vertical text for the page | `글자 방향 설정...` | No | No |  |
| Master pages | `바탕쪽...` | Engine | Engine |  |
| Header and footer | `머리말/꼬리말...` | Yes | Yes |  |
| Page numbers | `쪽 번호 매기기...` | Engine | **Yes** |  |
| Start with a new page number | `새 번호로 시작...` | Partly | **Yes** | rhwp: only for pages. |
| Hide header, footer, number, border on this page | `감추기...` | Partly | **Yes** | rhwp: only the page number. |
| Page break and column break | `쪽 나누기, 단 나누기` | Yes | Yes |  |
| New section | `구역 나누기` | Engine | **Yes** |  |
| Section settings | `구역 설정...` | Yes | Yes |  |
| Ready columns | `단 > 하나, 둘, 셋, 왼쪽, 오른쪽` | Partly | **Yes** | rhwp: `왼쪽` and `오른쪽` both give two equal columns. |
| Column settings | `단 설정...` | Partly | **Yes** | rhwp: no line between the columns, no direction and no width for each column. |
| New columns from this place | `단 설정 나누기` | No | No |  |
| Manuscript paper | `원고지...` | No | No |  |
| Sheets of labels | `라벨` | No | No |  |

### Table

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| New table | `표 만들기...` | Yes | Yes |  |
| Draw and erase lines of a table | `표 그리기, 표 지우개` | No | No |  |
| Text to table | `문자열을 표로...` | No | **Yes** |  |
| Table to text | `표를 문자열로...` | No | **Yes** |  |
| Properties of the table and the cell | `표/셀 속성` | Partly | Partly | Gradients, pictures and the kind of the caption number are disabled in both. |
| Borders and fill for each cell | `셀 테두리/배경 > 각 셀마다 적용` | Yes | Yes |  |
| Borders and fill for the block as one cell | `셀 테두리/배경 > 하나의 셀처럼 적용` | Yes | Yes |  |
| Diagonal lines in a cell | `셀 대각선` | Yes | Yes |  |
| Gradient or picture in a cell | `셀 배경: 그러데이션, 그림` | Engine | Engine |  |
| Gallery of table styles | `표 스타일` | No | No |  |
| Split and join tables | `표 나누기, 표 붙이기` | Yes | Yes |  |
| Add and delete rows and columns | `줄/칸 추가하기..., 줄/칸 지우기...` | Yes | Yes |  |
| Split and merge cells | `셀 나누기..., 셀 합치기` | Yes | Yes |  |
| Equal height and width | `셀 높이를 같게, 셀 너비를 같게` | Engine | Engine | The entry is always disabled in both editors. |
| One-letter keys for selected cells | `셀 블록의 한 글자 단축키` | Partly | Partly | rhwp: `S`, `M` and `P`. Here: also `L`, `C`, `B` and `F`. `H` and `W` have no effect. |
| Select cells with the keys | `셀 블록` | Partly | **Yes** | rhwp: not `F7` for columns and `F8` for rows. |
| Change the size of cells with the keys | `방향키로 셀 크기 조절` | Partly | Partly | Both have one of three kinds. |
| Turn and mirror a table | `표 뒤집기...` | Partly | Partly | Both swap rows and columns. A turn by 180 degrees and a mirror are missing. |
| Sum, average, product of a block | `블록 계산식` | Yes | Yes |  |
| Sum, average, product of the row or column | `쉬운 계산식` | Partly | **Yes** | rhwp: only as a range in the formula window. Here: not in a table in a table. |
| Formula | `계산식...` | Partly | Partly | Both write the result as text. The formula does not stay in the cell. |
| Calculate the formulas again | `계산식 다시 계산` | Engine | Engine |  |
| Continue a series in cells | `표 자동 채우기` | No | No |  |
| Commas and decimals in numbers | `1,000 단위 구분 쉼표, 자릿점` | Yes | Yes |  |
| Title row on each page, break in or between cells | `제목 줄 자동 반복, 여러 쪽 지원` | Yes | Yes |  |
| Line where a table breaks at a page | `자동 경계선` | No | **Yes** | rhwp: the box in the window has no effect. |
| Kind and number of the caption | `캡션 번호 종류, 캡션 번호 넣기` | Partly | Partly | The kind of the number is disabled in both. |
| New row with Tab in the last cell | `마지막 셀에서 새 줄` | Yes | Yes |  |
| Split a cell into two rows or columns with one click | `표 도구 상자: 줄/칸으로 바로 나누기` | No | No |  |

### Picture and shape

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Properties of a picture, shape or text box | `개체 속성...` | Partly | Partly | Skew, picture fill, reflection, glow and soft edges are disabled in both. |
| Text wrap, five kinds | `본문과의 배치` | Yes | Yes |  |
| In line with the text | `글자처럼 취급` | Yes | Yes |  |
| Front and back, four commands | `순서` | Partly | **Yes** | rhwp: for shapes, not for pictures. |
| Align and distribute objects | `맞춤/배분` | No | No |  |
| Same width or height for objects | `크기 맞춤` | No | No |  |
| Group and ungroup | `개체 묶기, 개체 풀기` | Yes | Yes |  |
| Select objects with a box | `개체 선택` | Partly | Partly | Both add an object with `Shift` and a click. A box around several objects is missing. |
| Go to the next object | `다음 개체로 이동` | Engine | **Yes** |  |
| Lock and unlock objects | `개체 보호, 모든 개체 보호 해제` | Partly | Partly | Both protect the size. A lock of the object is missing. |
| Rotate and mirror | `회전, 대칭` | Yes | Yes |  |
| Skew | `기울이기` | No | No |  |
| Crop | `자르기` | Yes\* | Yes | rhwp: with numbers in the properties window. Here: also with the mouse on the picture. |
| Reset the picture | `원본 그림으로` | Yes | Yes |  |
| Replace the picture | `그림 바꾸기` | Engine | **Yes** | rhwp: on the command line and for agents. |
| Save the picture as a file | `그림 파일로 저장` | Engine | **Yes** |  |
| Make the pictures smaller | `줄이기 (그림 용량 줄이기)` | No | No |  |
| Update linked pictures | `연결 그림 새로 고침` | Engine | Engine |  |
| Color of a picture | `그림 효과: 회색조, 흑백, 워터마크, 밝기, 대비, 투명도` | Yes | Yes |  |
| Styles and effects of a picture | `그림 스타일, 그림자, 반사, 네온, 옅은 테두리` | No | No | The fields are always disabled in both. |
| Line of pictures and shapes | `그림 테두리, 도형 선` | Partly | Partly | A transparent line is missing. |
| Fill of a shape | `도형 채우기` | Partly | Partly | Both have colors, patterns and gradients. A picture is missing. |
| Shadow of a shape | `도형 그림자` | Yes | Yes |  |
| Text in a shape, or remove it | `도형 안에 글자 넣기, 글상자 속성 없애기` | Engine | Engine |  |
| Text for screen readers | `개체 설명문` | Yes | Yes |  |
| Copy the look of an object | `개체 모양 복사..., 개체 모양 붙이기` | No | No |  |
| Use this look for new objects | `새 그리기 속성으로` | No | No |  |
| Change the points of a polygon | `다각형 편집, 열린 다각형 닫기` | No | No |  |
| Text that flows into the next box | `글상자 연결` | No | No |  |
| Change the data of a chart | `차트 데이터 편집` | Yes | Yes |  |
| Type and look of a chart | `차트 종류 변경, 스타일, 색상, 효과, 배경` | No | No |  |
| Change an equation | `수식 고치기` | Yes | Yes |  |

### Review

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| New comment | `새 메모` | Yes | Yes |  |
| Change and delete a comment | `메모 내용 편집, 메모 지우기` | Yes | Yes |  |
| List of all comments, previous and next | `메모 내용 보기, 이전 메모, 다음 메모` | Yes | Yes |  |
| Size, line and color of comments | `메모 모양...` | Engine | **Yes** |  |
| Spell check with suggestions | `맞춤법...` | No | No |  |
| Correct words while a person types | `빠른 교정` | No | No |  |
| Lists, dashes and links while a person types | `빠른 교정 > 입력 자동 서식` | No | No |  |
| Run a command after a word | `입력어 자동 실행` | No | No |  |
| Correction marks on the page | `교정 부호 넣기...` | No | No |  |
| Data for a correction mark | `자료 연결...` | No | No |  |

### Tools

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Options | `환경 설정...` | Partly | Partly | Both have fonts, autosave and PDF. Most other settings of Hancom are missing. |
| Name of the person | `환경 설정 > 사용자 정보` | No | No |  |
| Paper and margins for new documents | `환경 설정 > 새 문서` | No | No |  |
| Usual place and size of new objects | `환경 설정 > 개체` | No | No |  |
| Letters from a list of data | `메일 머지 만들기..., 메일 머지 표시 달기...` | No | No | Both engines fill fields, but have no command for letters from a list. |
| Sets of fonts for each language | `대표 글꼴` | Yes | Yes |  |
| Tags in the text, only in HWPX | `태그 넣기, 태그 고치기` | No | No |  |

### Reference

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Footnotes and endnotes | `각주, 미주` | Yes | Yes |  |
| Number, line and spaces of footnotes | `각주 모양` | Engine | **Yes** |  |
| Number, line and place of endnotes | `미주 모양` | Yes | Yes |  |
| Change footnotes into endnotes | `각주⟷미주...` | No | No |  |
| Go to the notes and delete one | `이전 주석, 다음 주석, 주석 지우기` | No | No |  |
| Save all notes in a file | `주석 저장하기...` | No | No |  |
| Hidden explanation | `숨은 설명` | No | No |  |
| Table of contents | `차례 만들기...` | No | **Yes** |  |
| Lists of tables, pictures and equations | `표 차례, 그림 차례, 수식 차례` | No | **Yes** |  |
| Update the table of contents | `차례 새로 고침` | No | **Yes** |  |
| Mark a line for the contents, or leave it out | `제목 차례 표시, 차례 숨기기` | No | No |  |
| Cross reference | `상호 참조...` | No | **Partly** | Here: a reference to another document is missing. |
| Bookmark | `책갈피...` | Yes | Yes |  |
| Bookmark for a selection | `블록 책갈피` | Engine | **Yes** |  |
| Set and find ten quick bookmarks | `책갈피 단축키` | No | No |  |
| Change, open and remove a link | `하이퍼링크 고치기, 열기, 지우기` | Yes | Yes |  |

### Print and export

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Print | `인쇄...` | Yes | Yes |  |
| Choose what the printer leaves out | `인쇄 선택 사항` | Partly | Partly | Both have a choice only for comments. |
| Extra marks for the print | `인쇄용 머리말/꼬리말, 바인더 구멍, 편집 용지 표시` | No | No |  |
| Text or picture behind each page | `워터마크` | No | No |  |
| PDF | `PDF로 저장하기...` | Partly | Partly | Both editors use the print window of the browser. Both command lines write a PDF file. |
| Web page | `HTML로 저장` | Yes | Yes |  |
| Text file | `텍스트로 저장` | Engine | **Yes** |  |
| Word document | `docx로 저장` | Partly | Partly | Both write a web page with the ending `.doc`. A real Word file is missing. |
| Other text formats | `odt, rtf로 저장` | No | No |  |
| Template and XML formats of Hancom | `hwt, hwtx, hml, owpml로 저장` | Partly | Partly | Both write HML if the document was HML before. HWT, HWTX and OWPML are missing. |
| Pages as pictures | `그림으로 저장 (png, jpeg, gif, bmp, wmf)` | Engine | Engine | Both command lines write PNG files. |

### Side panels

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Characters and paragraphs | `글자 모양/문단 모양` | No | **Yes** | rhwp: only in windows. |
| Place and wrap of an object | `배치` | No | **Yes** | rhwp: only in a window. |
| Content of the object: data, equation, picture | `내용 편집` | No | **Yes** | rhwp: only in windows. |
| Line, fill and effects of an object or table | `개체 속성` | No | **Partly** | rhwp: only in a window. Here: shadows and effects are missing. |
| Marks, lines, rulers, colors | `보기 설정` | No | No | Neither has a panel. The choices are in the menu `보기`. |
| Paper, background, border | `편집 용지` | No | **Partly** | rhwp: only in windows. Here: gradients, pictures, and odd or even pages are missing. |
| Find and replace with a list of the results | `찾기/찾아 바꾸기` | No | **Yes** | rhwp: only a small window without a list. |
| Spelling | `맞춤법 검사/교정` | No | No |  |
| Bookmarks | `책갈피` | No | **Yes** | rhwp: only in a window. |
| Tags | `태그 이름` | No | No |  |
| Small pictures of the pages | `쪽 모양 보기` | No | **Yes** |  |
| Outline | `개요 보기` | No | **Yes** |  |

### Status bar

| Function | Korean name | rhwp | rocket-hwp | Note |
| --- | --- | --- | --- | --- |
| Page and number of pages | `쪽 수` | Yes | Yes |  |
| Column | `단 수` | No | No |  |
| Line and character | `줄, 칸` | No | No |  |
| Section | `구역` | Partly | **Yes** | rhwp: a click has no effect. |
| Where the caret is: cell, field, header, note | `현재 편집 상태` | Partly | **Yes** | rhwp: without the name of the cell. |
| Insert or overwrite | `삽입/수정` | Partly | **Yes** | rhwp: a click has no effect. |
| Zoom tools | `폭 맞춤, 쪽 맞춤, 축소, 확대, 비율` | Yes | Yes |  |
| Print layout on and off | `쪽 윤곽` | No | No |  |
<!-- end -->

[features.tsv](features.tsv) has the data. After you change it, run `node scripts/features.mjs`.
