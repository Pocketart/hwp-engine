-- FILE PDF : opens FILE in Hancom Office HWP for Mac and saves its PDF as PDF.plain. Then it types one letter at the start,
-- saves PDF and the document, and closes it. `export.sh` calls it.
-- It stops with an error as soon as another program is in front. It does not touch other documents.
on needFront()
  tell application "System Events" to if not (frontmost of process "Hancom Office HWP") then error "NOT IN FRONT"
end needFront
on menuItem(n)
  tell application "System Events" to tell process "Hancom Office HWP" to click menu item n of menu 1 of menu bar item "파일" of menu bar 1
end menuItem
on waitWindow(nm)
  tell application "System Events" to tell process "Hancom Office HWP"
    repeat 300 times
      try
        if name of window 1 is in {nm, nm & " [배포용 문서]"} and (subrole of window 1) is "AXStandardWindow" then return true
      end try
      set said to ""
      try
        if (subrole of window 1) is "AXDialog" and exists button "확인" of window 1 then
          repeat with e in static texts of window 1
            try
              if name of e is not missing value then set said to said & " " & (name of e)
            end try
          end repeat
          click button "확인" of window 1
        end if
      end try
      if said is not "" then error "HANCOM SAYS" & said
      delay 0.2
    end repeat
    error "WINDOW " & (name of windows as text)
  end tell
end waitWindow
on pdf(nm, out)
  my needFront()
  my menuItem("PDF로 저장하기...")
  tell application "System Events" to tell process "Hancom Office HWP"
    set ok to false
    repeat 60 times
      delay 0.2
      try
        if (subrole of window 1) is "AXDialog" and exists button "저장" of UI element 1 of window 1 then
          set ok to true
          exit repeat
        end if
      end try
    end repeat
    if not ok then error "NO PDF DIALOG " & (name of windows as text)
    click button "저장" of UI element 1 of window 1
  end tell
  repeat 400 times
    delay 0.2
    if (do shell script "tail -c 32 " & quoted form of out & " 2>/dev/null | grep -ac '%%EOF' || true") is not "0" then exit repeat
  end repeat
  my waitWindow(nm)
end pdf
on run a
  set f to item 1 of a
  set out to item 2 of a
  set nm to do shell script "basename " & quoted form of f
  do shell script "open -a 'Hancom Office HWP' " & quoted form of f
  my waitWindow(nm)
  delay 0.5
  tell application "System Events" to tell process "Hancom Office HWP" to set readOnly to (name of window 1 is not nm)
  if readOnly then
    my menuItem("문서 닫기")
    delay 0.8
    return "a distribution document: no PDF and no edit"
  end if
  my needFront()
  my pdf(nm, out)
  do shell script "mv " & quoted form of out & " " & quoted form of (out & ".plain")
  tell application "System Events" to tell process "Hancom Office HWP"
    my needFront()
    key code 126 using command down
    delay 0.3
    keystroke "X"
    delay 0.4
    key code 124
    delay 0.8
  end tell
  my pdf(nm, out)
  my needFront()
  my menuItem("저장하기")
  delay 1.5
  tell application "System Events" to tell process "Hancom Office HWP"
    set r to "saved"
    if (subrole of window 1) is "AXDialog" then
      set r to "save dialog:"
      repeat with e in UI elements of window 1
        try
          set r to r & " " & (name of e as text)
        end try
      end repeat
      key code 53
      delay 0.6
    end if
  end tell
  my waitWindow(nm)
  my menuItem("문서 닫기")
  delay 0.8
  tell application "System Events" to tell process "Hancom Office HWP"
    if (count of windows) > 0 and (subrole of window 1) is "AXDialog" and exists button "저장 안 함" of window 1 then
      click button "저장 안 함" of window 1
      set r to r & ", closed without a save"
      delay 0.5
    end if
  end tell
  return r
end run
