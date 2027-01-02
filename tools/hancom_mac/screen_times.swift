// Presses keys in one program, and reads from the pixels of its window when the screen shows the result. work.py starts it.
//
//     swiftc -O tools/hancom_mac/screen_times.swift -o screen_times
//     screen_times --prove      # shows that the times are right, with a window that is outside of the screen
//     screen_times PID          # reads orders from its input, one JSON object in each line, and answers in the same way
//
// macOS gives each new picture of the window with the time at which the screen shows it, up to 120 times in a second. The time of a key
// is from the moment before it goes to the program, to the first picture with a change that is wider than the caret. The time of Return is
// that to the first change that is higher than a line, because the caret goes to another line and the text below moves. At the end of a
// text, a caret that is off in this moment only appears on the next line. So a change below the last one counts too. If Return divides a
// text at the start of a line, only the line above changes. So each change counts for a Return that follows no other key.
// The terminal needs the permissions "Accessibility" and "Screen Recording". Keys go only to this process. It stops with the word
// NOT IN FRONT when a window of another program comes to the front.
import AppKit
import Carbon
import ScreenCaptureKit

var clock = mach_timebase_info()
mach_timebase_info(&clock)
func ms(_ ticks: UInt64) -> Double { Double(ticks) * Double(clock.numer) / Double(clock.denom) / 1e6 }
func now() -> Double { ms(mach_absolute_time()) }
func say(_ value: [String: Any]) {
    print(String(data: try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys]), encoding: .utf8)!)
    fflush(stdout)
}
func stop(_ text: String) -> Never { Keyboard.back(); say(["error": text]); exit(1) }

/// A change of the window: when the screen showed it, and its box in points.
struct Change { let at: Double; let box: CGRect }

/// Reads each new picture of a window, and notes what changed.
final class Reader: NSObject, SCStreamOutput, SCStreamDelegate {
    private let queue = DispatchQueue(label: "pictures", qos: .userInteractive)
    private var stream: SCStream?
    private var before: [UInt8] = []
    private var list: [Change] = []
    private var pictures = 0
    /// The part of the window with the pages, without the toolbar and the lowest line.
    var area = CGRect.zero
    /// The widest caret in points, with its soft edges.
    let caret = 5.0
    /// The height of a caret in points is smaller than this, and that of two lines is larger.
    let line = 26.0
    /// The pixels of one point.
    private var scale = 1.0
    private var width = 0

