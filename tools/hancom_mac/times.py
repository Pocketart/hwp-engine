#!/usr/bin/env python3
"""Measures how long Hancom Office HWP for Mac works for common edits.

    python3 tools/hancom_mac/times.py measure/results/hancom-mac.json [--rounds 3] [--only STEP,STEP] [--pictures FOLDER] [DOCUMENT...]

It gives the processor time of the full program for each step, without the time that it needs when nothing happens. The program
draws its window too, and it can draw several letters at once. So a comparison with the engine alone has limits.
The terminal needs the macOS permission "Accessibility". Close all documents in Hancom's program first. The script starts the program
again before each round, because it becomes slower with each document that it opened. Its window must stay in front:
the script stops when another program comes to the front. It works with a copy of each document. Without a DOCUMENT it takes those
of measure/cases/program.mjs. `--only` measures some steps again and keeps the other times in OUT.json. `--pictures` saves a picture of
the window at the place of the edits, after the copy, in the table and after the new rows. Its lowest line shows the page and the
number of copied letters: check both.
Strikethrough and highlight have no key in this program, so there is no time for them.
"""
import datetime, json, os, re, shutil, statistics, subprocess, sys, tempfile, time

NAME = 'Hancom Office HWP'
PAGE = 'key code 121 using {option down, shift down}'
SCREEN = 'key code 121 using shift down'
# How often "one page down" leads to a page near the middle: page 11, 16, 87, 146 and 58 of the file. HWP jumps over some pages, and
# its lowest line shows the printed page number (14 for page 16, and 127 for page 146). Then the keys that select about two pages. In
# columns and in a long table, "one page" does not select a page, so there it is a number of screens. The number is for a window of
# 1510 × 984 points and a view of 143 %. The last value is how many pages down the object before the caret is a table.
DOCUMENTS = {
    'samples/exam_kor.hwp': (10, SCREEN, 6, 1),
    'samples/k-water-rfp-2024.hwp': (15, PAGE, 2, 0),
    'samples/issue10486/cheongju-taxi-report-173p.hwp': (86, PAGE, 2, 0),
    'samples/issue10455/cheonan-waste-plan-full-252p.hwp': (145, PAGE, 2, 0),
    'samples/issue1949_giant_cell_nested_tables_perf.hwp': (57, SCREEN, 5, None),
}


def two(first, second):
    """A format and the one that takes it back, as two edits."""
    return f'{first}\n        delay 0.03\n        {second}'


# The place is the middle of the document. Each step has a name, the keys for one time, and the number of times.
# The names of the formats are those of measure/cases/formats.mjs. After each format the letters look as before.
FORMATS = {
    'Italic': ('keystroke "i" using command down', 20),
    'Underline': ('keystroke "u" using command down', 20),
    'Color of the text': (two('keystroke "m" using control down\n        keystroke "r"',
                              'keystroke "m" using control down\n        keystroke "k"'), 10),
    'Larger letters': ('keystroke "e" using {command down, shift down}', 10),
    'Smaller letters': ('keystroke "r" using {command down, shift down}', 10),
    'A new font': (two('keystroke "f" using {command down, option down}', 'keystroke "g" using {command down, option down}'), 10),
    'Superscript': ('keystroke "p" using {command down, control down}', 20),
    'Narrow letters': (two('keystroke "j" using {command down, shift down}', 'keystroke "k" using {command down, shift down}'), 10),
    'More space between letters': (two('keystroke "w" using {command down, shift down}', 'keystroke "n" using {command down, shift down}'), 10),
}
KEYS = {
    # The first steps, because new paragraphs change what the keys select.
    'paste about two pages': ('keystroke "v" using command down', 4),
    'undo the paste': ('keystroke "z" using command down', 4),
    'letter': ('keystroke "a"', 100),
    'return': ('key code 36', 30),
    'undo a return': ('keystroke "z" using command down', 20),
    'bold': ('keystroke "b" using command down', 20),
    **FORMATS,
}
# The table before the place. The keys select it, and go to the end of the text in its first cell. The document with one giant table
# has no such steps, because its place is in a cell already.
NEW_TABLE, UNDO_TABLE = 'new table', 'undo the new table'
CELL = {
    'letter in a cell': ('keystroke "a"', 50),
    'bold in a cell': ('keystroke "b" using command down', 20),
    'underline in a cell': ('keystroke "u" using command down', 20),
    'larger letters in a cell': ('keystroke "e" using {command down, shift down}', 5),
    'new row': ('key code 36 using control down', 5),
    'delete the row': ('key code 51 using control down', 5),
}


