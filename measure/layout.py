#!/usr/bin/env python3
"""Compares the pages of one or more builds of `rhwp` with the PDFs that Hancom's program made from the same files.

    python3 -m venv .venv && .venv/bin/pip install pypdfium2
    .venv/bin/python measure/layout.py --engine rhwp=OLD/rhwp --engine fork=NEW/rhwp --all

Without `--all` it takes each tenth document. `--jobs N` sets the number of processes.
`output/layout-cache` keeps the comparison of each document. If an engine draws the same pages again, only the drawing takes time.
`--public` takes the documents of `samples/public` instead, with the PDFs that HWP for Mac made, and shows a row for each.
`--stress` does the same with the large documents of `samples/stress`, and `--functions` with the small ones of
`samples/functions`.
`--made FOLDER` measures something else: which lines of the documents from `measure/tables.mjs` are on no page.

The rule that selects the documents does not look at a result:
1. The PDF is in `pdf/`, its name ends with 2020, 2022 or 2024, and Hancom's program made it. The PDF says so itself: its
   producer is "Hancom PDF". A PDF that another program made or changed is out.
2. The source has the same folder and the same name in `samples/`. The name of the PDF is NAME-hwp-YEAR, NAME-hwpx-YEAR,
   or NAME-YEAR if only one of the two formats exists. A PDF with other fonts has another name, so it is out. `OTHER_FONTS`
   has the documents whose PDFs have other fonts without such a name.
3. If a source has several such PDFs, take the one with the format in its name. Then take 2020, 2022, 2024 in this order.
   `rhwp` lays out as Hancom 2018 to 2022 if nothing else is said.
4. The paper of page 1 has the same size in the PDF and in the document. Other PDFs have several pages on one sheet.

A line is the text on one baseline without a gap of more than 30 points. Only letters and digits count.
A line is on the correct page if the same text is on the same page. Its distance is from its place in the PDF to its place
in the engine, both on the baseline. A line is not found if no page of the engine shows its text.
"""
import argparse, collections, ctypes, glob, json, math, os, re, shutil, statistics, subprocess, sys, tempfile, time
import unicodedata, hashlib
from concurrent.futures import ProcessPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GAP = 30  # points
YEARS = ('2020', '2022', '2024')
# These PDFs were made without a font that the document names, so their lines break at other places.
OTHER_FONTS = ('2025 행정업무운영 편람(최종)',)


def letters(char):
    """The letters and digits of a character in its normal form. Signs differ between fonts, so they do not count."""
    return ''.join(c for c in unicodedata.normalize('NFKC', char) if unicodedata.category(c)[0] in 'LN')


def lines_of(chars):
    """(text, xs, y) of each line, from (character, x, y) in any order, in points. The order of drawing does not count.
    A character that is drawn twice at one place, as for a shadow, counts once."""
    found = []
    for char, x, y in chars:
        found += [(y, x, c) for c in letters(char)]
    found.sort()
    out, row = [], []
    for char in found + [(math.inf, 0, '')]:
        if row and char[0] - row[-1][0] > 0.6:
            row.sort(key=lambda c: c[1])
            text, xs, at = '', [], None
            for y, x, c in row:
                if at is not None and x - at > GAP:
                    out.append((text, xs, first)); text, xs = '', []
                if any(c == d and x - e < 1.5 for d, e in zip(text[-3:], xs[-3:])):
                    continue
                first = first if text else y
                text += c; xs.append(x); at = x
            out.append((text, xs, first))
            row = []
        row.append(char)
    return out


# --- the PDF ---------------------------------------------------------------------------------------------------------

def read_pdf(path):
    import pypdfium2, pypdfium2.raw as raw
    doc = pypdfium2.PdfDocument(path)
    if len(doc) == 0:
        return None
    pages, x, y = [], ctypes.c_double(), ctypes.c_double()
    for page in doc:
        width, height = page.get_size()
        text = page.get_textpage()
        chars = []
        for i in range(text.count_chars()):
            if raw.FPDFText_IsGenerated(text, i) == 1:
                continue
            raw.FPDFText_GetCharOrigin(text, i, x, y)
            chars.append((chr(raw.FPDFText_GetUnicode(text, i)), x.value, height - y.value))
        pages.append((width, height, lines_of(chars)))
        text.close(); page.close()
    return pages


