#!/usr/bin/env python3
"""Measures how long Hancom Office HWP for Mac works for common edits.

    python3 tools/hancom_mac/times.py OUT.json DOCUMENT...

It gives the processor time of the full program for each step, without the time that it needs when nothing happens. The program
draws its window too, and it can draw several letters at once. So a comparison with the engine alone has limits.
The terminal needs the macOS permission "Accessibility". Close all documents in Hancom's program first. Its window must stay in front:
the script stops when another program comes to the front. It works with a copy of each document.
"""
import json, os, re, shutil, statistics, subprocess, sys, tempfile, time

NAME = 'Hancom Office HWP'
# The place is the middle of the document. Each step has a name, the keys for one time, and the number of times.
KEYS = {
    'letter': ('keystroke "a"', 100),
    'return': ('key code 36', 30),
    'undo a return': ('keystroke "z" using command down', 20),
    'bold': ('keystroke "b" using command down', 20),
    'paste about two pages': ('keystroke "v" using command down', 4),
    'undo the paste': ('keystroke "z" using command down', 4),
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


def main():
    out, files = sys.argv[1], sys.argv[2:]
    pid = subprocess.run(['pgrep', '-x', NAME], capture_output=True, text=True).stdout.split()
    if not pid:
        sys.exit('Start the program first.')
    pid = pid[0]
    results = {}
    with tempfile.TemporaryDirectory() as folder:
        for file in files:
            copy = os.path.join(folder, os.path.basename(file))
            shutil.copy(file, copy)
            name = os.path.basename(file)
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

            step('open', 1, opened)
            row['memory MB'] = round(int(subprocess.run(['ps', '-o', 'rss=', '-p', pid], capture_output=True, text=True).stdout) / 1024)
            count = int(os.environ.get('PAGES', '0')) or pages(file)
            keys('key code 121', max(1, count // 2), 0.02)
            keys('key code 124', 2)
            for what, (key, times) in KEYS.items():
                if what == 'bold':
                    keys('key code 124 using shift down', 3)
                if what == 'paste about two pages':
                    keys('key code 124', 1)
                    keys('key code 121 using shift down', 3)
                    keys('keystroke "c" using command down')
                    keys('key code 124', 1)
                step(what, times, lambda: keys(key, times))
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
            results[file] = row
            print(name, row, flush=True)
            json.dump(results, open(out, 'w'), indent=1, ensure_ascii=False)


def pages(file):
    engine = os.environ.get('RHWP', 'target/release/rhwp')
    text = subprocess.run([engine, 'info', file], capture_output=True, text=True).stdout
    return int(re.search(r'Pages: (\d+)', text)[1])


main()
