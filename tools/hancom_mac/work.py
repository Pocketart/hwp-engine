#!/usr/bin/env python3
"""Does the realistic work of measure/work/scenes.mjs in Hancom Office HWP for Mac, and measures the time until the screen shows it.

    python3 tools/hancom_mac/work.py measure/results/hancom-mac-work.json [--pictures FOLDER] [--keep FOLDER] [PART...]

The parts have the names of measure/work/scenes.mjs, for example write-report. Each part needs 1 to 4 minutes, and all of them about 30.
A part that you do again replaces its old times in OUT.json. A scene has the times of all its parts. `--pictures` saves pictures of the
pasted tables, and `--keep` the documents after the work.

The times are from the key or the click to the first picture of the window that shows a change, as screen_times.swift reads them.
The script works with copies of the documents. Its window must stay in front: it stops when another program comes to the front.
Close all documents in Hancom's program first. The terminal needs the permissions "Accessibility" and "Screen Recording".

The keys are those of a person: an English keyboard and the Korean keyboard with two sets. The texts, the places and the speed come from
measure/work/scenes.mjs. The script takes the real speed of each text, without the short wait after each change of the language. If all
texts of a part are more than 5 percent slower, the part does not count. macOS needs the input sources "ABC" and "2-Set Korean". The old
input source comes back at the end.

What is different from the work in a browser: strikethrough, highlight and the alignments have no key, so the script clicks their
buttons. The buttons are at the places of a window that fills a screen of 1680 points.
"""
import datetime, json, os, shutil, statistics, subprocess, sys, tempfile, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from times import NAME, option, script, started

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
WORK = os.path.join(ROOT, 'target/hancom-mac')
CODES = {'Return': 36, 'Tab': 48, 'Backspace': 51, 'Escape': 53, 'Delete': 117, 'Left': 123, 'Right': 124, 'Down': 125, 'Up': 126, 'Home': 115,
         'End': 119, 'F5': 96, 'F7': 98, 'F8': 100, 'F11': 103, **{one: code for one, code in zip('asdfghzxcvbqweryt', [0, 1, 2, 3, 5, 4, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17])},
         **{one: code for one, code in zip('ioulkjmnp', [34, 31, 32, 37, 40, 38, 46, 45, 35])}}
# The part of the window with the pages, and the buttons of the toolbar, in points.
AREA = [110, 190, 1120, 770]
BUTTONS = {'strikethrough': (757, 128), 'highlight': (842, 128), 'justify': (893, 128), 'left': (919, 128), 'right': (945, 128), 'center': (971, 128)}
SPACING = (1073, 128)
FOUND = [172, 234, 110]
# The work of all three programs: the texts, the places, the documents, and the speed. PACE and FAST are the ms between two keys.
DATA = json.loads(subprocess.run(['node', os.path.join(ROOT, 'measure/work/scenes.mjs'), '--json'], capture_output=True, text=True, check=True).stdout)
SCRIPTS = DATA['scripts']
WORDS, PACE, FAST = (DATA['speed'][name] for name in ('words', 'pace', 'fast'))
# The programs of macOS that work for the window of HWP and for its pictures. The results also have the work of all others. macOS
# itself works more while a window is in front, so this number has no limit here.
BESIDE = f'{NAME},WindowServer,replayd,screen_times,osascript,System Events,python,Python'


class Wrong(Exception):
    """The program did something else than the work needs."""


