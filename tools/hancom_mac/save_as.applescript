-- FILE TYPE : opens FILE in Hancom Office HWP for Mac and saves it beside FILE as TYPE (hwp or hwpx). Then it closes it.
--   osascript tools/hancom_mac/save_as.applescript /tmp/work/form.hwpx hwp
-- Use a copy of the document. The program stops with an error if a file with the new name is there.
on hancom()
  tell application "System Events" to if not (frontmost of process "Hancom Office HWP") then error "NOT IN FRONT"
end hancom
on menuItem(n)
  tell application "System Events" to tell process "Hancom Office HWP" to click menu item n of menu 1 of menu bar item "파일" of menu bar 1
end menuItem
on waitWindow(nm)
  tell application "System Events" to tell process "Hancom Office HWP"
    repeat 150 times
      try
        if name of window 1 is nm and (subrole of window 1) is "AXStandardWindow" then return
      end try
      delay 0.2
    end repeat
    error "WINDOW " & (name of windows as text)
  end tell
end waitWindow
on run a
  set f to item 1 of a
  set ext to item 2 of a
  set nm to do shell script "basename " & quoted form of f
  set saved to do shell script "f=" & quoted form of f & "; echo \"${f%.*}." & ext & "\""
  do shell script "test ! -e " & quoted form of saved
  do shell script "open -a 'Hancom Office HWP' " & quoted form of f
  my waitWindow(nm)
  delay 0.5
  my hancom()
  my menuItem("다른 이름으로 저장하기...")
  tell application "System Events" to tell process "Hancom Office HWP"
    repeat 60 times
      delay 0.2
      try
        if (subrole of window 1) is "AXDialog" and exists button "저장" of UI element 1 of window 1 then exit repeat
      end try
    end repeat
    set saveBox to UI element 1 of window 1
    set typePopup to last pop up button of saveBox
    my hancom()
    click typePopup
    delay 0.6
    click (first menu item of menu 1 of typePopup whose name ends with "문서 (*." & ext & ")")
    delay 0.6
    my hancom()
    click button "저장" of saveBox
  end tell
  my waitWindow(do shell script "basename " & quoted form of saved)
  delay 0.5
  my menuItem("문서 닫기")
  delay 0.8
  return saved
end run
