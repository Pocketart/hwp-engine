#!/bin/bash
# Makes files with Hancom Office HWP for Mac, so that tests can compare the engine with them on each computer.
#
#   tools/hancom_mac/export.sh OUT DOCUMENT...
#
# For each document: OUT/DOCUMENT.pdf, and after one letter X at the start OUT/DOCUMENT.typed.pdf and
# OUT/DOCUMENT.typed.hwp or .hwpx. OUT/DOCUMENT.log has the result. A document with a log is not done again.
# It needs about 7 seconds for each document, and the window of Hancom must stay in front. Click another window to stop it.
# The terminal needs the macOS permission "Accessibility". Close all documents in Hancom's program before you start.
here=$(cd "$(dirname "$0")" && pwd); out=$1; shift
work=$(mktemp -d /tmp/hancom-mac.XXXXXX); trap 'rm -rf "$work"' EXIT
for f; do
  to="$out/$f"; [ -s "$to.log" ] && continue
  copy="$work/$(basename "$f")"; pdf="${copy%.*}.pdf"; mkdir -p "$(dirname "$to")"; cp "$f" "$copy"
  result=$(osascript "$here/export.applescript" "$copy" "$pdf" 2>&1 </dev/null)
  case "$result" in *"NOT IN FRONT"*) echo "stopped at $f"; exit 1;; esac
  [ -f "$pdf.plain" ] && mv "$pdf.plain" "$to.pdf"
  [ -f "$pdf" ] && mv "$pdf" "$to.typed.pdf"
  cmp -s "$copy" "$f" || cp "$copy" "$to.typed.${f##*.}"
  echo "$result" >"$to.log"; echo "$f: $result"
  rm -f "$copy"
done
