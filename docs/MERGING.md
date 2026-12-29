# How to merge a new version of rhwp

rhwp gets many commits each day, on its branch `devel`. Its branch `main` gets them with a release. This fork takes them with a merge, never with a rebase, so our commits keep their numbers.
The fork has much fewer files than rhwp. A script removes the other files again, so that a merge stays small.

## Before you merge

- Merge only if you can run all tests of [BUILDING.md](BUILDING.md) after it.
- Make a new branch from `main`. Commit your work first.
- The script downloads only the files that the fork keeps. For one week of rhwp, this is about 400 megabytes.

## Merge

1. Build the program and keep a copy of it. You need it to compare the pages later:

   ```bash
   cargo build --release && cp target/release/rhwp /tmp/rhwp-before
   ```

2. Start the merge. You can give a branch, a tag or a commit of rhwp. The default is `main`:

   ```bash
   node scripts/merge-rhwp.mjs
   ```

   The script does not commit. It prints how many files are new, changed and gone, and which files have a conflict.

3. Repair the conflicts. For each one, read both changes. If rhwp repaired the same fault in another way, take the version
   of rhwp and remove ours from [FORK.md](../FORK.md).
4. Look at the new tests: `git diff --cached --stat HEAD -- tests`. If a test checks only something that this fork does not
   have, remove it. Write its name into the commit message.
5. Commit with `git commit`.
6. Run all checks of [BUILDING.md](BUILDING.md). If a test does not find a file of rhwp, bring the file back:

   ```bash
   git show MERGE_COMMIT^2:PATH > PATH
   ```

7. Compare the pages before and after with the PDFs of Hancom's program:

   ```bash
   python3 measure/layout.py --engine before=/tmp/rhwp-before --engine after=target/release/rhwp --all
   ```

   If a document is worse, find the reason before you push.
8. Write the date and the version into the last table of [FORK.md](../FORK.md).

## What the script does

[scripts/not-from-rhwp.txt](../scripts/not-from-rhwp.txt) lists what the fork does not have. The script does these steps:

1. It fetches the history of rhwp, without the files. For this, it adds the remote `rhwp` to your clone.
2. It leaves out what the fork does not have: files that the fork deleted, and new files that the list names. Then it
   merges without a commit. If rhwp moved a file, our change moves too.
3. It keeps our version of the documents in the list with `=`, such as `README.md`.
4. In the folders with `?`, it takes a new file only if the code or a test names it. These folders are `mydocs`, `scripts` and
   `tools`. If a test now names a file that the fork removed earlier, the file comes back.
5. It takes each new document and PDF, from all folders. The lines with `+` list their endings.

If rhwp adds a new product or a new kind of report, add its path to the list. If you remove something, add it too.

`node scripts/merge-rhwp.mjs --unnamed` lists the files in the folders with `?` that nothing names. Some of them are still
necessary, because a test can also read all files of a folder. Read the file and run the tests before you delete one.

## How to keep merges easy

- Do not translate or format code and comments of rhwp. Each changed line can become a conflict.
- Put new code into new files, if this is possible. English texts for the command line are in `src/english.txt`.
- Make one commit for each repair, with a test that fails without it. Then rhwp can take it, and our list gets shorter.
