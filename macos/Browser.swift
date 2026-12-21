import AppKit

// Post a fixed navigation shortcut directly to the reviewed browser process.
@_cdecl("sezi_browser")
public func browserNavigation(_ pid: Int32, _ command: UnsafePointer<CChar>) -> Int32 {
    let action = String(cString: command)
    let browsers = ["com.apple.Safari", "com.google.Chrome", "org.mozilla.firefox",
                    "com.microsoft.edgemac", "com.brave.Browser", "company.thebrowser.Browser"]
    let shortcuts: [String: (CGKeyCode, CGEventFlags)] = [
        "new tab": (17,.maskCommand), "back": (33,.maskCommand),
        "forward": (30,.maskCommand), "reload": (15,.maskCommand),
        "next tab": (48,.maskControl), "previous tab": (48,[.maskControl,.maskShift])
    ]
    guard let (key, flags) = shortcuts[action],
          let app = NSWorkspace.shared.frontmostApplication, app.processIdentifier == pid,
          let id = app.bundleIdentifier, browsers.contains(id), AXIsProcessTrusted(),
          let down = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: true),
          let up = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: false)
    else { return 1 }
    down.flags = flags
    up.flags = flags
    down.postToPid(pid)
    up.postToPid(pid)
    return 0
}