def select():
    """Sources and their PDFs by the rule above, without the size of the paper."""
    import pypdfium2
    sources = {}
    for folder, _, names in os.walk(os.path.join(ROOT, 'samples')):
        for name in names:
            stem, ext = os.path.splitext(name)
            if ext.lower() in ('.hwp', '.hwpx'):
                key = (unicodedata.normalize('NFC', os.path.relpath(folder, ROOT + '/samples')), unicodedata.normalize('NFC', stem))
                sources.setdefault(key, {})[ext.lower()[1:]] = os.path.join(folder, name)
    found = collections.defaultdict(list)
    for folder, _, names in os.walk(os.path.join(ROOT, 'pdf')):
        for name in names:
            m = re.fullmatch(r'(.+)-(2020|2022|2024)\.pdf', unicodedata.normalize('NFC', name))
            if not m:
                continue
            place, stem, year = unicodedata.normalize('NFC', os.path.relpath(folder, ROOT + '/pdf')), m[1], m[2]
            kind = re.fullmatch(r'(.+)-(hwpx?)', stem)
            if (kind[1] if kind else stem) in OTHER_FONTS:
                continue
            if kind and kind[2] in sources.get((place, kind[1]), {}):
                source, plain = sources[place, kind[1]][kind[2]], 0
            elif len(sources.get((place, stem), {})) == 1:
                source, plain = next(iter(sources[place, stem].values())), 1
            else:
                continue
            info = pypdfium2.PdfDocument(os.path.join(folder, name)).get_metadata_dict()
            if info.get('Producer', '').startswith('Hancom PDF'):
                found[source].append((plain, YEARS.index(year), os.path.join(folder, name)))
    return sorted((source, min(pdfs)[2]) for source, pdfs in found.items())


def select_group(group):
    """The documents that `measure/add_document.py` added to a folder of `samples`, and their PDFs."""
    sources = sorted(glob.glob(os.path.join(ROOT, 'samples', group, '*.hwp*')))
    pdfs = os.path.join(ROOT, 'pdf', 'hancom-mac', group)
    return [(path, os.path.join(pdfs, os.path.splitext(os.path.basename(path))[0] + '.pdf')) for path in sources]


# --- the engine ------------------------------------------------------------------------------------------------------

TOKEN = re.compile(r'<clipPath id="([^"]+)">(.*?)</clipPath>|<(text|tspan)\b([^>]*)>([^<]*)|</text>|<g\b([^>]*?)(/?)>|(</g>)', re.S)
# Most of a page: the names of the fonts of each letter, and the pictures.
UNUSED = re.compile(r' font-family="[^"]*"|(?<=href=")data:[^"]*')
NUMBER = r'(-?[\d.]+(?:e-?\d+)?)'


def matrix(attributes):
    """The transform of an element as (a, b, c, d, e, f)."""
    m = (1, 0, 0, 1, 0, 0)
    found = re.search(r'\btransform="([^"]*)"', attributes)
    for name, values in re.findall(r'(\w+)\(([^)]*)\)', found[1] if found else ''):
        v = [float(x) for x in re.split(r'[ ,]+', values.strip())]
        if name == 'translate':
            n = (1, 0, 0, 1, v[0], v[1] if len(v) > 1 else 0)
        elif name == 'scale':
            n = (v[0], 0, 0, v[-1], 0, 0)
        elif name == 'matrix':
            n = tuple(v)
        elif name == 'rotate':
            c, s = math.cos(math.radians(v[0])), math.sin(math.radians(v[0]))
            px, py = v[1:3] if len(v) > 2 else (0, 0)
            n = (c, s, -s, c, px - c * px + s * py, py - s * px - c * py)
        else:
            continue
        m = times(m, n)
    return m


def times(m, n):
    return (m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3],
            m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5])


def value(attributes, name):
    found = re.search(rf'\b{name}="{NUMBER}', attributes)
    return float(found[1]) if found else 0.0


