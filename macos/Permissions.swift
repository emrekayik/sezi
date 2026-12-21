import ApplicationServices
import AVFoundation
import SwiftUI

enum Permission: String, CaseIterable {
    case accessibility = "Accessibility"
    case screen = "Screen Recording"
    case microphone = "Microphone"
    case automation = "Automation"

    enum Status: String {
        case granted = "Granted"
        case missing = "Not granted"
        case denied = "Denied"
        case restricted = "Restricted"
        case review = "Per app"
        case unknown = "Unknown"
    }

    var icon: String {
        switch self {
        case .accessibility: return "cursorarrow.click"
        case .screen: return "viewfinder"
        case .microphone: return "mic"
        case .automation: return "gearshape.2"
        }
    }

    var detail: String {
        switch self {
        case .accessibility: return "Control the mouse and interact with buttons and fields."
        case .screen: return "Read visible labels and screen regions with Mirage."
        case .microphone: return "Use Whistle for voice commands and optional wake listening."
        case .automation: return "Check System Events and other apps in Settings."
        }
    }

    var settingsURL: URL {
        let pane: String
        switch self {
        case .accessibility: pane = "Accessibility"
        case .screen: pane = "ScreenCapture"
        case .microphone: pane = "Microphone"
        case .automation: pane = "Automation"
        }
        return URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_" + pane)!
    }

    // These checks never ask for access or send an Apple event.
    var status: Status {
        switch self {
        case .accessibility: return AXIsProcessTrusted() ? .granted : .missing
        case .screen: return CGPreflightScreenCaptureAccess() ? .granted : .missing
        case .microphone:
            switch AVCaptureDevice.authorizationStatus(for: .audio) {
            case .authorized: return .granted
            case .notDetermined: return .missing
            case .denied: return .denied
            case .restricted: return .restricted
            @unknown default: return .unknown
            }
        case .automation: return .review
        }
    }
}

private final class PermissionModel: ObservableObject {
    @Published var states: [Permission: Permission.Status] = [:]
    @Published var note = ""
    private var requested: Permission?

    func refresh() {
        states = Dictionary(uniqueKeysWithValues: Permission.allCases.map { ($0, $0.status) })
        if let requested, states[requested] != .missing {
            note = ""
            self.requested = nil
        }
    }

    func request(_ permission: Permission) {
        requested = permission
        note = "If no prompt appears, open Settings and enable Sezi."
        switch permission {
        case .accessibility:
            let prompt = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
            _ = AXIsProcessTrustedWithOptions([prompt: true] as CFDictionary)
        case .screen:
            _ = CGRequestScreenCaptureAccess()
        case .microphone:
            AVCaptureDevice.requestAccess(for: .audio) { _ in
                DispatchQueue.main.async { self.refresh() }
            }
        case .automation: return
        }
        refresh()
    }

    func settings(_ permission: Permission) {
        if !NSWorkspace.shared.open(permission.settingsURL) {
            note = "Open System Settings → Privacy & Security → " + permission.rawValue + "."
        }
    }

}

struct PermissionsView: View {
    @StateObject private var model = PermissionModel()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("Privacy & Security").font(.system(size: 16, weight: .semibold))
                Spacer()
                Button { model.note = ""; model.refresh() } label: {
                    Label("Refresh", systemImage: "arrow.clockwise")
                }.buttonStyle(.plain).foregroundStyle(Color.iris)
            }.padding(.bottom, 10)
            ForEach(Permission.allCases, id: \.self) { permission in
                row(permission, model.states[permission] ?? .unknown)
                Divider()
            }
            Label(model.note.isEmpty ? "Enable only the features you use. Restart Sezi if a change doesn’t appear." : model.note,
                  systemImage: "info.circle")
                .font(.callout).foregroundStyle(.secondary).padding(.top, 14)
        }
        .frame(maxHeight: .infinity, alignment: .top)
        .onAppear { model.refresh() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            model.refresh()
        }
    }

    private func row(_ permission: Permission, _ status: Permission.Status) -> some View {
        HStack(spacing: 12) {
            Image(systemName: permission.icon).font(.system(size: 16))
                .frame(width: 34, height: 34).foregroundStyle(Color.iris)
                .background(Color.iris.opacity(0.09), in: RoundedRectangle(cornerRadius: 10))
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 8) {
                    Text(permission.rawValue).font(.headline)
                    Text(status.rawValue).font(.caption.weight(.medium))
                        .foregroundStyle(status == .granted ? Color.green : status == .review ? .secondary : .primary)
                        .padding(.horizontal, 7).padding(.vertical, 2)
                        .background(.primary.opacity(0.06), in: Capsule())
                }
                Text(permission.detail).foregroundStyle(.secondary).font(.callout)
            }
            Spacer(minLength: 0)
            if status == .missing {
                Button("Request") { model.request(permission) }
                    .buttonStyle(.plain).foregroundStyle(Color.iris)
                    .accessibilityLabel("Request " + permission.rawValue)
            }
            Button { model.settings(permission) } label: {
                HStack(spacing: 4) {
                    Text("Settings")
                    Image(systemName: "arrow.up.right").font(.caption)
                }
            }.accessibilityLabel("Open " + permission.rawValue + " settings")
        }.frame(height: 69)
    }
}
