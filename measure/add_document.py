#!/usr/bin/env python3
"""Adds a public document and the PDF that HWP for Mac made from it to the samples and to the tests.

    .venv/bin/python measure/add_document.py DOCUMENT PDF [--name "NAME.hwpx"]

It copies the document to `samples/public`, the PDF to `pdf/hancom-mac/public`, and the lines of the PDF to
`tests/fixtures/public`. Then run the test `the_public_documents_match_hancom`. It writes the row for `results.tsv`.

A Mac can write a Korean name with separate letters (NFD). Then other computers do not find the file. This tool writes
each name in the usual form (NFC). It refuses a document that is already in `samples`, and a file with your login name.
"""
import argparse, getpass, glob, hashlib, os, re, shutil, sys, unicodedata, zipfile, zlib

import layout

ROOT = layout.ROOT
SOURCES, PDFS = os.path.join(ROOT, 'samples', 'public'), os.path.join(ROOT, 'pdf', 'hancom-mac', 'public')
LINES = os.path.join(ROOT, 'tests', 'fixtures', 'public')


def digest(path):
    return hashlib.sha256(open(path, 'rb').read()).hexdigest()


def contents(path):
    """The bytes of a file, and of each compressed part of it."""
    data = open(path, 'rb').read()
    yield data
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as parts:
            for name in parts.namelist():
                yield parts.read(name)
    for start in re.finditer(rb'stream\r?\n', data if data[:4] == b'%PDF' else b''):
        try:
            yield zlib.decompressobj().decompress(data[start.end():])
        except zlib.error:
            pass


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument('document')
    ask.add_argument('pdf')
    ask.add_argument('--name', help='the name in `samples/public`, if the file has another one')
    say = ask.parse_args()
    name = unicodedata.normalize('NFC', os.path.basename(say.name or say.document))
    if os.path.splitext(name)[1].lower() not in ('.hwp', '.hwpx'):
        sys.exit(f'{name}: not an HWP or HWPX file')

    size, new = os.path.getsize(say.document), digest(say.document)
    for path in glob.glob(os.path.join(glob.escape(ROOT), 'samples', '**', '*.hwp*'), recursive=True):
        if os.path.getsize(path) == size and digest(path) == new:
            sys.exit(f'This document is already here: {os.path.relpath(path, ROOT)}')
    login = getpass.getuser()
    for path in (say.document, say.pdf):
        if any(text in part for part in contents(path) for text in (login.encode(), login.encode('utf-16-le'))):
            sys.exit(f'{path} contains the login name of this computer. Replace it first.')

    pages = layout.read_pdf(say.pdf)
    rows = [f'{number}\t{text}\n' for number, (_, _, lines) in enumerate(pages, 1) for text, _, _ in lines if len(text) > 1]
    if not rows:
        sys.exit(f'{say.pdf} has no text')
    for folder in (SOURCES, PDFS, LINES):
        os.makedirs(folder, exist_ok=True)
    shutil.copyfile(say.document, os.path.join(SOURCES, name))
    shutil.copyfile(say.pdf, os.path.join(PDFS, name + '.pdf'))
    with open(os.path.join(LINES, name + '.txt'), 'w', encoding='utf-8') as file:
        file.writelines(rows)
    print(f'{name}: {len(pages)} pages, {len(rows)} lines')


if __name__ == '__main__':
    main()
