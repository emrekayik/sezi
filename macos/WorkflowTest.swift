import AppKit

// A disposable target for the opt-in integration check. No other app receives actions.
private final class TestButton: NSButton {
    override func mouseDown(with event: NSEvent) {}
    override func performClick(_ sender: Any?) {}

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
    private let mismatch = CommandLine.arguments.contains("--mismatch-test")
    init(_ session: Session) { self.session = session }

    func start() {
        let next = TestButton(title: "Next", target: self, action: #selector(clicked(_:)))
        if mismatch {
            next.title = "Cancel"
            next.setAccessibilityLabel("Next")
            next.setAccessibilityTitle("Next")
        }
        next.bezelStyle = .regularSquare
        next.font = .systemFont(ofSize: 26, weight: .medium)
        next.frame = NSRect(x: 100, y: 90, width: 160, height: 58)
        window.contentView?.addSubview(next)
        window.title = "Sezi automatic test · No input needed"
        let status = NSTextField(labelWithString: "Testing window controls… Please wait.")
        status.frame = NSRect(x: 32, y: 175, width: 365, height: 28)
        window.contentView?.addSubview(status)
        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        waitForFocus(30)
    }

    private func waitForFocus(_ remaining: Int) {
        guard remaining > 0 else { print("Test window did not acquire focus."); exit(1) }
        if !window.isKeyWindow || NSWorkspace.shared.frontmostApplication?.processIdentifier != getpid() {
            DispatchQueue.main.asyncAfter(deadline: .now()+0.1) { self.waitForFocus(remaining-1) }
            return
        }
        initial = window.frame
        session.target = NSRunningApplication.current
        session.spokenFeedback = false
        session.mirage = mismatch || CommandLine.arguments.contains("--verify-mirage")
        session.text = "Move the window to the left half then click the Next button then click the Done button then restore the window"
        session.request("preview")
        poll(200, executing: false)
    }

    @objc private func clicked(_ sender: NSButton) {
        print("Test control:", sender.title, "key:",window.isKeyWindow,"frame:",window.frame)
        clicks += 1
        resized = window.frame != initial
        if clicks == 1 {
            sender.isEnabled = false
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.55) {
                sender.title = "Done"
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { sender.isEnabled = true }
            }
        }
    }

    private func poll(_ left: Int, executing: Bool) {
        if session.busy && left > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now()+0.1) { self.poll(left-1, executing: executing) }
            return
        }
        if executing && mismatch {
            guard clicks == 0, session.error,
                  session.message.contains("Stopped at step 2/4: Mirage could not confirm the label") else {
                print("Mismatch test failed", clicks, session.message)
                exit(1)
            }
            print("Mismatch test passed: no click was sent.")
            NSApp.terminate(nil)
            return
        }
        if executing {
            guard clicks == 2, resized, abs(window.frame.width-initial.width) < 3,
                  session.message == "Completed 4 steps." else {
                print("Workflow failed", clicks, resized, session.message, "key:",window.isKeyWindow, "frame:", window.frame)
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
        let expected = session.mirage ? allowed.replacingOccurrences(of: "Press Escape",
            with: "Verify named controls with Mirage during execution.\nPress Escape") : allowed
        guard session.ready, session.message == expected else {
            print("Unrecognized preview. Test stopped before execution.", session.message)
            exit(1)
        }
        session.request("execute")
        guard let approval = session.confirmation, approval.id == session.review?.id, !session.busy else {
            print("Expected an extra confirmation for synthetic clicks.")
            exit(1)
        }
        session.request("execute", approval: approval.id)
        poll(200, executing: true)
    }
}