    func start(_ window: SCWindow) async throws {
        let setting = SCStreamConfiguration()
        let filter = SCContentFilter(desktopIndependentWindow: window)
        scale = Double(filter.pointPixelScale)
        setting.width = Int(window.frame.width * scale)
        setting.height = Int(window.frame.height * scale)
        setting.minimumFrameInterval = CMTime(value: 1, timescale: 120)
        setting.queueDepth = 8
        setting.showsCursor = false
        setting.pixelFormat = kCVPixelFormatType_32BGRA
        let stream = SCStream(filter: filter, configuration: setting, delegate: self)
        try stream.addStreamOutput(self, type: .screen, sampleHandlerQueue: queue)
        try await stream.startCapture()
        self.stream = stream
    }
    func end() async { try? await stream?.stopCapture() }
    func stream(_ stream: SCStream, didStopWithError error: Error) { stop("The pictures of the window stopped: \(error.localizedDescription)") }

    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let info = (CMSampleBufferGetSampleAttachmentsArray(buffer, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]])?.first,
              let status = info[.status] as? Int, status == SCFrameStatus.complete.rawValue,
              let shown = info[.displayTime] as? UInt64, let image = buffer.imageBuffer else { return }
        CVPixelBufferLockBaseAddress(image, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(image, .readOnly) }
        let (width, height, row) = (CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image), CVPixelBufferGetBytesPerRow(image))
        let pixels = CVPixelBufferGetBaseAddress(image)!.assumingMemoryBound(to: UInt8.self)
        let bytes = width * 4
        self.width = width
        let first = before.count != bytes * height
        if first { before = [UInt8](repeating: 0, count: bytes * height) }
        var (left, right, top, bottom) = (width, -1, height, -1)
        let lines = area.isEmpty ? 0..<height : max(0, Int(area.minY * scale))..<min(height, Int(area.maxY * scale))
        let (from, to) = area.isEmpty ? (0, width) : (max(0, Int(area.minX * scale)), min(width, Int(area.maxX * scale)))
        // Soft edges differ a little from the paper. Only a clear difference counts.
        let same = { (a: UInt32, b: UInt32) -> Bool in
            a == b || (abs(Int(a & 255) - Int(b & 255)) < 48 && abs(Int(a >> 8 & 255) - Int(b >> 8 & 255)) < 48 && abs(Int(a >> 16 & 255) - Int(b >> 16 & 255)) < 48)
        }
        before.withUnsafeMutableBufferPointer { old in
            for y in lines {
                let (a, b) = (pixels + y * row, old.baseAddress! + y * bytes)
                if memcmp(a, b, bytes) == 0 { continue }
                a.withMemoryRebound(to: UInt32.self, capacity: width) { a in
                    b.withMemoryRebound(to: UInt32.self, capacity: width) { b in
                        var x = from
                        while x < to, same(a[x], b[x]) { x += 1 }
                        if x == to { return }
                        left = min(left, x)
                        x = to - 1
                        while same(a[x], b[x]) { x -= 1 }
                        right = max(right, x)
                        top = min(top, y)
                        bottom = y
                    }
                }
                memcpy(b, a, bytes)
            }
        }
        objc_sync_enter(self)
        pictures += 1
        if !first, right >= 0 { list.append(Change(at: ms(shown), box: CGRect(x: Double(left) / scale, y: Double(top) / scale, width: Double(right - left + 1) / scale, height: Double(bottom - top + 1) / scale))) }
        objc_sync_exit(self)
    }
    /// The changes since a time. A change that is as narrow as the caret is no change of the text.
    func changes(since: Double, small: Bool = false) -> [Change] {
        objc_sync_enter(self)
        defer { objc_sync_exit(self) }
        return list.filter { $0.at > since && (small || $0.box.width > caret) }
    }
    /// The change that shows the result of a key.
    func answer(to pressed: Double, returns: Bool, alone: Bool = false) -> Change? {
        if !returns { return changes(since: pressed).first }
        objc_sync_enter(self)
        defer { objc_sync_exit(self) }
        let line = list.last { $0.at <= pressed }?.box.maxY ?? .infinity
        return list.first { $0.at > pressed && ($0.box.height > self.line || $0.box.minY > line || alone && $0.box.width > caret) }
    }
    /// The lines with a color in the last picture, for example the texts that a search found. Each one has its box in points.
    func lines(of color: [Int]) -> [CGRect] {
        queue.sync {
            guard !before.isEmpty else { return [] }
            let width = self.width
            var found: [(top: Int, bottom: Int, left: Int, right: Int)] = []
            for y in max(0, Int(area.minY * scale))..<min(before.count / 4 / width, Int(area.maxY * scale)) {
                var (left, right) = (width, -1)
                for x in max(0, Int(area.minX * scale))..<min(width, Int(area.maxX * scale)) {
                    let at = (y * width + x) * 4
                    if abs(Int(before[at]) - color[2]) < 24, abs(Int(before[at + 1]) - color[1]) < 24, abs(Int(before[at + 2]) - color[0]) < 24 { left = min(left, x); right = x }
                }
                if right < 0 { continue }
                if let last = found.last, y - last.bottom < 4 { found[found.count - 1] = (last.top, y, min(last.left, left), max(last.right, right)) } else { found.append((y, y, left, right)) }
            }
            return found.filter { $0.bottom - $0.top > 8 }.map { CGRect(x: Double($0.left) / scale, y: Double($0.top) / scale, width: Double($0.right - $0.left + 1) / scale, height: Double($0.bottom - $0.top + 1) / scale) }
        }
    }
    var count: Int { objc_sync_enter(self); defer { objc_sync_exit(self) }; return pictures }
}

