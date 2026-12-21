import SwiftUI
import ServiceManagement

struct SettingsView: View {
    @ObservedObject var session: Session
    @State private var login = SMAppService.mainApp.status
    @State private var failure = ""

    @State private var section = "General"

    var body: some View {
        VStack(spacing: 16) {
            Picker("Settings", selection: $section) {
                Text("General").tag("General")
                Text("Models").tag("Models")
                Text("Privacy").tag("Privacy")
                Text("Voice").tag("Voice")
                Text("Tools").tag("Tools")
            }.labelsHidden().pickerStyle(.segmented)
            if section == "Models" { ModelsView(store: session.models) }
            else if section == "Privacy" { PrivacySettings(session: session) }
            else if section == "Voice" { VoiceSettings(session: session) }
            else if section == "Tools" { ToolsView(session: session) }
            else { ScrollView { general } }
        }
    }

    private var general: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Label("Global shortcut", systemImage: "command")
                Spacer()
                Picker("Global shortcut", selection: Binding(get: { session.shortcutChoice },
                                                              set: session.selectShortcut)) {
                    ForEach(HotKey.Choice.allCases, id: \.self) { Text($0.label).tag($0) }
                }.labelsHidden().frame(width: 145)
            }
            if !session.shortcutError.isEmpty { Text(session.shortcutError).foregroundStyle(.red) }
            Divider()
            Toggle("Launch Sezi at login", isOn: Binding(
                get: { login == .enabled || login == .requiresApproval }, set: changeLogin))
            if login == .requiresApproval {
                Button("Approve in Login Items…") { SMAppService.openSystemSettingsLoginItems() }
            }
            if !failure.isEmpty { Text(failure).font(.callout).foregroundStyle(.red) }
            Divider()
            Toggle("Remember completed actions", isOn: $session.keepHistory)
            Text("Keep up to 50 entries on this Mac. Manage them in Memory → History.")
                .font(.callout).foregroundStyle(.secondary)
            Divider()
            UpdatePreferences(updates: session.updates)
            Spacer(minLength: 0)
            Button("Show welcome guide…") { session.mode = "welcome" }
        }
        .toggleStyle(.switch)
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            login = SMAppService.mainApp.status
        }
    }

    private func changeLogin(_ enabled: Bool) {
        failure = ""
        do {
            if enabled { try SMAppService.mainApp.register() }
            else { try SMAppService.mainApp.unregister() }
        } catch { failure = error.localizedDescription }
        login = SMAppService.mainApp.status
    }
}
