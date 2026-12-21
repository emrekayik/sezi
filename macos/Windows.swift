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
    return DispatchQueue.main.sync {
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
        if layout != "center" && AXUIElementSetAttributeValue(win, kAXSizeAttribute as CFString, size) != .success { return 1 }
        previousWindow = (win, current)
        guard AXUIElementSetAttributeValue(win, kAXPositionAttribute as CFString, position) == .success else { return 1 }
        return 0
    }
}