class Hancom:
    """One document in the window of the program."""
    def __init__(self, tool, file, pictures=None):
        self.steps, self.cannot, self.typed, self.sent, self.pictures = {}, [], [], [], pictures
        # The program removes files that begin with its name from the folder for temporary files, so this is another folder.
        self.folder = tempfile.mkdtemp(dir=WORK)
        self.pid = started()
        self.reader = subprocess.Popen([tool, self.pid], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.answer()
        self.order('area', box=AREA)
        self.file = None
        if file:
            self.file = os.path.join(self.folder, os.path.basename(file))
            shutil.copy(os.path.join(ROOT, file), self.file)
            self.opened = self.order('open', file=self.file, limit=60000)['times'][0]

    def answer(self):
        line = self.reader.stdout.readline()
        answer = json.loads(line) if line else {'error': 'The reader of the screen stopped'}
        if 'error' in answer:
            sys.exit(answer['error'])
        return answer

    def order(self, what, **values):
        self.reader.stdin.write(json.dumps({'do': what, **values}) + '\n')
        self.reader.stdin.flush()
        return self.answer()

    def close(self, keep=None):
        """Saves the copy, closes the document and ends the program. Gives the saved file."""
        if self.file:
            self.press('command+s')
            time.sleep(1.5)
        else:
            self.press('command+a')
            self.press('command+c')
        self.reader.stdin.close()
        self.reader.wait(timeout=20)
        close_document()
        if keep and self.file:
            shutil.copy(self.file, keep)
        text = texts_of(self.file) if self.file else subprocess.run(['pbpaste'], capture_output=True, text=True).stdout
        # The paragraphs of a text must be there one after the other. Spaces do not count.
        lines = lambda some: '\n'.join(''.join(line.split()) for line in some.replace('\r\n', '\n').replace('\r', '\n').split('\n'))
        missing = [one for one in self.typed if lines(one) not in lines(text)]
        shutil.rmtree(self.folder)
        return missing

    # What a person does.
    def note(self, kind, *times):
        self.steps.setdefault(kind, []).extend(round(one, 1) for one in times if one is not None)

    def press(self, *names, kind=None, limit=4000, each=None):
        """Presses keys one after the other, for example 'command+b'. Each one waits for the result of the one before."""
        keys = [{'code': CODES[name.split('+')[-1]], 'held': name.split('+')[:-1]} for name in names]
        times = self.order('keys', keys=keys, limit=limit if kind or limit > 4000 else 400, **({'each': each} if each else {}))['times']
        if kind:
            if times[-1] is None:
                raise Wrong(f'{kind}: the window shows no result of {names[-1]}')
            self.note(kind, times[-1])
        return times[-1]

    def type(self, kind, text, each=PACE):
        """Types a text with its mistakes. Takes the times of the letters that one can see."""
        keys, clean, at = [], [], 0
        add = lambda one: keys.extend(presses(one) if isinstance(one, str) else [one])
        while at < len(text):
            sign = text[at]
            if sign == '{':
                end = text.index('}', at)
                wrong = text[at + 1:end]
                for one in wrong:
                    add(one)
                # Backspace removes the signs of the last Korean letter one after the other, and then whole letters.
                keys += [{'code': CODES['Backspace']}] * (len(wrong) - 1 + len(presses(wrong[-1])))
                at = end + 1
                continue
            add({'code': CODES['Return']} if sign == '\n' else {'code': CODES['Tab']} if sign == '\t' else sign)
            clean.append(sign)
            at += 1
        answer = self.order('keys', keys=keys, each=each)
        # A space and a tab change no pixels, so there is no time for them. Return moves the caret to another line, and all text below it.
        for time_, one in zip(answer['times'], keys):
            if one['code'] not in BLANK:
                self.note('new paragraph' if one['code'] == CODES['Return'] else kind, time_)
        count, ms, pause = answer['sent']
        if each == PACE:
            self.sent.append((count, ms, pause))
        clean = ''.join(clean)
        self.typed += [part for part in clean.split('\t') if part.strip()]
        return clean

    def find(self, text, nth=0):
        """Looks for a text with the search of the program. Gives the boxes of its lines on the screen."""
        self.press('command+f')
        self.press('command+a')
        self.order('keys', keys=[{'code': 0, 'text': one, 'source': 'en'} for one in text], each=6)
        self.press('Return')
        self.order('rest')
        lines = self.order('lines', color=FOUND)['lines']
        if not lines:
            raise Wrong(f'The search does not find "{text}"')
        return lines

    def click(self, x, y, kind=None, clicks=1):
        time = self.order('mouse', points=[[x, y]], clicks=clicks, limit=4000 if kind else 300)['times'][0]
        if kind:
            self.note(kind, time)

    def caret(self, text, after=False, kind=None, middle=False):
        lines = self.find(text)
        x, y, width, height = lines[-1 if after else 0]
        self.click(x + width / 2 if middle else x + width + 1 if after else x + 1, y + height / 2, kind)

    def select(self, first, last, kind=None):
        """Selects from the start of a text to the end of another one with the mouse."""
        self.find(first)
        end = self.find(last)[-1]
        start = self.find(first)[0]
        again = self.find(last)[-1]
        if end != again:
            raise Wrong(f'"{first}" and "{last}" are not on the screen at the same time')
        time = self.order('mouse', points=[[start[0] + 1, start[1] + start[3] / 2], [end[0] + end[2] + 1, end[1] + end[3] / 2]], limit=3000)['times'][0]
        if kind:
            self.note(kind, time)

    def button(self, name, kind):
        time = self.order('mouse', points=[BUTTONS[name]], limit=4000)['times'][0]
        if time is None:
            raise Wrong(f'{name}: the window shows no result')
        self.note(kind, time)

    def empty_before(self, text):
        self.caret(text)
        self.press('Home')
        self.press('Return')
        self.press('Up')

    def new_table(self, rows, columns):
        self.press('control+n')
        self.press('t')
        time.sleep(1)
        window = f'tell application "System Events" to tell process "{NAME}" to '
        for field, value in ((1, rows), (2, columns)):
            script(f'{window}set value of text field {field} of window "표 만들기" to "{value}"')
        time.sleep(0.3)
        self.press('Return', kind='new table')

    def copy_table(self, text):
        """Selects the table around a text, and copies it."""
        # After shift+Escape, the caret is before or after the table. F11 does not select each table. If a table stands in the line as a
        # letter, Shift and an arrow select it.
        for key in ('shift+F11', 'F11', 'shift+Right', 'shift+Left'):
            self.caret(text, middle=True)
            self.press('shift+Escape')
            self.press(key)
            self.order('copy', text='')
            self.press('command+c')
            time.sleep(0.5)
            if text in subprocess.run(['pbpaste'], capture_output=True, text=True).stdout:
                return
        raise Wrong(f'The program does not copy the table with "{text}"')

    def picture(self, name):
        if self.pictures:
            os.makedirs(self.pictures, exist_ok=True)
            self.order('picture', file=os.path.join(self.pictures, f'hwp-{name}.png'))


FIRST = ['r', 'R', 's', 'e', 'E', 'f', 'a', 'q', 'Q', 't', 'T', 'd', 'w', 'W', 'c', 'z', 'x', 'v', 'g']
VOWELS = ['k', 'o', 'i', 'O', 'j', 'p', 'u', 'P', 'h', 'hk', 'ho', 'hl', 'y', 'n', 'nj', 'np', 'nl', 'b', 'm', 'ml', 'l']
LAST = ['', 'r', 'R', 'rt', 's', 'sw', 'sg', 'e', 'f', 'fr', 'fa', 'fq', 'ft', 'fx', 'fv', 'fg', 'a', 'q', 'qt', 't', 'T', 'd', 'w', 'c', 'z', 'x', 'v', 'g']
LETTERS = {**{one: code for one, code in CODES.items() if len(one) == 1}, **dict(zip('1234567890-=[];\',./\\ ', [18, 19, 20, 21, 23, 22, 26, 28, 25, 29, 27, 24, 33, 30, 41, 39, 43, 47, 44, 42, 49]))}
SHIFTED = dict(zip('!@#$%^&*()_+{}:"<>?|', "1234567890-=[];',./\\"))
BLANK = {48, 49}


def presses(sign):
    """The keys for a sign: two to five keys of the Korean keyboard, a key of the English one, or a sign that no key has."""
    value = ord(sign) - 0xAC00
    if 0 <= value < 11172:
        return [{'code': LETTERS[key.lower()], 'held': ['shift'] if key.isupper() else [], 'source': 'ko'}
                for key in FIRST[value // 588] + VOWELS[value % 588 // 28] + LAST[value % 28]]
    key = SHIFTED.get(sign, sign.lower())
    if key not in LETTERS:
        return [{'code': 0, 'text': sign, 'source': 'en'}]
    return [{'code': LETTERS[key], 'held': ['shift'] if sign in SHIFTED or sign.isupper() else [], **({'source': 'en'} if sign.isalpha() else {})}]


def texts_of(file):
    """All texts of a saved file, as the engine of this repository reads them."""
    done = subprocess.run(['node', os.path.join(ROOT, 'measure/work/files.mjs'), 'texts', file], capture_output=True, text=True)
    if done.returncode:
        raise Wrong(f'The engine does not open the saved file: {done.stderr.strip()[:200]}')
    return done.stdout


# The parts.
def write_new(work, texts, places, files):
    with work(None) as one:
        # An empty document, as a person sees it after the start of the program.
        one.type('letter', SCRIPTS['new'])
        one.type('fast letter', SCRIPTS['fast'], FAST)


def write_report(work, texts, places, files):
    with work(files['report']) as one:
        for place, text in SCRIPTS['report'].items():
            one.caret(places['report'][place], kind='click')
            one.type('letter', text)
            one.picture(f'report {place}')
        one.type('fast letter', SCRIPTS['fast'], FAST)


def write_columns(work, texts, places, files):
    with work(files['exam']) as one:
        for language, text in SCRIPTS['exam'].items():
            one.caret(places['exam'][language], kind='click')
            one.type('letter', text)


def write_cell(work, texts, places, files):
    with work(files['form']) as one:
        one.caret(places['form']['cell'], after=True, kind='click')
        one.type('letter', SCRIPTS['cell'])


def write_table(work, texts, places, files):
    with work(files['notice']) as one:
        one.empty_before(places['notice']['table'])
        one.type('letter', SCRIPTS['notice'])
        one.new_table(4, 3)
        one.type('letter', '\t'.join('\t'.join(row) for row in texts['cells']))


FORMATS = [('bold', ['command+b'], ['command+b']), ('italic', ['command+i'], ['command+i']), ('underline', ['command+u'], ['command+u']),
           ('strikethrough', None, None), ('color', ['control+m', 'r'], ['control+m', 'k']), ('highlight', None, 'undo'),
           ('larger', ['command+shift+e'], ['command+shift+r']), ('font', ['command+option+f'], ['command+option+g']),
           ('center', None, None), ('right', None, None), ('left', None, None)]


def formats(one, cells=False):
    """Gives each format to the selection, and takes it back."""
    for name, keys, back in sorted(FORMATS, key=lambda one: cells and one[2] == 'undo'):
        aligns = name in ('center', 'right', 'left')
        # In a cell, one line looks the same at the left and with straight ends. An undo ends the selection of the cells, so the format
        # that needs it is the last one.
        if name == 'left' and cells:
            continue
        if name == 'font' and cells:
            # The key for the next font does nothing if the selected cells have different fonts.
            time_ = one.press(*keys)
            if time_ is None:
                one.cannot.append('change the font of cells with different fonts by key')
                continue
            one.note('format', time_)
        elif keys:
            one.press(*keys, kind='format')
        else:
            one.button(name, 'format')
        if back == 'undo':
            one.press('command+z', kind='take back')
        elif aligns:
            one.button('justify', 'take back')
        else:
            one.press(*back, kind='take back') if back else one.button(name, 'take back')


def format_text(work, texts, places, files):
    with work(files['press']) as one:
        place = places['press']
        one.caret(place['word'])
        one.press(*['shift+Right'] * len(place['word']), kind='select')
        formats(one)
        one.press('Right')
        one.select(place['sentence'][:12], place['sentence'][-12:], kind='select')
        formats(one)
        one.press('Right')
        one.select(place['paragraphs'][0], '확인했다.', kind='select')
        formats(one)


def format_table(work, texts, places, files):
    with work(files['study']) as one:
        place = places['study']
        # A click near the line of a cell selects the cell, so this one is in the middle of the text.
        one.caret(place['row'], middle=True)
        one.press('Escape')
        one.press('F5')
        one.press('F5')
        one.press('Right', 'Right', kind='select')
        one.picture('selected row')
        formats(one, cells=True)
        one.picture('formats of a row')
        one.press('Escape')
        one.select(*place['paragraph'], kind='select')
        formats(one, cells=True)


def rework(work, texts, places, files):
    with work(files['law']) as one:
        place = places['law']
        one.select(*place['moved'], kind='select')
        one.press('command+x', kind='edit')
        one.caret(place['target'])
        one.press('Home')
        one.press('command+v', kind='edit')
        one.press('Return', kind='edit')
        one.caret(place['divided'])
        one.press('Return', kind='edit')
        one.press('Backspace', kind='edit')
        one.select(*place['sentence'], kind='select')
        one.press('Delete', kind='edit')
        one.order('copy', text=texts['plain'])
        one.caret(place['end'], after=True)
        one.press('Return', kind='edit')
        one.press('command+v', kind='edit')
        one.caret(place['row'])
        one.press('control+Return', kind='edit')
        # The program selects cells of both rows. Escape ends this, and the caret is in the new row.
        one.press('Escape')
        one.press('shift+Tab')
        one.picture('new row')
        one.type('letter', '\t'.join(['3-1차 개정', '1993. 11. 30', '2개 업종 추가 (수수료 12.5%)', '총 90개 품목, 1,556개 ✅']))
        one.typed.clear()
        for _ in range(10):
            one.press('command+z', kind='undo')
        for _ in range(10):
            one.press('command+shift+z', kind='redo')


def session(work, texts, places, files, seconds=180):
    with work(files['report']) as one:
        place = places['report']
        one.caret(place['end'], after=True, kind='click')
        sentences = texts['english'][1:] + texts['korean']
        until, n = time.time() + seconds, 0
        while time.time() < until:
            n += 1
            head = '' if n % 2 else '\n\n' + texts['heads']['korean']
            one.type('letter', f'{head}\n{n}) {sentences[n * 3 % len(sentences)].rstrip()}')
            one.press(*['Left'] * 4, each=60)
            one.press(*['shift+Left'] * 10, each=60)
            one.press(['command+b', 'command+i', 'command+u'][n % 3], kind='format')
            if n % 2 == 0:
                one.press('command+z', kind='edit')
                one.press('command+shift+z', kind='edit')
            if n % 3 == 2 and (n - 2) // 3 < len(place['rows']):
                # These cells are so low that each click is near a line and selects the cell. Escape ends this, and the caret stays there.
                one.caret(place['rows'][(n - 2) // 3], middle=True)
                one.press('Escape')
                one.press('Tab')
                one.type('letter', f'{n} 확인')
                one.caret(f'{n}) ' + visible(sentences[n * 3 % len(sentences)])[:20], after=True)
                one.press('Down')
            one.press('End')


def visible(text):
    """A text without the mistakes."""
    while '{' in text:
        text = text[:text.index('{')] + text[text.index('}') + 1:]
    return text


def first(work, texts, places, files):
    with work(files['report']) as one:
        window = f'tell application "System Events" to tell process "{NAME}" to '
        script(f'{window}click menu item "찾아가기..." of menu 1 of menu item "찾기" of menu 1 of menu bar item "편집" of menu bar 1')
        time.sleep(1)
        one.press('command+a')
        one.order('keys', keys=[key for sign in str(places['report']['page']) for key in presses(sign)], each=10)
        before = {kind: len(times) for kind, times in one.steps.items()}
        one.press('Return', kind='go to the page')
        one.click(AREA[0] + AREA[2] / 2 - 60, AREA[1] + AREA[3] / 2, kind='click')
        one.type('first letter', 'w')
        one.note('open', one.opened)
        one.note('all', sum(one.steps[kind][before.get(kind, 0)] for kind in ('open', 'go to the page', 'click', 'first letter')))
        one.type('letter', 'aste is first')
        one.typed.clear()
        one.typed.append('waste is first')
        one.picture('first letter')


def pasted(one, what, before, text):
    """Pastes before a text, types a letter in the new table, takes both back and does them again."""
    one.empty_before(before)
    time_ = one.press('command+v', limit=30000)
    one.order('rest')
    if time_ is None:
        one.cannot.append(f'show the {what.split()[0]} table after a paste {what.split(maxsplit=1)[1]}')
        one.picture(f'no paste {what}')
        return
    one.note('paste', time_)
    one.picture(f'pasted {what}')
    one.press('command+z', kind='undo', limit=30000)
    one.press('command+shift+z', kind='redo', limit=30000)


def tables(name):
    """The part that copies one of the three tables."""
    return lambda work, texts, places, files: paste_table(name, work, places, files)


def paste_table(wanted, work, places, files):
    for name, text, spots in (
            ('small', places['insurance']['table'], [('below itself', None, places['insurance']['below']), ('into a cell', None, places['insurance']['inCell']), ('into the press release', 'press', places['press']['before'])]),
            ('rich', places['form']['rich'], [('below itself', None, places['form']['below']), ('into a cell', None, places['form']['inCell']), ('into the press release', 'press', places['press']['before'])]),
            ('large', places['trip']['table'], [('below itself', None, places['trip']['below']), ('into the report of 252 pages', 'report', places['report']['end'])])):
        if name != wanted:
            continue
        here = {'small': 'insurance', 'rich': 'form', 'large': 'trip'}[name]
        with work(files[here]) as one:
            one.copy_table(text)
            for what, other, before in spots:
                if not other:
                    pasted(one, f'{name} {what}', before, text)
        for what, other, before in spots:
            if other:
                with work(files[other]) as one:
                    pasted(one, f'{name} {what}', before, text)


def photos(file):
    """The part that fills a table in one of the two documents."""
    return lambda work, texts, places, files: photo_table(file, work, texts, places, files)


def photo_table(file, work, texts, places, files, count=40):
    folder = tempfile.mkdtemp(dir=WORK)
    subprocess.run(['node', os.path.join(ROOT, 'measure/work/files.mjs'), 'photos', folder, str(count)], check=True)
    pictures = sorted(os.listdir(folder))
    with work(files[file]) as one:
        one.empty_before(places[file]['photos'])
        one.new_table(count // 4, 4)
        for n, name in enumerate(pictures):
            one.order('copy', file=os.path.join(folder, name))
            one.press('command+v', kind='photo', limit=15000)
            one.type('caption letter', '\n' + texts['captions'][n], PACE if n < 5 or n >= count - 5 else FAST)
            if n < count - 1:
                one.press('Tab')
        one.picture(f'photos in {file}')
    shutil.rmtree(folder)


PARTS = {'write-new': write_new, 'write-report': write_report, 'write-columns': write_columns, 'write-cell': write_cell, 'write-table': write_table,
         'format-text': format_text, 'format-table': format_table, 'rework': rework, 'session': session, 'first': first,
         'tables-small': tables('small'), 'tables-rich': tables('rich'), 'tables-large': tables('large'),
         'photos-plan': photos('plan'), 'photos-report': photos('report')}


def main():
    pictures, keep = option('--pictures'), option('--keep')
    # The editors fill only a part of the table in the plan, and all of it in the report. So HWP does only the report, if nobody names the plan.
    out, parts = sys.argv[1], sys.argv[2:] or [name for name in PARTS if name != 'photos-plan']
    tool = os.path.join(WORK, 'screen_times')
    os.makedirs(WORK, exist_ok=True)
    source = os.path.join(HERE, 'screen_times.swift')
    if not os.path.exists(tool) or os.path.getmtime(tool) < os.path.getmtime(source):
        subprocess.run(['swiftc', '-O', source, '-o', tool], check=True)
    version = subprocess.run(['defaults', 'read', f'/Applications/{NAME}.app/Contents/Info', 'CFBundleShortVersionString'], capture_output=True, text=True).stdout.strip()
    results = json.load(open(out)) if os.path.exists(out) else {'parts': {}}
    for name in parts:
        steps, cannot, problems, sent, begin = {}, [], [], [], time.time()
        quiet = subprocess.Popen(['node', os.path.join(ROOT, 'measure/work/quiet.mjs'), '--beside', BESIDE], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

        class Work:
            """A document for one piece of the work. A fault ends only this piece."""
            def __init__(self, file):
                self.file = file

            def __enter__(self):
                self.one = Hancom(tool, self.file, pictures)
                return self.one

            def __exit__(self, kind, error, _):
                if kind and not issubclass(kind, Wrong):
                    return False
                if kind:
                    problems.append(f'{os.path.basename(self.file or "empty document")}: {error}')
                    self.one.picture(f'fault {name} {len(problems)}')
                if keep:
                    os.makedirs(keep, exist_ok=True)
                missing = self.one.close(os.path.join(keep, f'{name}-{os.path.basename(self.file)}') if keep and self.file else None)
                if missing:
                    problems.append(f'The saved file does not have {len(missing)} texts, for example "{missing[0][:80]}"')
                else:
                    for step, times in self.one.steps.items():
                        steps.setdefault(step, []).extend(times)
                print(f'  {name}, {os.path.basename(self.file or "empty document")}, {time.time() - begin:.0f} s, {problems}', file=sys.stderr, flush=True)
                cannot.extend(self.one.cannot)
                sent.extend(self.one.sent)
                return True

        PARTS[name](Work, DATA['texts'], DATA['places'], DATA['files'])
        others = json.loads(quiet.communicate()[0])
        speed = speed_of(sent)
        if speed and speed['words'] < WORDS * 0.95:
            problems.append(f"The typing was too slow: {speed['words']} words in a minute, and not {WORDS:.0f}")
            steps = {}
        results['parts'][name] = {'seconds': round(time.time() - begin), 'speed': speed, 'others': others, 'cannot': cannot, 'problems': problems, 'times': steps}
        results.update({'scenes': scenes_of(results['parts'], DATA['main']), 'program': f'Hancom Office HWP for Mac {version}', 'date': str(datetime.date.today()), 'unit': 'ms from the key or the click to the screen'})
        with open(out, 'w') as file:
            file.write(json.dumps({**results, 'parts': None}, indent=1, ensure_ascii=False).replace('"parts": null', '"parts": {\n' + ',\n'.join(f'  "{one}": {json.dumps(part, ensure_ascii=False)}' for one, part in results['parts'].items()) + '\n }'))
        print(name, json.dumps({**results['parts'][name], 'times': {kind: numbers(times) for kind, times in steps.items()}}, ensure_ascii=False), flush=True)


def scenes_of(parts, main):
    """The numbers of each scene, from the times of all its parts."""
    scenes = {}
    for scene in dict.fromkeys(name.split('-')[0] for name in parts):
        mine = {name: part for name, part in parts.items() if name.split('-')[0] == scene}
        steps = {}
        for part in mine.values():
            for kind, times in part['times'].items():
                steps.setdefault(kind, []).extend(times)
        times = [one for kind in main[scene] for one in steps.get(kind, [])]
        scenes[scene] = {'median': statistics.median(times) if times else None, 'steps': {kind: numbers(times) for kind, times in steps.items()},
                         'speed': [part['speed'] for part in mine.values() if part['speed']], 'problems': [f'{name}: {text}' for name, part in mine.items() for text in part['problems']]}
    return scenes


def close_document():
    """Closes the copy in front, and a message that is open. It never saves."""
    for _ in range(4):
        answer = script(f'''tell application "System Events" to tell process "{NAME}"
          if (count of windows) is 0 then return "ready"
          repeat with one in {{"저장 안 함", "확인", "취소"}}
            if (subrole of window 1) is "AXDialog" and exists button one of window 1 then
              click button one of window 1
              return "message"
            end if
          end repeat
          click menu item "문서 닫기" of menu 1 of menu bar item "파일" of menu bar 1
          return "closed"
        end tell''')
        if answer == 'ready':
            return
        time.sleep(1)


def speed_of(sent):
    """The real speed of the texts, from the first key to the last one: keys and words of five keys in a minute, and the longest pause."""
    if not sent:
        return None
    count, ms = sum(one[0] for one in sent), sum(one[1] for one in sent)
    slowest = min((one for one in sent if one[0] > 60), key=lambda one: one[0] / one[1], default=(count, ms, 0))
    return {'keys': round(count / ms * 60000), 'words': round(count / ms * 12000, 1), 'slowest text': round(slowest[0] / slowest[1] * 12000, 1), 'longest pause': round(max(one[2] for one in sent))}


def numbers(times):
    """The same numbers as in measure/cases/work.mjs."""
    times = sorted(times)
    at = lambda part: times[min(len(times) - 1, int(len(times) * part))]
    return {'count': len(times), 'median': at(0.5), 'slow': at(0.95), 'worst': times[-1], 'over50': sum(one > 50 for one in times), 'over100': sum(one > 100 for one in times)} if times else None


if __name__ == '__main__':
    main()
