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
            let phase = [1: "Finding", 2: "Running", 3: "Checking", 4: "Waiting"][Int(n >> 16)] ?? title
            let step = n == 0 ? title : "\(phase)  \((n >> 8) & 255)/\(n & 255)"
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

// The worker asks for visual feedback only after validation, never during OCR.
@_cdecl("sezi_highlight")
public func highlight(_ x: Int32, _ y: Int32, _ width: Int32, _ height: Int32) {
    DispatchQueue.main.async {
        guard let first = NSScreen.screens.first else { return }
        let rect = CGRect(x: CGFloat(x), y: first.frame.maxY - CGFloat(y) - CGFloat(height),
                          width: CGFloat(width), height: CGFloat(height)).insetBy(dx: -5, dy: -5)
        let ring = NSPanel(contentRect: rect, styleMask: [.borderless, .nonactivatingPanel],
                           backing: .buffered, defer: false)
        ring.isOpaque = false
        ring.backgroundColor = .clear
        ring.ignoresMouseEvents = true
        ring.hidesOnDeactivate = false
        ring.level = .floating
        ring.contentView = NSHostingView(rootView:
            RoundedRectangle(cornerRadius: 9).strokeBorder(.indigo, lineWidth: 3)
                .frame(width: rect.width, height: rect.height))
        ring.orderFrontRegardless()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.20) { ring.orderOut(nil) }
    }
}

final class UsageMonitor {
    private var last = ProcessInfo.processInfo.systemUptime
    private var previous: Double?
    private var stats: (Double,UInt64)?
    var previewMS: Int?
    func update(_ item: NSMenuItem) {
        var info = mach_task_basic_info()
        var count = mach_msg_type_number_t(MemoryLayout.size(ofValue: info) / MemoryLayout<integer_t>.size)
        let result = withUnsafeMutablePointer(to: &info) { ptr in
            ptr.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(MACH_TASK_BASIC_INFO), $0, &count)
            }
        }
        let now = ProcessInfo.processInfo.systemUptime
        let cpu = Double(clock()) / Double(CLOCKS_PER_SEC)
        if let previous, now > last, result == KERN_SUCCESS {
            stats = (max(0,100 * (cpu-previous)/(now-last)),info.resident_size / 1048576)
        }
        previous = cpu
        last = now
        if let (percent, memory) = stats {
            item.title = String(format:"CPU %.1f%% · RAM %llu MB",percent,memory)
                + (previewMS.map { " · Preview \($0) ms" } ?? "")
        }
    }
}
