import SwiftUI

struct MemoryView: View {
    @ObservedObject var session: Session

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Session context").font(.headline)
                    Text(session.recent.isEmpty ? "No recent actions" : session.recent)
                        .foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer()
                Button("Reset context") { session.memory("reset") }
            }
            Divider()
            HStack {
                Text("Saved on this Mac").font(.headline)
                Spacer()
                Button { session.memory() } label: { Image(systemName: "arrow.clockwise") }
                    .help("Reload preferences")
            }
            HStack {
                TextField("Alias", text: $session.alias).frame(width: 126)
                TextField(session.alias.lowercased() == "volume" ? "0–100" : "Application name", text: $session.preference)
                Button(session.entries[session.alias.lowercased()] == nil ? "Save" : "Update") {
                    session.memory("save", name: session.alias, value: session.preference)
                }.disabled(session.alias.isEmpty || session.preference.isEmpty)
            }
            if session.error {
                Text(session.message).font(.caption).foregroundStyle(.red)
            } else {
                Text("Try browser → Safari or volume → 40. Session context expires after 10 minutes.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            ScrollView {
                VStack(spacing: 6) {
                    if session.entries.isEmpty {
                        Text("No saved preferences").foregroundStyle(.secondary).padding(.top, 22)
                    }
                    ForEach(session.entries.keys.sorted(), id: \.self) { key in
                        HStack {
                            Text(key).frame(width: 122, alignment: .leading)
                            Text(session.entries[key] ?? "").foregroundStyle(.secondary)
                            Spacer()
                            Button {
                                session.alias = key
                                session.preference = session.entries[key] ?? ""
                            } label: { Image(systemName: "pencil") }.help("Edit preference")
                            Button {
                                session.memory("forget", name: key)
                                if session.alias.lowercased() == key { session.alias = ""; session.preference = "" }
                            } label: { Image(systemName: "trash") }.help("Forget preference")
                        }.lineLimit(1).padding(6).background(.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 6))
                    }
                }
            }
        }.disabled(session.busy)
    }
}