def script(text):
    done = subprocess.run(['osascript', '-e', text], capture_output=True, text=True)
    if done.returncode:
        sys.exit(done.stderr.strip())
    return done.stdout.strip()


def keys(text, times=1, pause=0.03):
    script(f'''tell application "System Events"
      repeat {times} times
        if not (frontmost of process "{NAME}") then error "NOT IN FRONT"
        {text}
        delay {pause}
      end repeat
    end tell''')


def processor(pid):
    parts = subprocess.run(['ps', '-o', 'time=', '-p', pid], capture_output=True, text=True).stdout.strip().split(':')
    return sum(float(part) * 60 ** index for index, part in enumerate(reversed(parts))) * 1000


def settled(pid, rest):
    """The processor time when the program has nothing more to do."""
    before = processor(pid)
    quiet = 0
    while quiet < 3:
        time.sleep(0.25)
        now = processor(pid)
        quiet = quiet + 1 if now - before <= rest * 0.25 + 20 else 0
        before = now
    return before


def running():
    return subprocess.run(['pgrep', '-x', NAME], capture_output=True, text=True).stdout.strip()


def windows():
    return script(f'''tell application "System Events" to tell process "{NAME}"
      set AppleScript's text item delimiters to linefeed
      return (name of windows) as text
    end tell''').splitlines()


def started():
    """Starts the program again, and gives its process. It never closes a document of the user, and never installs an update."""
    if running():
        if any(name and not name.startswith('빈 문서') for name in windows()):
            sys.exit('Close all documents in the program first.')
        script(f'tell application "{NAME}" to quit')
        for _ in range(60):
            if not running():
                break
            time.sleep(0.5)
        else:
            sys.exit('The program does not stop.')
        time.sleep(2)
    subprocess.run(['open', '-a', NAME], check=True)
    time.sleep(8)
    script(f'''tell application "System Events" to tell process "{NAME}"
      if exists window "한컴 자동 업데이트" then click button "취소" of window "한컴 자동 업데이트"
    end tell''')
    time.sleep(3)
    return running()


def option(name, value=None):
    if name not in sys.argv:
        return value
    at = sys.argv.index(name)
    sys.argv.pop(at)
    return sys.argv.pop(at)


def main():
    rounds, pictures, only = int(option('--rounds', '3')), option('--pictures'), option('--only')
    only = only and only.split(',')
    out, files = sys.argv[1], sys.argv[2:] or list(DOCUMENTS)
    version = subprocess.run(['defaults', 'read', f'/Applications/{NAME}.app/Contents/Info', 'CFBundleShortVersionString'],
                             capture_output=True, text=True).stdout.strip()
    results = json.load(open(out))['documents'] if only else {}
    for turn in range(rounds):
        for file, row in measure(started(), files, only, pictures if turn == 0 else None):
            for what, value in row.items():
                if what not in ('window', 'saved'):
                    of = results.setdefault(file, {})
                    of[what] = (of[what] if turn else []) + [value]
            print(turn + 1, file, row, flush=True)
            json.dump({'program': f'Hancom Office HWP for Mac {version}', 'date': str(datetime.date.today()),
                       'unit': 'ms of processor time of the full program', 'documents': results}, open(out, 'w'), indent=1, ensure_ascii=False)