def read_svg(path):
    """The lines of one page. Text outside its clipping area is not visible, so it does not count."""
    svg = UNUSED.sub('', content(path).decode())
    size = re.match(rf'.*?<svg[^>]* width="{NUMBER}" height="{NUMBER}"', svg, re.S)
    clips, chars = {}, []
    for m in TOKEN.finditer(svg):
        if m[1]:
            box = re.search(r'<rect\b([^>]*)', m[2])
            if box:
                clips[m[1]] = [value(box[1], k) for k in ('x', 'y', 'width', 'height')]
    stack, now, seen = [], (1, 0, 0, 1, 0, 0), ()
    base = now
    for m in TOKEN.finditer(svg):
        if m[8]:
            now, seen = stack.pop()
        elif m[6] is not None:
            if not m[7]:
                stack.append((now, seen))
                clip = re.search(r'clip-path="url\(#([^)]+)\)"', m[6])
                now = times(now, matrix(m[6]))
                if clip and clip[1] in clips:
                    x, y, w, h = clips[clip[1]]
                    seen += ((now[0] * x + now[4], now[3] * y + now[5], now[0] * w, now[3] * h),)
        elif m[3]:
            base = times(now, matrix(m[4])) if m[3] == 'text' else base
            x, y = value(m[4], 'x'), value(m[4], 'y')
            x, y = base[0] * x + base[2] * y + base[4], base[1] * x + base[3] * y + base[5]
            # The upper third of a letter must be inside. A cell can cut the space below its last line.
            if all(cx - 3 <= x <= cx + cw + 3 and cy - 1 <= y - 4 and y - 8 <= cy + ch for cx, cy, cw, ch in seen):
                word = re.sub(r'&(#x?[0-9a-fA-F]+|\w+);', entity, m[5])
                size_, wide = value(m[4], 'font-size'), value(m[4], 'textLength') / max(len(word), 1)
                for i, char in enumerate(word):
                    chars.append((char, x * 0.75, y * 0.75))
                    x += base[0] * (wide or size_ * (1 if ord(char) > 0x1100 else 0.5))
    return float(size[1]) * 0.75, float(size[2]) * 0.75, lines_of(chars)


def entity(m):
    names = {'lt': '<', 'gt': '>', 'amp': '&', 'quot': '"', 'apos': "'"}
    code = m[1]
    return names.get(code) or (chr(int(code[2:], 16) if code[1] == 'x' else int(code[1:])) if code[0] == '#' else ' ')


def pages_of(files):
    return [read_svg(f) for f in files]


def draw(engine, source, limit, read=pages_of):
    """What `read` makes of the files with the pages of a document, or the reason why there are none."""
    with tempfile.TemporaryDirectory(dir='/dev/shm' if os.path.isdir('/dev/shm') else None) as folder:
        try:
            # A link with a plain name, because the name of the document becomes the name of the pages.
            link = os.path.join(folder, 'd' + os.path.splitext(source)[1].lower())
            os.symlink(os.path.abspath(source), link)
            done = subprocess.run([engine, 'export-svg', link, '-o', folder + '/out'], capture_output=True, timeout=limit)
        except subprocess.TimeoutExpired:
            return f'more than {limit} s'
        files = sorted(glob.glob(folder + '/out/*.svg'), key=lambda f: int((re.findall(r'(\d+)\.svg$', f) or ['0'])[0]))
        if done.returncode or not files:
            return f'exit {done.returncode}'
        return read(files)


# --- the comparison --------------------------------------------------------------------------------------------------

def pieces(text):
    return [text[i:i + 4] for i in range(max(1, len(text) - 3))]


def compare(pdf, own):
    """Lines of the PDF: all, on the correct page, distances of those in mm, on another page, missing.
    A line that has no equal is on a page if the page has half of its pieces of 4 letters. This also finds a line that
    ends at another word, or that has an old letter which the two files write in different ways."""
    count = collections.Counter(pages=len(pdf), own_pages=len(own))
    distances = []
    free = [collections.defaultdict(list) for _ in own]
    index = [collections.defaultdict(list) for _ in own]
    for page, (_, _, lines) in enumerate(own):
        for text, xs, y in lines:
            free[page][text].append((xs[0], y))
            for i, piece in enumerate(pieces(text)):
                index[page][piece].append((xs[i], y))
    later = []
    for page, (_, _, lines) in enumerate(pdf):
        rest = []
        for text, xs, y in lines:
            if len(text) < 2:
                continue
            count['lines'] += 1
            places = free[page].get(text) if page < len(own) else None
            if places:
                near = min(places, key=lambda p: math.dist(p, (xs[0], y)))
                places.remove(near)
                count['right'] += 1; distances.append(math.dist(near, (xs[0], y)) * 25.4 / 72)
            else:
                rest.append((text, xs, y))
        for text, xs, y in rest:
            parts = pieces(text)
            hits = [min(math.dist(p, (xs[i], y)) for p in index[page][piece])
                    for i, piece in enumerate(parts) if page < len(own) and piece in index[page]]
            if 2 * len(hits) >= len(parts):
                count['right'] += 1; distances.append(statistics.median(hits) * 25.4 / 72)
            else:
                later.append((page, text, parts))
    for page, text, parts in later:
        near = sorted(range(len(own)), key=lambda p: abs(p - page))
        if (place := next((p for p in near if free[p].get(text)), None)) is not None:
            free[place][text].pop()
            count['other'] += 1
        elif any(2 * sum(piece in index[p] for piece in parts) >= len(parts) for p in near):
            count['other'] += 1
        else:
            count['missing'] += 1
    return count, distances


