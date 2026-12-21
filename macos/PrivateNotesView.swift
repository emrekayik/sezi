import SwiftUI

struct PrivateNotesView: View {
    @ObservedObject var session: Session
    @State private var notes: PrivateNotes.Notes?
    @State private var title = ""
    @State private var editing = false
    @State private var bodyText = ""
    @State private var failure = ""
    @State private var busy = false
    @State private var pendingDelete: String?
    @State private var ticket = UUID()
    private var name: String { title.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        VStack(spacing: 14) {
            if let notes {
                HStack {
                    Label("Private notes", systemImage: "lock.open").font(.headline)
                    Spacer()
                    if editing {
                        Button("New note") { title = ""; bodyText = ""; editing = false }
                    }
                    Button("Hide", action: hide)
                }
                HStack {
                    TextField("Name", text: $title).frame(width: 130).disabled(editing)
                    TextField("Private text", text: $bodyText)
                    Button(editing ? "Update" : "Save") {
                        var updated = notes
                        updated[name] = bodyText
                        loadOrSave(updated)
                    }.buttonStyle(ActionStyle())
                        .disabled((!editing && notes[name] != nil) || name.isEmpty || name.utf8.count > 80 ||
                                  bodyText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ||
                                  bodyText.utf8.count > 2048)
                }.textFieldStyle(.roundedBorder).controlSize(.large)
                Text("Select a name to edit. Use up to 80 bytes for the name and 2,048 for text.")
                    .foregroundStyle(.secondary).font(.callout)
                ScrollView {
                    LazyVStack {
                        ForEach(notes.keys.sorted(), id: \.self) { key in
                            HStack {
                                Button(key) { editing = true; title = key; bodyText = notes[key] ?? "" }
                                    .lineLimit(1)
                                Spacer()
                                Button { pendingDelete = key } label: { Image(systemName: "trash") }
                                    .accessibilityLabel("Delete private note")
                            }.buttonStyle(.plain).padding(7)
                            Divider()
                        }
                    }
                }
            } else {
                Spacer()
                Image(systemName: "lock.shield").font(.largeTitle).foregroundStyle(Color.iris)
                Text("Private notes").font(.title2.bold())
                Text("Encrypted on this Mac with a key stored in Keychain. Private notes stay out of search, commands, history and spoken feedback.")
                    .multilineTextAlignment(.center).foregroundStyle(.secondary).frame(maxWidth: 414)
                Button("Open private notes") { loadOrSave(nil) }.buttonStyle(ActionStyle())
                Spacer()
            }
            if busy { ProgressView().controlSize(.small) }
            if !failure.isEmpty { Text(failure).foregroundStyle(.red).font(.callout) }
        }.disabled(busy)
        .alert("Delete this private note?", isPresented: Binding(get: { pendingDelete != nil },
            set: { if !$0 { pendingDelete = nil } }), presenting: pendingDelete) { key in
            Button("Cancel", role: .cancel) {}
            Button("Delete", role: .destructive) {
                guard var updated = notes else { return }
                updated.removeValue(forKey: key)
                loadOrSave(updated)
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didResignActiveNotification)) { _ in hide() }
        .onChange(of: session.generation) { _, _ in hide() }
        .onDisappear(perform: hide)
    }

    private func hide() {
        ticket = UUID()
        busy = false
        notes = nil
        editing = false
        title = ""
        bodyText = ""
        failure = ""
        pendingDelete = nil
    }

    private func loadOrSave(_ updated: PrivateNotes.Notes?) {
        let current = notes ?? [:]
        let token = UUID()
        ticket = token
        busy = true
        failure = ""
        Task {
            let result = await Task.detached {
                Result<PrivateNotes.Notes, Error> {
                    if let updated {
                        try PrivateNotes.local.save(updated, replacing: current)
                        return updated
                    }
                    return try PrivateNotes.local.read()
                }
            }.value
            guard ticket == token, session.panel.isVisible, session.category == "private" else { return }
            busy = false
            switch result {
            case .success(let entries):
                notes = entries
                editing = false
                title = ""
                bodyText = ""
            case .failure:
                failure = "Could not access private notes. Check Keychain access and reopen the tab."
            }
        }
    }
}
