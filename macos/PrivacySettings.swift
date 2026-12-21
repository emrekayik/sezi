import SwiftUI
import UniformTypeIdentifiers

struct PrivacySettings: View {
    @ObservedObject var session: Session
    @State private var error = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Label("Action review", systemImage: "checkmark.shield").font(.headline)
                Text("Previews expire after two minutes. Sensitive actions need an extra confirmation before they run.")
                    .foregroundStyle(.secondary)
                Divider()
                HStack {
                    Label("Block commands from apps", systemImage: "hand.raised").font(.headline)
                    Spacer()
                    Button("Add app…", action: choose)
                }
                Text("Sezi won’t start a command from these apps. Other apps can still open them. This rule applies to the menu bar app only.")
                    .font(.callout).foregroundStyle(.secondary)
                if !error.isEmpty { Text(error).foregroundStyle(.red) }
                ForEach(session.blockedApps.keys.sorted(), id: \.self) { id in
                    HStack {
                        VStack(alignment: .leading) {
                            Text(session.blockedApps[id] ?? id).fontWeight(.medium)
                            Text(id).font(.caption).foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("Allow") { session.blockedApps.removeValue(forKey: id) }
                    }.padding(9).background(.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 9))
                }
                if session.blockedApps.isEmpty {
                    Text("No apps blocked").foregroundStyle(.secondary)
                }
            }
        }
    }

    private func choose() {
        error = ""
        let picker = NSOpenPanel()
        picker.directoryURL = URL(fileURLWithPath: "/Applications")
        picker.allowedContentTypes = [.applicationBundle]
        picker.prompt = "Block"
        picker.beginSheetModal(for: session.panel) { response in
            guard response == .OK else { return }
            guard let url = picker.url, let id = Bundle(url: url)?.bundleIdentifier, !id.isEmpty else {
                error = "Choose an app with a bundle identifier."
                return
            }
            session.blockedApps[id] = url.deletingPathExtension().lastPathComponent
        }
    }
}