def measure(pid, files, only, pictures):
    with tempfile.TemporaryDirectory() as folder:
        for file in files:
            copy = os.path.join(folder, os.path.basename(file))
            shutil.copy(file, copy)
            name = os.path.basename(file)
            down, select, times_selected, table = DOCUMENTS.get(file) or (max(1, pages(file) // 2), PAGE, 2, 0)
            # An empty window. The document opens in it, so the time does not contain the work for a new window.
            subprocess.run(['open', '-a', NAME], check=True)
            time.sleep(2)
            start, first = time.time(), processor(pid)
            time.sleep(2)
            rest = (processor(pid) - first) / (time.time() - start)
            row = {}

            def step(what, count, act):
                begin, before = time.time(), settled(pid, rest)
                begin = time.time()
                act()
                after = settled(pid, rest)
                row[what] = round(max(0, after - before - rest * (time.time() - begin)) / count, 2)

            def opened():
                subprocess.run(['open', '-a', NAME, copy], check=True)
                for _ in range(200):
                    time.sleep(0.1)
                    if script(f'tell application "System Events" to tell process "{NAME}" to get (name of windows) as text').startswith(name):
                        return
                sys.exit(f'{name} does not open')

            if not only or 'open' in only:
                step('open', 1, opened)
            else:
                opened()
            if not only:
                row['memory MB'] = round(int(subprocess.run(['ps', '-o', 'rss=', '-p', pid], capture_output=True, text=True).stdout) / 1024)
            # One page down. Without the option key it is one screen.
            keys('key code 121 using option down', down, 0.08)
            keys('key code 124', 2)

            def picture(what):
                if pictures:
                    time.sleep(1)
                    box = script(f'tell application "System Events" to tell process "{NAME}" to get {{position, size}} of window 1').replace(' ', '')
                    subprocess.run(['screencapture', '-x', '-R' + box, os.path.join(pictures, f'{name}-{what}.png')], check=True)

            picture('place')
            for what, (key, times) in KEYS.items():
                if only and what not in only:
                    continue
                if what == 'bold':
                    keys('key code 124 using shift down', 3)
                if what == 'paste about two pages':
                    keys('key code 124', 1)
                    keys(select, times_selected, 0.15)
                    keys('keystroke "c" using command down')
                    picture('copied')
                    keys('key code 124', 1)
                step(what, times * (2 if '\n        delay 0.03\n' in key else 1), lambda: keys(key, times))
            if table is not None and (not only or NEW_TABLE in only):
                tables(step, row)
            if table is not None and (not only or any(what in only for what in CELL)):
                if table:
                    keys('key code 121 using option down', table, 0.2)
                keys('key code 103 using control down', 1, 0.7)
                keys('key code 96', 1, 0.5)
                keys('key code 36', 1, 0.5)
                for what, (key, times) in CELL.items():
                    if what == 'bold in a cell':
                        picture('cell')
                        keys('key code 123 using shift down', 3)
                    if what == 'new row':
                        keys('key code 124', 1)
                    step(what, times, lambda: keys(key, times))
                    if what == 'new row':
                        picture('rows')
                keys('key code 53 using shift down')
            if not only or 'save' in only:
                step('save', 1, lambda: keys('keystroke "s" using command down'))
            time.sleep(0.5)
            row['window'] = script(f'tell application "System Events" to tell process "{NAME}" to get (name of windows) as text')
            script(f'tell application "System Events" to tell process "{NAME}" to click menu item "문서 닫기" of menu 1 of menu bar item "파일" of menu bar 1')
            time.sleep(1)
            script(f'''tell application "System Events" to tell process "{NAME}"
              if (count of windows) > 0 and (subrole of window 1) is "AXDialog" and exists button "저장 안 함" of window 1 then click button "저장 안 함" of window 1
            end tell''')
            time.sleep(1)
            row['saved'] = os.path.getsize(copy) != os.path.getsize(file)
            yield file, row


def tables(step, row):
    """Makes a table of 8 rows and 4 columns three times, and takes it back. The time does not contain the work to open the dialog."""
    dialog = f'tell application "System Events" to tell process "{NAME}" to '
    made, undone = [], []
    for _ in range(3):
        keys('keystroke "n" using control down\n        keystroke "t"', 1, 1)
        for field, value in ((1, '8'), (2, '4')):
            if script(f'{dialog}get value of text field {field} of window "표 만들기"') != value:
                script(f'{dialog}set value of text field {field} of window "표 만들기" to "{value}"')
        step(NEW_TABLE, 1, lambda: keys('key code 36'))
        step(UNDO_TABLE, 1, lambda: keys('keystroke "z" using command down'))
        made.append(row[NEW_TABLE])
        undone.append(row[UNDO_TABLE])
    row[NEW_TABLE], row[UNDO_TABLE] = statistics.median(made), statistics.median(undone)


def pages(file):
    engine = os.environ.get('RHWP', 'target/release/rhwp')
    text = subprocess.run([engine, 'info', file], capture_output=True, text=True).stdout
    return int(re.search(r'Pages: (\d+)', text)[1])


if __name__ == '__main__':
    main()
