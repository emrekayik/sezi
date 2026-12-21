import SwiftUI

struct MemoryView: View {
    @ObservedObject var session: Session
    private var alias: String { session.alias.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }

    private var note: Bool { session.category == "notes" }
    private var routine: Bool { session.category == "routines" }
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Picker("Library", selection: $session.category) {
                Text("Preferences").tag("preferences")
                Text("Routines").tag("routines")
                Text("Notes").tag("notes")
                Text("Private").tag("private")
                Text("Search").tag("search")
                Text("History").tag("history")
            }.labelsHidden().pickerStyle(.segmented)
                .onChange(of: session.category) { _, _ in
                    session.alias = session.selectedEntry?.name ?? ""
                    session.preference = session.selectedEntry?.value ?? ""
                    session.selectedEntry = nil
                    session.error = false
                }
            if session.category == "private" {
                PrivateNotesView(session: session)
            } else if session.category == "search" {
                MemoryResults(session: session)
            } else if session.category == "history" {
                HStack {
                    Toggle("Remember completed actions", isOn: $session.keepHistory)
                    Spacer()
                    Button("Clear history") { session.history = [] }.disabled(session.history.isEmpty)
                }
                Text("Last 50 timestamps and action types on this Mac. No arguments or results.")
                    .font(.callout).foregroundStyle(.secondary)
                ScrollView {
                    LazyVStack(alignment: .leading) {
                        ForEach(session.history.indices, id: \.self) { i in
                            Text(session.history[i]).padding(.vertical, 6)
                            Divider()
                        }
                    }
                }
            } else {
            HStack(spacing: 12) {
                Image(systemName: "clock.arrow.circlepath").font(.title2).foregroundStyle(Color.iris)
                VStack(alignment: .leading, spacing: 4) {
                    Text("Session context").font(.headline)
                    Text(session.recent.isEmpty ? "No recent actions" : session.recent)
                        .foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer()
                Button("Reset context") { session.memory("reset") }
                    .disabled(session.recent.isEmpty)
            }.padding(13).background(Color.iris.opacity(0.075), in: RoundedRectangle(cornerRadius: 12))
                .help("Session context expires after 10 minutes.")
            HStack {
                Label("Saved on this Mac", systemImage: "internaldrive").font(.headline)
                Text(String(session.entries.count)).font(.caption).foregroundStyle(.secondary)
                Spacer()
                if session.busy { ProgressView().controlSize(.small) }
                Button { session.memory() } label: { Image(systemName: "arrow.clockwise") }
                    .buttonStyle(.plain).help("Reload preferences").accessibilityLabel("Reload preferences")
            }
            HStack(spacing: 10) {
                TextField(note ? "Note name" : routine ? "Trigger phrase" : "Alias", text: $session.alias).frame(width: 134)
                Image(systemName: "arrow.right").foregroundStyle(.secondary)
                TextField(note ? "Note text" : routine ? "Open Safari then scroll down" : alias == "volume" ? "0–100" : "Application name", text: $session.preference)
                Button(session.entries[alias] == nil ? "Save" : "Update") {
                    session.memory("save", name: session.alias, value: session.preference)
                }.buttonStyle(ActionStyle()).disabled(alias.isEmpty || session.preference.isEmpty)
            }.textFieldStyle(.roundedBorder).controlSize(.large)
            if session.error {
                Text(session.message).font(.callout).foregroundStyle(.red).textSelection(.enabled)
            }
            ScrollView {
                if session.entries.isEmpty && !session.busy {
                    VStack(spacing: 7) {
                        Image(systemName: "tray").font(.title).foregroundStyle(Color.iris)
                        Text("No saved " + session.category).font(.headline)
                        Text(note ? "Type Recall followed by the note name in Command." : routine ? "Use the exact phrase in Command to preview the steps." : "Try browser → Safari or volume → 40.").foregroundStyle(.secondary)
                    }.frame(maxWidth: .infinity).padding(.top, 18)
                }
                LazyVStack(spacing: 0) {
                    ForEach(session.entries.keys.sorted(), id: \.self) { key in
                        HStack(spacing: 12) {
                            Image(systemName: note ? "note.text" : routine ? "list.number" : key == "volume" ? "speaker.wave.2" : "app")
                                .foregroundStyle(Color.iris).frame(width: 18)
                            Text(key).fontWeight(.medium).frame(width: 118, alignment: .leading)
                            Text(session.entries[key] ?? "").foregroundStyle(.secondary).help(session.entries[key] ?? "")
                            Spacer()
                            if routine { ScheduleButton(session: session, name: key) }
                            if routine || note {
                                Button {
                                    session.text = note ? "Recall " + key : key
                                    session.mode = "command"
                                } label: { Image(systemName:"arrow.up.left").frame(width:24,height:26) }
                                    .help("Use in Command")
                            }
                            Button {
                                session.alias = key
                                session.preference = session.entries[key] ?? ""
                            } label: { Image(systemName: "pencil").frame(width: 24, height: 26) }
                                .help("Edit preference").accessibilityLabel("Edit " + key)
                            Button {
                                session.memory("forget", name: key)
                                if alias == key { session.alias = ""; session.preference = "" }
                            } label: { Image(systemName: "trash").frame(width: 24, height: 26) }
                                .help("Forget preference").accessibilityLabel("Forget " + key)
                        }.buttonStyle(.plain).lineLimit(1).padding(.horizontal, 10).frame(height: 42)
                        Divider()
                    }
                }
            }
            }
        }.disabled(session.busy)
    }
}