def sha(*parts):
    found = hashlib.sha1()
    for part in parts:
        found.update(f'{len(part)} '.encode())
        found.update(part)
    return found.hexdigest()


def content(path):
    with open(path, 'rb') as f:
        return f.read()


def kept(name, make):
    """The value of `make`, from the cache if it is there."""
    path = os.path.join(CACHE, name)
    if os.path.exists(path):
        with open(path, encoding='utf-8') as f:
            return json.load(f)
    result = make()
    with open(path + str(os.getpid()), 'w', encoding='utf-8') as f:
        json.dump(result, f)
    os.replace(f.name, path)
    return result


# A change of this script can change each result, so it has its own folder.
CACHE = os.path.join(ROOT, 'output', 'layout-cache', sha(content(os.path.abspath(__file__))))


def one(job):
    """The comparison of one document that one engine draws."""
    (source, path), engine, limit = job
    paper = sha(content(path))

    def result(files):
        own = pages_of(files)
        pdf = kept('pdf-' + paper, lambda: read_pdf(path))
        if abs(own[0][0] - pdf[0][0]) > 3 or abs(own[0][1] - pdf[0][1]) > 3:
            return {'paper': [own[0][:2], pdf[0][:2]]}
        count, distances = compare(pdf, own)
        return {**count, 'distances': [round(d, 3) for d in distances],
                'hash': hashlib.sha1(repr([p[2] for p in own]).encode()).hexdigest()}

    own = draw(engine, source, limit, lambda files: kept(sha(paper.encode(), *map(content, files)), lambda: result(files)))
    if isinstance(own, str):
        pdf = kept('pdf-' + paper, lambda: read_pdf(path))
        return {'failed': own, 'pages': len(pdf), 'lines': sum(len(line[0]) > 1 for p in pdf for line in p[2])}
    return own


def made(job):
    """The marks of a document from `measure/tables.mjs` that are on no page, for each engine."""
    path, engines, limit = job
    number = int(re.search(r'-(\d+)\.\w+$', path)[1])
    out = {}
    for name, engine in engines:
        own = draw(engine, path, limit)
        if isinstance(own, str):
            out[name] = own
            continue
        seen = {int(mark) for _, height, lines in own for text, _, y in lines if 0 < y <= height
                for mark in re.findall(r'L(\d{4})', text)}
        out[name] = sorted(set(range(1, number + 1)) - seen)
    return os.path.basename(path), number, out


def made_table(results, names):
    print('\n| | ' + ' | '.join(names) + ' |\n| --- |' + ' ---: |' * len(names))
    lost = {n: [len(r[2][n]) if isinstance(r[2][n], list) else r[1] for r in results] for n in names}
    for label, cell in [('Documents', lambda n: len(results)),
                        ('Documents that show all their text', lambda n: lost[n].count(0)),
                        ('Lines of text', lambda n: f'{sum(r[1] for r in results):,}'),
                        ('Lines that are on no page', lambda n: f'{sum(lost[n]):,}')]:
        print(f'| {label} | ' + ' | '.join(str(cell(n)) for n in names) + ' |')
    for name, _, out in results:
        for n in names:
            if isinstance(out[n], str):
                print('Not drawn:', n, name, out[n])


def table(title, results, names):
    total = lambda name, key: sum(r[name].get(key, 0) for r in results)
    rows = [('Documents', lambda n: f'{len(results):,}'),
            ('Documents with the correct number of pages', lambda n: '{:,} ({:.1f} %)'.format(
                (k := sum(r[n].get('own_pages') == r[n]['pages'] for r in results)), 100 * k / len(results))),
            ('Lines of text in the PDFs', lambda n: f'{total(n, "lines"):,}'),
            ('Lines on the correct page', lambda n: f'{total(n, "right"):,} ({100 * total(n, "right") / total(n, "lines"):.2f} %)'),
            ('Lines on another page', lambda n: f'{total(n, "other"):,}'),
            ('Lines not found', lambda n: f'{total(n, "missing"):,}'),
            ('Lines within 1 mm of their place', lambda n: '{:,} ({:.2f} %)'.format(
                (k := sum(d <= 1 for r in results for d in r[n].get('distances', []))), 100 * k / total(n, 'lines'))),
            ('Median distance of a line on the correct page', lambda n: '{:.2f} mm'.format(
                statistics.median([d for r in results for d in r[n].get('distances', [])] or [0])))]
    print(f'\n{title}\n\n| | ' + ' | '.join(names) + ' |\n| --- |' + ' ---: |' * len(names))
    for label, cell in rows:
        print(f'| {label} | ' + ' | '.join(cell(n) for n in names) + ' |')
    failed = [(n, r['source'], r[n]['failed']) for r in results for n in names if 'failed' in r[n]]
    for f in failed:
        print('Not drawn:', *f)