/// The processor time of a process in ms.
func processor(_ pid: pid_t) -> Double {
    var info = rusage_info_v4()
    let result = withUnsafeMutablePointer(to: &info) { $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(pid, RUSAGE_INFO_V4, $0) } }
    return result == 0 ? ms(info.ri_user_time + info.ri_system_time) : 0
}
/// The window of a process that is in front, or nothing if another program is in front.
func front(_ pid: pid_t) -> [String: Any]? {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    let first = all.first { ($0[kCGWindowLayer as String] as? Int) == 0 && (($0[kCGWindowAlpha as String] as? Double) ?? 1) > 0 }
    return (first?[kCGWindowOwnerPID as String] as? pid_t) == pid ? first : nil
}

/// What an order says about a key: its number, the keys that are held, or a text without a key on this keyboard.
struct Key {
    let code: CGKeyCode
    var flags: CGEventFlags = []
    var text: String?
    /// The input source that the key needs: "ko" or "en". Without it, each one is right.
    var source: String?
    var returns: Bool { code == 36 && flags.isEmpty }
    init(_ value: [String: Any]) {
        code = CGKeyCode(value["code"] as? Int ?? 0)
        text = value["text"] as? String
        source = value["source"] as? String
        for one in value["held"] as? [String] ?? [] { flags.insert(["command": .maskCommand, "shift": .maskShift, "option": .maskAlternate, "control": .maskControl][one] ?? []) }
    }
    func press(_ pid: pid_t) {
        for down in [true, false] {
            guard let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down) else { continue }
            event.flags = flags
            if let text { let signs = Array(text.utf16); event.keyboardSetUnicodeString(stringLength: signs.count, unicodeString: signs) }
            event.postToPid(pid)
        }
    }
}

final class Program {
    let pid: pid_t
    let reader: Reader
    var window: CGRect
    init(_ pid: pid_t, _ reader: Reader, _ window: CGRect) { (self.pid, self.reader, self.window) = (pid, reader, window) }

