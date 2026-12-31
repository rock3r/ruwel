// The macOS part of shown.py: it moves the pointer, presses keys and looks at windows, only while the window of the process PID is the target.
// usage: shown_macos PID OUT_DIR, then one command per line
import AppKit
setvbuf(stdout, nil, _IOLBF, 0)
let pid = pid_t(CommandLine.arguments[1])!, out = CommandLine.arguments[2]
let before = CGEvent(source: nil)!.location
struct Win { let id: Int, owner: pid_t, layer: Int, rect: CGRect }
func windows() -> [Win] {
    (CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]).compactMap { w in
        guard (w[kCGWindowAlpha as String] as? Double ?? 1) > 0, let b = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary) else { return nil }
        return Win(id: w[kCGWindowNumber as String] as! Int, owner: w[kCGWindowOwnerPID as String] as! pid_t, layer: w[kCGWindowLayer as String] as! Int, rect: b)
    }
}
func picture(_ r: CGRect, _ name: String) -> NSBitmapImageRep? {
    let file = "\(out)/\(name).png", p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture"); p.arguments = ["-x", "-R\(r.minX),\(r.minY),\(r.width),\(r.height)", file]; try! p.run(); p.waitUntilExit()
    return NSBitmapImageRep(data: (try? Data(contentsOf: URL(fileURLWithPath: file))) ?? Data())
}
func top(_ p: CGPoint) -> Win? { windows().first { $0.rect.contains(p) } }
var at = before, down: CGMouseButton? = nil
func mouse(_ t: CGEventType, _ b: CGMouseButton) { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: at, mouseButton: b)!.post(tap: .cghidEventTap) }
let keys: [String: CGKeyCode] = ["Down": 125, "Up": 126, "Left": 123, "Right": 124, "Return": 36, "Escape": 53, "End": 119, "Tab": 48, "space": 49, "h": 4, "i": 34]
func run(_ c: [String]) -> String {
    let n = c.dropFirst().compactMap(Double.init)
    switch c[0] {
    case "check": return CGPreflightPostEventAccess() && CGPreflightScreenCaptureAccess() ? "ok" : "no permission: input \(CGPreflightPostEventAccess()), screen \(CGPreflightScreenCaptureAccess())"
    case "front": NSRunningApplication(processIdentifier: pid)?.activate(); return "ok"
    case "window": // the place of the content: of the magenta square in its corner
        guard let w = windows().last(where: { $0.owner == pid && $0.layer == 0 }), let i = picture(CGRect(x: w.rect.minX, y: w.rect.minY, width: 40, height: 60), "start") else { return "no window" }
        let k = CGFloat(i.pixelsWide) / 40
        for y in 0..<i.pixelsHigh { for x in 0..<i.pixelsWide { if let c = i.colorAt(x: x, y: y), c.redComponent > 0.85, c.greenComponent < 0.3, c.blueComponent > 0.85 { return "ok \(w.rect.minX) \(w.rect.minY + CGFloat(y) / k)" } } }
        return "no magenta square"
    case "point": at = CGPoint(x: n[0], y: n[1]); mouse(down == .right ? .rightMouseDragged : down == .left ? .leftMouseDragged : .mouseMoved, down ?? .left); return "ok"
    case "button":
        let b: CGMouseButton = n[0] == 3 ? .right : .left
        if n[1] == 1 { guard top(at)?.owner == pid else { return "refused: another window is at \(at)" }; down = b; mouse(b == .right ? .rightMouseDown : .leftMouseDown, b) }
        else if down != nil { down = nil; mouse(b == .right ? .rightMouseUp : .leftMouseUp, b) }
        return "ok"
    case "key":
        guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid else { return "refused: another app has the keyboard" }
        for d in [true, false] { CGEvent(keyboardEventSource: nil, virtualKey: keys[c[1]]!, keyDown: d)!.postToPid(pid) }  // not through the tools that remap keys, and to no other app
        return "ok"
    case "colours": // how many colours the app's window shows in a rectangle
        let r = CGRect(x: n[0], y: n[1], width: n[2], height: n[3])
        guard let w = top(CGPoint(x: r.midX, y: r.midY)), w.owner == pid else { return "refused: another window is there" }
        guard let i = picture(r, c[5]) else { return "no picture" }
        var seen = Set<String>()
        for y in 0..<i.pixelsHigh { for x in 0..<i.pixelsWide { if let c = i.colorAt(x: x, y: y) { seen.insert("\(c.redComponent) \(c.greenComponent) \(c.blueComponent)") } } }
        return "ok \(seen.count)"
    default: return "unknown command"
    }
}
while let l = readLine() { RunLoop.main.run(until: Date()); print(run(l.split(separator: " ").map(String.init))) }
if down != nil { mouse(.leftMouseUp, .left) }
at = before; mouse(.mouseMoved, .left)