def rows_of(results, names):
    print('\n| Document | Build | Pages in the PDF | Pages | Lines | On the correct page | Within 1 mm | Median distance |')
    print('| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |')
    for r in results:
        for n in names:
            found, all_ = r[n].get('distances', []), max(r[n]['lines'], 1)
            print(f"| {os.path.basename(r['source'])} | {n} | {r[n]['pages']} | {r[n].get('own_pages', '-')} | {r[n]['lines']} "
                  f"| {100 * r[n].get('right', 0) / all_:.1f} % | {100 * sum(d <= 1 for d in found) / all_:.1f} % "
                  f"| {statistics.median(found or [0]):.2f} mm |")


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('--engine', action='append', required=True, metavar='NAME=PROGRAM')
    ask.add_argument('--all', action='store_true', help='all documents')
    ask.add_argument('--public', action='store_const', const='public', dest='group', help='the documents of samples/public')
    ask.add_argument('--stress', action='store_const', const='stress', dest='group', help='the documents of samples/stress')
    ask.add_argument('--functions', action='store_const', const='functions', dest='group', help='the documents of samples/functions')
    ask.add_argument('--made', metavar='FOLDER', help='the documents that measure/tables.mjs made')
    ask.add_argument('--only', help='only sources with this text in their path')
    ask.add_argument('--jobs', type=int, default=os.cpu_count())
    ask.add_argument('--limit', type=int, default=300, help='seconds for one document')
    ask.add_argument('--out', help='writes the result of each document into this JSON file')
    ask.add_argument('--list', action='store_true', help='shows the selected documents only')
    say = ask.parse_args()
    engines = [(e.split('=', 1)[0], os.path.abspath(e.split('=', 1)[1])) for e in say.engine]
    names = [n for n, _ in engines]
    if say.made:
        files = sorted(glob.glob(os.path.join(say.made, 'table-*')))
        with ProcessPoolExecutor(say.jobs) as pool:
            results = list(pool.map(made, [(f, engines, say.limit) for f in files]))
        made_table(results, names)
        if say.out:
            json.dump(results, open(say.out, 'w'))
        return
    os.makedirs(CACHE, exist_ok=True)
    for old in glob.glob(os.path.join(os.path.dirname(CACHE), '*')):
        if old != CACHE:  # the results of another version of this script
            shutil.rmtree(old) if os.path.isdir(old) else os.remove(old)
    began = time.time()
    pairs = select_group(say.group) if say.group else select()
    print(f'{len(pairs)} documents follow the rule', file=sys.stderr)
    if say.only:
        pairs = [p for p in pairs if say.only in p[0]]
    elif not say.all and not say.group:
        pairs = pairs[::10]
    if say.list:
        for source, path in pairs:
            print(os.path.relpath(source, ROOT), os.path.relpath(path, ROOT), sep='\t')
        return
    # Each engine draws each document in its own job. The large documents are first, so none of them runs alone at the end.
    pairs.sort(key=lambda p: -os.path.getsize(p[1]))
    jobs = [(p, engine, say.limit) for p in pairs for _, engine in engines]
    results = []
    with ProcessPoolExecutor(say.jobs) as pool:
        found = pool.map(one, jobs)
        for source, path in pairs:
            row = {'source': os.path.relpath(source, ROOT), 'pdf': os.path.relpath(path, ROOT)}
            for name in names:
                own = next(found)
                row.update(own if 'paper' in own else {name: own})
            results.append(row)
    results.sort(key=lambda r: r['source'])
    paper = [r for r in results if 'paper' in r]
    results = [r for r in results if 'paper' not in r]
    if say.out:
        json.dump({'results': results, 'paper': paper}, open(say.out, 'w'), ensure_ascii=False)
    print(f'{len(paper)} documents left out, because the PDF has other paper. {time.time() - began:.0f} s')
    if say.group:
        rows_of(results, names)
    table('All documents', results, names)
    if len(names) > 1:
        differ = [r for r in results if len({r[n].get('hash') for n in names}) > 1]
        if differ:
            table('Only the documents that the versions lay out differently', differ, names)
            for r in differ:
                print('-', r['source'])
        else:
            print('\nThe versions lay out no document differently.')


if __name__ == '__main__':
    main()
