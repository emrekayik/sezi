import SwiftUI

public typealias ProgressRead = @convention(c) () -> UInt32

// Never takes keyboard focus or intercepts pointer events.
final class Activity {
    private let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 310, height: 54),
                                styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
    var progress: ProgressRead = { 0 }
    private var timer: Timer?
    init() {
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.ignoresMouseEvents = true
        panel.level = .floating
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        panel.hidesOnDeactivate = false
    }
    func show(_ title: String, cancellable: Bool) {
        hide()
        guard let frame = NSScreen.main?.visibleFrame else { return }
        panel.setFrameOrigin(NSPoint(x: frame.midX - 155, y: frame.maxY - 65))
        let start = Date()
        let update = { [weak self] in
            guard let self else { return }
            let n = self.progress()
            let step = n == 0 ? title : "Step \(n >> 8) of \(n & 255)"
            self.panel.contentView = NSHostingView(rootView:
                HStack(spacing: 10) {
                    Image(systemName: "waveform").foregroundStyle(.mint)
                    Text(step).fontWeight(.semibold)
                    Spacer()
                    Text(String(format: "%.1fs", Date().timeIntervalSince(start))).monospacedDigit()
                    if cancellable { Text("Esc to stop").foregroundStyle(.secondary) }
                }.padding(.horizontal, 18).frame(width: 310, height: 54)
                    .background(.black.opacity(0.9), in: Capsule()).environment(\.colorScheme,.dark))
        }
        update()
        panel.orderFrontRegardless()
        timer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { _ in update() }
    }
    func hide() {
        timer?.invalidate()
        timer = nil
        panel.orderOut(nil)
    }
}