    private func wait(until time: Double) { let left = time - now(); if left > 0 { usleep(UInt32(left * 1000)) } }
    private func check() { if front(pid) == nil { stop("NOT IN FRONT") } }
    /// Waits until the window does not change, and the program uses almost no processor time.
    func rest(_ quiet: Double = 300, limit: Double = 60000) {
        let start = now()
        var (since, used) = (start, processor(pid))
        while now() - start < limit {
            usleep(50000)
            let more = processor(pid)
            if more - used > 20 || !reader.changes(since: since).isEmpty { since = now() }
            used = more
            if now() - since > quiet { return }
        }
    }
    /// Presses keys, one each `each` ms, or each one after the result of the last one. Gives the time of each key.
    func press(_ keys: [Key], each: Double?, limit: Double) -> [String: Any] {
        if let source = keys.lazy.compactMap(\.source).first { check(); Keyboard.prepare(source) }
        rest()
        let (start, used) = (now(), processor(pid))
        var pressed: [Double] = []
        var next = start
        var waited: [Int] = []
        for (i, key) in keys.enumerated() {
            if i % 8 == 0 { check() }
            if let each, i > 0 { next += each * Double.random(in: 0.7...1.3) }
            wait(until: next)
            if let source = key.source, Keyboard.select(source) {
                // The program needs a moment for the other language. This wait is no part of the speed of the typing.
                usleep(600_000)
                waited.append(i)
                next = now()
            }
            pressed.append(now())
            key.press(pid)
            if each == nil { while reader.changes(since: pressed[i]).isEmpty && now() - pressed[i] < limit { usleep(1000) } }
        }
        rest()
        let changes = reader.changes(since: start)
        let times = zip(keys, pressed).map { key, at in reader.answer(to: at, returns: key.returns, alone: each == nil).map { $0.at - at } as Any? ?? NSNull() }
        let box = changes.last?.box ?? .zero
        let pauses = zip(pressed.dropFirst(), pressed).map { $0 - $1 }.enumerated().filter { !waited.contains($0.offset + 1) }.map(\.element)
        return ["times": times, "sent": [Double(pauses.count), pauses.reduce(0, +), pauses.max() ?? 0], "processor": processor(pid) - used, "box": [box.minX, box.minY, box.width, box.height]]
    }
    /// Opens a file in the empty window. Gives the time until the window shows a page of it.
    func open(_ file: String, limit: Double) async -> [String: Any] {
        check()
        guard let program = NSRunningApplication(processIdentifier: pid)?.bundleURL else { stop("The program does not run") }
        let (start, used) = (now(), processor(pid))
        _ = try? await NSWorkspace.shared.open([URL(fileURLWithPath: file)], withApplicationAt: program, configuration: NSWorkspace.OpenConfiguration())
        var shown: Double?
        while shown == nil && now() - start < limit { usleep(2000); shown = reader.changes(since: start).first { $0.box.height > 250 }?.at }
        rest(500)
        return ["times": [shown.map { $0 - start } as Any? ?? NSNull()], "processor": processor(pid) - used]
    }
    /// Clicks or drags with the mouse. The places are points of the window.
    func mouse(_ points: [CGPoint], clicks: Int, limit: Double) -> [String: Any] {
        rest()
        check()
        let places = points.map { CGPoint(x: window.minX + $0.x, y: window.minY + $0.y) }
        func post(_ type: CGEventType, _ at: CGPoint, _ count: Int = 1) {
            let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
            event?.setIntegerValueField(.mouseEventClickState, value: Int64(count))
            event?.post(tap: .cghidEventTap)
        }
        // A click means what the program showed when the pointer came to this place, for example "select the cell" near its line.
        post(.mouseMoved, places[0], 0)
        usleep(80000)
        let used = processor(pid)
        var last = now()
        if places.count == 1 {
            for i in 1...max(1, clicks) { last = now(); post(.leftMouseDown, places[0], i); post(.leftMouseUp, places[0], i); usleep(40000) }
        } else {
            post(.leftMouseDown, places[0])
            for i in 1...12 {
                usleep(16000)
                let part = CGFloat(i) / 12
                last = now()
                post(.leftMouseDragged, CGPoint(x: places[0].x + (places[1].x - places[0].x) * part, y: places[0].y + (places[1].y - places[0].y) * part))
            }
            post(.leftMouseUp, places[1])
        }
        let shown = now()
        while reader.changes(since: last).isEmpty && now() - shown < limit { usleep(1000) }
        rest()
        return ["times": [reader.changes(since: last).first.map { $0.at - last } as Any? ?? NSNull()], "processor": processor(pid) - used]
    }
}

