#!/usr/bin/env python3
"""Adds documents and the PDFs that HWP for Mac made from them to the samples and to the tests.

    python3 -m venv .venv && .venv/bin/pip install pypdfium2 olefile
    .venv/bin/python measure/add_document.py DOCUMENT PDF [--name "NAME.hwpx"]
    .venv/bin/python measure/add_document.py FOLDER [--stress | --functions | --work]

In a folder, `NAME.pdf` belongs to `NAME.hwp`, to `NAME.hwpx`, or to both. The tool copies the documents to
`samples/public`, the PDF to `pdf/hancom-mac/public`, and the lines of the PDF to `tests/fixtures/public`. `--stress` takes
`stress` in place of `public`, for documents that someone made to load the engine. `--functions` takes `functions`, for
documents that show one function of Hancom's program. `--work` takes `work`, for the documents that
`measure/work/references.mjs` makes. Then run the test `the_public_documents_match_hancom`. It writes the
rows for `results.tsv`.

    .venv/bin/python measure/add_document.py FOLDER --edited

FOLDER has documents of `cargo run --example edited_documents` and the files that `tools/hancom_mac/export.sh` made from them.
The documents, the texts of their PDFs and the files that Hancom's program saved go to `tests/fixtures/edited`, and the
PDFs to `pdf/hancom-mac/edited`. Then run the test `the_edited_documents_match_hancom`.

A Mac can write a Korean name with separate letters (NFD). Then other computers do not find the file. This tool writes
each name in the usual form (NFC). HWP writes your login name into the files that it saves. This tool writes another name of the
same length there. It refuses a file that still contains your login name, and a document that is already in `samples`.
"""
import argparse, getpass, glob, io, os, re, sys, unicodedata, zipfile, zlib

import olefile

import layout

ROOT = layout.ROOT


def is_document(name):
    return os.path.splitext(name)[1].lower() in ('.hwp', '.hwpx')


def contents(data):
    """The bytes of a file, and of each part of it without its compression."""
    yield data
    if data[:2] == b'PK':
        with zipfile.ZipFile(io.BytesIO(data)) as parts:
            for name in parts.namelist():
                yield parts.read(name)
    if data[:4] == b'\xd0\xcf\x11\xe0':
        with olefile.OleFileIO(data) as parts:
            for name in parts.listdir():
                part = parts.openstream(name).read()
                yield part
                try:
                    yield zlib.decompressobj(-15).decompress(part)
                except zlib.error:
                    pass
    for start in re.finditer(rb'stream\r?\n', data if data[:4] == b'%PDF' else b''):
        try:
            yield zlib.decompressobj().decompress(data[start.end():])
        except zlib.error:
            pass


def without_login(path):
    """The bytes of a file without the login name of this computer."""
    data, login = open(path, 'rb').read(), getpass.getuser()
    other = ('user' * len(login))[:len(login)]

    def replaced(part):
        for code in ('utf-8', 'utf-16-le'):
            part = part.replace(login.encode(code), other.encode(code))
        return part

    if data[:2] == b'PK' and any(replaced(part) != part for part in contents(data)):
        made = io.BytesIO()
        with zipfile.ZipFile(io.BytesIO(data)) as parts, zipfile.ZipFile(made, 'w') as new:
            for part in parts.infolist():
                new.writestr(part, replaced(parts.read(part)), part.compress_type)
        data = made.getvalue()
    if data[:4] == b'\xd0\xcf\x11\xe0':
        # A small stream has parts at different places of the file, so the name can be in two parts.
        made = io.BytesIO(data)
        with olefile.OleFileIO(made) as parts:
            for name in parts.listdir():
                part = parts.openstream(name).read()
                if replaced(part) != part:
                    parts.write_stream(name, replaced(part))
            data = made.getvalue()
    data = replaced(data)
    if any(login.encode(code) in part for part in contents(data) for code in ('utf-8', 'utf-16-le')):
        sys.exit(f'{path} contains the login name of this computer. Replace it first.')
    return data


def refuse_known(name, data):
    for path in glob.glob(os.path.join(glob.escape(ROOT), 'samples', '**', '*.hwp*'), recursive=True):
        if os.path.getsize(path) == len(data) and open(path, 'rb').read() == data:
            sys.exit(f'{name} is already here: {os.path.relpath(path, ROOT)}')


