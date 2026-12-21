import AppKit

// A disposable target for the opt-in integration check. No other app receives actions.
private final class TestButton: NSButton {
    override func accessibilityPerformPress() -> Bool {
        guard isEnabled, let action else { return false }
        return NSApp.sendAction(action, to: target, from: self)
    }
}

final class WorkflowTest: NSObject {
    let session: Session
    let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 460, height: 280),
                          styleMask: [.titled, .resizable], backing: .buffered, defer: false)
    private var initial = CGRect.zero
    private var clicks = 0
    private var resized = false
    init(_ session: Session) { self.session = session }

    func start() {
        let next = TestButton(title: "Next", target: self, action: #selector(clicked(_:)))
        next.frame = NSRect(x: 100, y: 100, width: 160, height: 36)
        window.contentView?.addSubview(next)
        window.title = "Sezi workflow test"
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        initial = window.frame
        session.target = NSRunningApplication.current
        session.spokenFeedback = false
        session.text = "Move the window to the left half then click the Next button then click the Done button then restore the window"
        session.request("preview")
        poll(200, executing: false)
    }

    @objc private func clicked(_ sender: NSButton) {
        clicks += 1
        resized = window.frame != initial
        if clicks == 1 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.55) {
                sender.title = "Done"
            }
        }
    }

    private func poll(_ left: Int, executing: Bool) {
        if session.busy && left > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now()+0.1) { self.poll(left-1, executing: executing) }
            return
        }
        if executing {
            guard clicks == 2, resized, abs(window.frame.width-initial.width) < 3,
                  session.message == "Completed 4 steps." else {
                print("Workflow failed", clicks, resized, session.message)
                exit(1)
            }
            print("Workflow passed: tile, Next, delayed Done, restore")
            NSApp.terminate(nil)
            return
        }
        let allowed = """
        1. Arrange Window
           layout = left

        2. Click Element
           label = Next button

        3. Click Element
           label = Done button

        4. Arrange Window
           layout = restore
        Press Escape to stop between steps.
        """
        guard session.ready, session.message == allowed else {
            print("Unrecognized preview. Test stopped before execution.", session.message)
            exit(1)
        }
        session.request("execute")
        poll(200, executing: true)
    }
}