/// The input source of the keyboard: English letters, or the Korean keyboard with two sets. At the end the old one comes back.
/// A program gets a source that another program selects up to two seconds later. So this selects both sources one time before the work,
/// and then changes between them with Control and Space, as a person does.
enum Keyboard {
    private static let names = ["en": "com.apple.keylayout.ABC", "ko": "com.apple.inputmethod.Korean.2SetKorean"]
    private static var old: TISInputSource?
    private static var now: String?
    private static func set(_ name: String) {
        let found = DispatchQueue.main.sync { () -> Bool in
            let all = TISCreateInputSourceList([kTISPropertyInputSourceID: names[name]!] as CFDictionary, false)?.takeRetainedValue() as? [TISInputSource] ?? []
            return all.first.map { TISSelectInputSource($0) == noErr } ?? false
        }
        if !found { stop("This Mac has no input source \(names[name]!)") }
        usleep(1_500_000)
    }
    /// Before the first key of a text. Nobody waits for it.
    static func prepare(_ name: String) {
        if now == nil {
            DispatchQueue.main.sync { old = TISCopyCurrentKeyboardInputSource().takeRetainedValue() }
            set("ko")
            set("en")
            now = "en"
        }
        if select(name) { usleep(600_000) }
    }
    /// Gives true if the source was another one.
    static func select(_ name: String) -> Bool {
        if now == name { return false }
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: 49, keyDown: down)
            event?.flags = .maskControl
            event?.post(tap: .cghidEventTap)
        }
        now = name
        return true
    }
    static func back() {
        guard let source = old else { return }
        (old, now) = (nil, nil)
        if Thread.isMainThread { TISSelectInputSource(source) } else { DispatchQueue.main.sync { _ = TISSelectInputSource(source) } }
    }
}

