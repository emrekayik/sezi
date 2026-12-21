import AppKit
import ApplicationServices

private var previousWindow: (AXUIElement, CGRect)?

func windowFrame(_ layout: String, _ current: CGRect, _ area: CGRect) -> CGRect? {
    var frame = area
    switch layout {
    case "left", "right":
        frame.size.width = floor(area.width / 2)
        if layout == "right" { frame.origin.x = area.maxX - frame.width }
    case "center":
        frame.size = current.size
        frame.origin = CGPoint(x: area.midX - current.width / 2, y: area.midY - current.height / 2)
    case "maximize": break
    default: return nil
    }
    return frame.integral
}

// Called from the serialized Rust worker while the panel is hidden.
@_cdecl("sezi_window")
public func arrange(_ pid: Int32, _ command: UnsafePointer<CChar>) -> Int32 {
    let layout = String(cString: command)
    var verify: (() -> Int32)?
    let result: Int32 = DispatchQueue.main.sync {
        guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid,
              let primary = NSScreen.screens.first else { return 1 }
        let app = AXUIElementCreateApplication(pid)
        var raw: CFTypeRef?
        guard AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute as CFString, &raw) == .success,
              let raw, CFGetTypeID(raw) == AXUIElementGetTypeID() else { return 1 }
        let win = raw as! AXUIElement
        func read<T>(_ key: String, _ type: AXValueType, _ value: inout T) -> Bool {
            var item: CFTypeRef?
            guard AXUIElementCopyAttributeValue(win, key as CFString, &item) == .success,
                  let item, CFGetTypeID(item) == AXValueGetTypeID() else { return false }
            return withUnsafeMutablePointer(to: &value) { AXValueGetValue(item as! AXValue, type, $0) }
        }
        var current = CGRect.zero
        guard read(kAXPositionAttribute, .cgPoint, &current.origin),
              read(kAXSizeAttribute, .cgSize, &current.size) else { return 1 }
        func flip(_ r: CGRect) -> CGRect {
            CGRect(x: r.minX, y: primary.frame.maxY - r.maxY, width: r.width, height: r.height)
        }
        let screen = NSScreen.screens.first { flip($0.frame).contains(CGPoint(x: current.midX, y: current.midY)) } ?? primary
        var goal: CGRect
        if layout == "restore" {
            guard let last = previousWindow, CFEqual(last.0, win) else { return 2 }
            goal = last.1
        } else {
            guard let frame = windowFrame(layout, current, flip(screen.visibleFrame)) else { return 1 }
            goal = frame
        }
        guard let size = AXValueCreate(.cgSize, &goal.size),
              let position = AXValueCreate(.cgPoint, &goal.origin) else { return 1 }
        // AppKit can clamp growth to the space below the old origin.
        // Anchor expanding windows first and shrink before moving on restore.
        let moveFirst = goal.height > current.height || goal.width > current.width
        let positionKey = kAXPositionAttribute as CFString
        if moveFirst && AXUIElementSetAttributeValue(win, positionKey, position) != .success { return 1 }
        if moveFirst { previousWindow = (win, current) }
        if layout != "center" && AXUIElementSetAttributeValue(win, kAXSizeAttribute as CFString, size) != .success { return 1 }
        if !moveFirst {
            previousWindow = (win, current)
            guard AXUIElementSetAttributeValue(win, positionKey, position) == .success else { return 1 }
        }
        verify = {
            var focused: CFTypeRef?
            guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid,
                  AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute as CFString, &focused) == .success,
                  let focused, CFEqual(focused, win) else { return 3 }
            var observed = CGRect.zero
            guard read(kAXPositionAttribute, .cgPoint, &observed.origin),
                  read(kAXSizeAttribute, .cgSize, &observed.size) else { return 4 }
            return matchesFrame(observed, goal) ? 0 : 4
        }
        return 0
    }
    guard result == 0, let verify else { return result }
    // Wait on the worker while AppKit finishes resizing. Never replay the writes.
    for attempt in 0..<8 {
        if attempt > 0 { Thread.sleep(forTimeInterval: 0.075) }
        let state = DispatchQueue.main.sync(execute: verify)
        if state != 4 { return state }
    }
    return 4
}

func matchesFrame(_ actual: CGRect, _ goal: CGRect) -> Bool {
    abs(actual.minX - goal.minX) <= 2 && abs(actual.minY - goal.minY) <= 2 &&
    abs(actual.width - goal.width) <= 2 && abs(actual.height - goal.height) <= 2
}