def write(path, data):
    with open(path, 'wb') as file:
        file.write(data)


def add(documents, pdf, group):
    """Add documents, as (path, name), that have one PDF."""
    sources, pdfs = (os.path.join(ROOT, *folder, group) for folder in (('samples',), ('pdf', 'hancom-mac')))
    fixtures = os.path.join(ROOT, 'tests', 'fixtures', group)
    files = [(name, without_login(path)) for path, name in documents]
    pdf_data = without_login(pdf)
    pages = layout.read_pdf(pdf)
    rows = [f'{number}\t{text}\n' for number, (_, _, lines) in enumerate(pages, 1) for text, _, _ in lines if len(text) > 1]
    if not rows:
        sys.exit(f'{pdf} has no text')
    for folder in (sources, pdfs, fixtures):
        os.makedirs(folder, exist_ok=True)
    for name, data in files:
        refuse_known(name, data)
        write(os.path.join(sources, name), data)
    stem = os.path.splitext(documents[0][1])[0]
    write(os.path.join(pdfs, stem + '.pdf'), pdf_data)
    with open(os.path.join(fixtures, stem + '.txt'), 'w', encoding='utf-8') as file:
        file.writelines(rows)
    print(f'{", ".join(name for _, name in documents)}: {len(pages)} pages, {len(rows)} lines')


def add_edited(folder):
    """Add documents that the engine edited, with the PDFs and the files that Hancom's program made from them."""
    import pypdfium2
    fixtures, pdfs = (os.path.join(ROOT, *to, 'edited') for to in (('tests', 'fixtures'), ('pdf', 'hancom-mac')))
    for to in (fixtures, pdfs):
        os.makedirs(to, exist_ok=True)
    for file in sorted(os.listdir(folder)):
        path, name = os.path.join(folder, file), unicodedata.normalize('NFC', file)
        if not is_document(name) or '.typed.' in name:
            continue
        stem, ending = os.path.splitext(name)
        write(os.path.join(fixtures, name), without_login(path))
        write(os.path.join(fixtures, f'{stem}.hancom{ending}'), without_login(f'{path}.typed{ending}'))
        write(os.path.join(pdfs, stem + '.pdf'), without_login(path + '.pdf'))
        pages = [page.get_textpage().get_text_range().splitlines() for page in pypdfium2.PdfDocument(path + '.pdf')]
        with open(os.path.join(fixtures, stem + '.txt'), 'w', encoding='utf-8') as out:
            out.writelines(f'{number}\t{line}\n' for number, lines in enumerate(pages, 1) for line in lines if line.strip())
        print(f'{name}: {len(pages)} pages')


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('document', help='a document, or a folder with documents and their PDFs')
    ask.add_argument('pdf', nargs='?')
    ask.add_argument('--name', help='the name in `samples`, if the file has another one')
    ask.add_argument('--stress', action='store_const', const='stress', default='public', dest='group',
                     help='adds to samples/stress')
    ask.add_argument('--functions', action='store_const', const='functions', dest='group', help='adds to samples/functions')
    ask.add_argument('--work', action='store_const', const='work', dest='group', help='adds to samples/work')
    ask.add_argument('--edited', action='store_true', help='adds to tests/fixtures/edited')
    say = ask.parse_args()
    if say.edited:
        return add_edited(say.document)

    def name_of(path):
        return unicodedata.normalize('NFC', os.path.basename(path))

    if not os.path.isdir(say.document):
        name = name_of(say.name or say.document)
        if not say.pdf or not is_document(name):
            sys.exit('Give an HWP or HWPX file and its PDF, or a folder')
        return add([(say.document, name)], say.pdf, say.group)
    groups = {}
    for file in sorted(os.listdir(say.document)):
        stem, ending = os.path.splitext(name_of(file))
        if ending.lower() == '.pdf' or is_document(file):
            groups.setdefault(stem, {})[ending.lower()] = os.path.join(say.document, file)
    for stem, files in groups.items():
        if '.pdf' not in files or len(files) < 2:
            sys.exit(f'{stem} needs a PDF and a document')
    for stem, files in groups.items():
        pdf = files.pop('.pdf')
        add([(path, name_of(path)) for path in files.values()], pdf, say.group)


if __name__ == '__main__':
    main()