/// Proves the times: a window outside of the screen draws a letter a known time after each key, or moves a caret to the next line, as Return
/// does. Nobody sees the window, and it takes no focus.
func prove() async throws {
    let panel = await MainActor.run { () -> NSPanel in
        NSApplication.shared.setActivationPolicy(.prohibited)
        let panel = NSPanel(contentRect: CGRect(x: -4000, y: -4000, width: 600, height: 400), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.contentView!.wantsLayer = true
        panel.contentView!.layer!.backgroundColor = .white
        panel.orderFrontRegardless()
        return panel
    }
    try await Task.sleep(for: .milliseconds(500))
    let number = await MainActor.run { CGWindowID(panel.windowNumber) }
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
    guard let window = content.windows.first(where: { $0.windowID == number }) else { stop("macOS does not show the window") }
    let reader = Reader()
    try await reader.start(window)
    try await Task.sleep(for: .milliseconds(500))
    let box: @MainActor (Double, Double, Double, Double) -> CALayer = { x, y, width, height in
        let layer = CALayer()
        layer.frame = CGRect(x: x, y: y, width: width, height: height)
        layer.backgroundColor = .black
        return layer
    }
    // A caret blinks all the time. The reader must not take it for a letter, or for the next line.
    let blink = Task { @MainActor in
        let caret = box(590, 382, 2, 16)
        panel.contentView!.layer!.addSublayer(caret)
        while !Task.isCancelled { try? await Task.sleep(for: .milliseconds(130)); CATransaction.begin(); CATransaction.setDisableActions(true); caret.isHidden.toggle(); CATransaction.commit(); CATransaction.flush() } }
    var rows: [[String: Any]] = []
    await MainActor.run { let caret = box(300, 380, 2, 14); caret.name = "moving"; panel.contentView!.layer!.addSublayer(caret) }
    for (what, delay) in [0.0, 20, 50, 100, 300].map({ ("a letter", $0) }) + [0.0, 20, 50].map({ ("a new paragraph", $0) }) + [0.0, 50].map({ ("a new paragraph while the caret is off", $0) }) {
        var late: [Double] = []
        var missing = 0
        for i in 0..<20 {
            let off = what.hasSuffix("off")
            if off {
                await MainActor.run {
                    let caret = panel.contentView!.layer!.sublayers!.first { $0.name == "moving" }!
                    CATransaction.begin()
                    CATransaction.setDisableActions(true)
                    caret.isHidden = true
                    if i % 10 == 0 { caret.position.y = 387 }
                    CATransaction.commit()
                    CATransaction.flush()
                }
            }
            try await Task.sleep(for: .milliseconds(Int.random(in: 60...110)))
            let pressed = now()
            let drawn = await MainActor.run { () -> Double in
                while now() - pressed < delay { usleep(200) }
                CATransaction.begin()
                CATransaction.setDisableActions(true)
                if what == "a letter" { panel.contentView!.layer!.addSublayer(box(10 + Double(i) * 12, 350 - delay, 9, 14)) } else {
                    let caret = panel.contentView!.layer!.sublayers!.first { $0.name == "moving" }!
                    caret.position.y += off || i % 10 < 5 ? -24 : 24
                    caret.isHidden = false
                }
                CATransaction.commit()
                CATransaction.flush()
                return now()
            }
            try await Task.sleep(for: .milliseconds(120))
            if let change = reader.answer(to: pressed, returns: what != "a letter") { late.append(change.at - drawn) } else { missing += 1 }
        }
        late.sort()
        rows.append(["\(what) after ms": delay, "missing": missing, "the reader is later by ms": late.isEmpty ? [] : [late[0], late[late.count / 2], late[late.count - 1]].map { ($0 * 10).rounded() / 10 }])
    }
    blink.cancel()
    await reader.end()
    say(["proof": rows, "pictures": reader.count, "carets that the reader left out": reader.changes(since: 0, small: true).count - reader.changes(since: 0).count])
}

func serve(_ pid: pid_t) async throws {
    guard CGPreflightScreenCaptureAccess(), AXIsProcessTrusted() else { stop("The terminal needs the permissions Accessibility and Screen Recording") }
    guard let first = front(pid), let number = first[kCGWindowNumber as String] as? CGWindowID else { stop("NOT IN FRONT") }
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
    guard let window = content.windows.first(where: { $0.windowID == number }) else { stop("macOS does not show the window") }
    let reader = Reader()
    try await reader.start(window)
    let program = Program(pid, reader, window.frame)
    say(["ready": [window.frame.width, window.frame.height]])
    while let line = readLine() {
        guard let order = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any], let what = order["do"] as? String else { stop("This is no order: \(line)") }
        let limit = order["limit"] as? Double ?? 15000
        switch what {
        case "area": let box = order["box"] as! [Double]; reader.area = CGRect(x: box[0], y: box[1], width: box[2], height: box[3]); say([:])
        case "keys": say(program.press((order["keys"] as! [[String: Any]]).map(Key.init), each: order["each"] as? Double, limit: limit))
        case "mouse": say(program.mouse((order["points"] as! [[Double]]).map { CGPoint(x: $0[0], y: $0[1]) }, clicks: order["clicks"] as? Int ?? 1, limit: limit))
        case "open": say(await program.open(order["file"] as! String, limit: limit))
        case "lines": say(["lines": reader.lines(of: order["color"] as! [Int]).map { [$0.minX, $0.minY, $0.width, $0.height] }])
        case "rest": program.rest(order["quiet"] as? Double ?? 300); say([:])
        case "processor": say(["ms": processor(pid)])
        case "copy":
            NSPasteboard.general.clearContents()
            if let text = order["text"] as? String { NSPasteboard.general.setString(text, forType: .string) }
            if let file = order["file"] as? String, let data = FileManager.default.contents(atPath: file) { NSPasteboard.general.setData(data, forType: file.hasSuffix("png") ? .png : NSPasteboard.PasteboardType("public.jpeg")) }
            say([:])
        case "picture":
            let setting = SCStreamConfiguration()
            (setting.width, setting.height, setting.showsCursor) = (Int(window.frame.width) * 2, Int(window.frame.height) * 2, false)
            let image = try await SCScreenshotManager.captureImage(contentFilter: SCContentFilter(desktopIndependentWindow: window), configuration: setting)
            try NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: order["file"] as! String))
            say([:])
        default: stop("There is no order \(what)")
        }
    }
    Keyboard.back()
    await reader.end()
}

let task = Task {
    do {
        if CommandLine.arguments.contains("--prove") { try await prove() } else if CommandLine.arguments.count == 2, let pid = pid_t(CommandLine.arguments[1]) { try await serve(pid) } else { stop("screen_times PID, or screen_times --prove") }
    } catch { stop("\(error)") }
    exit(0)
}
RunLoop.main.run()
