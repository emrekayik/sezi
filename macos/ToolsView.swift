import SwiftUI

struct ToolsView: View {
    @ObservedObject var session: Session
    @State private var editing = false
    @State private var original: String?
    @State private var draft = ToolPreset()
    @State private var failure = ""
    @State private var removing: ToolPreset?

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label(editing ? "Local MCP preset" : "Local MCP tools", systemImage: "wrench.and.screwdriver")
                    .font(.headline)
                Spacer()
                if editing {
                    Button("Cancel") { editing = false }
                    Button("Save", action: save).buttonStyle(ActionStyle())
                } else {
                    if let example = ToolPreset.example {
                        Button("Load example") {
                            edit(nil)
                            draft = example
                        }.help("Try the bundled word counter. Requires Python 3.")
                    }
                    Button("Add tool…") { edit(nil) }.buttonStyle(ActionStyle())
                }
            }
            if editing { editor } else { catalog }
        }.alert("Remove this preset?", isPresented: Binding(get: { removing != nil },
            set: { if !$0 { removing = nil } }), presenting: removing) { preset in
            Button("Cancel", role: .cancel) {}
            Button("Remove", role: .destructive) { session.tools.removeAll { $0.id == preset.id } }
        } message: { _ in Text("Routines using the alias will stop until you replace it.") }
    }

    private var editor: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Text("Only add trusted programs. Arguments and inputs are saved in plain text. Never include credentials.")
                    .font(.callout).foregroundStyle(.secondary)
                Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 10) {
                    GridRow { Text("Alias"); TextField("words", text: $draft.alias).disabled(original != nil) }
                    GridRow {
                        Text("Executable")
                        HStack {
                            TextField("/absolute/path/to/server", text: $draft.executable)
                            Button("Choose…") {
                                let picker = NSOpenPanel()
                                picker.beginSheetModal(for: session.panel) { response in
                                    if response == .OK, let url = picker.url { draft.executable = url.path }
                                }
                            }
                        }
                    }
                    GridRow { Text("Arguments"); TextField("JSON array", text: $draft.arguments) }
                    GridRow { Text("Tool name"); TextField("Optional for discovery", text: $draft.tool) }
                    GridRow { Text("Tool input"); TextField("JSON object", text: $draft.input, axis: .vertical).lineLimit(1...3) }
                }.textFieldStyle(.roundedBorder).controlSize(.large)
                if !failure.isEmpty { Text(failure).foregroundStyle(.red).font(.callout) }
            }
        }
    }

    private var catalog: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Inspect lists tools and their input schemas. Use prepares a call. Both open Command for review before starting the server.")
                .font(.callout).foregroundStyle(.secondary)
            Divider()
            ScrollView {
                ForEach(session.tools) { preset in
                    HStack {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(preset.alias).font(.headline)
                            Text(preset.tool.isEmpty ? "Discovery only" : preset.tool)
                                .foregroundStyle(.secondary).font(.callout)
                        }.lineLimit(1)
                        Spacer()
                        Button("Inspect") { prepare(preset, inspect: true) }
                        Button("Use") { prepare(preset, inspect: false) }.disabled(preset.tool.isEmpty)
                        Button { edit(preset) } label: { Image(systemName: "pencil") }.accessibilityLabel("Edit preset")
                        Button { removing = preset } label: { Image(systemName: "trash") }.accessibilityLabel("Remove preset")
                    }.padding(.vertical, 6)
                    Divider()
                }
                if session.tools.isEmpty {
                    Text("No tools yet").font(.headline).padding(.top, 28)
                    Text("Add a local stdio server to start.").foregroundStyle(.secondary)
                }
            }
            Text("Combine steps in Memory → Routines, for example “Use tool words then wait 2 seconds then open Safari”.")
                .font(.callout).foregroundStyle(.secondary)
        }
    }

    private func edit(_ item: ToolPreset?) {
        original = item?.id
        draft = item ?? ToolPreset()
        failure = ""
        editing = true
    }

    private func save() {
        draft.alias = draft.alias.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if let issue = draft.issue { failure = issue; return }
        guard FileManager.default.isExecutableFile(atPath: draft.executable) else {
            failure = "Choose an executable file on this Mac."
            return
        }
        if let i = session.tools.firstIndex(where: { $0.id == draft.id }) {
            guard original == draft.id else { failure = "Choose a different alias."; return }
            session.tools[i] = draft
        } else {
            guard session.tools.count < 32 else { failure = "You can save up to 32 presets."; return }
            session.tools.append(draft)
        }
        editing = false
    }

    private func prepare(_ preset: ToolPreset, inspect: Bool) {
        session.text = (inspect ? "Inspect tool " : "Use tool ") + preset.alias
        session.mode = "command"
    }
}
