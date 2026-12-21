import SwiftUI

struct MemoryResults: View {
    @ObservedObject var session: Session
    @State private var query = ""
    @State private var related = false
    @State private var items = [MemorySearch.Item]()
    @State private var unavailable = false
    @State private var searching = false

    var body: some View {
        let request = MemorySearch(library: session.library, query: query, related: related)
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                TextField("Search preferences, routines and notes", text: $query)
                    .textFieldStyle(.roundedBorder).controlSize(.large)
                Toggle("Related results", isOn: $related)
                    .help("Include similar English text using the on-device sentence model.")
            }
            if unavailable {
                Text("English sentence model unavailable. Showing text matches only.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            if searching {
                ProgressView().controlSize(.small)
            } else if items.isEmpty {
                Label(query.isEmpty ? "Search by name or content. Results stay on this Mac." : "No saved items match.",
                      systemImage: "magnifyingglass").foregroundStyle(.secondary)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 8) {
                        ForEach(items) { entry in
                            Button {
                                session.category = entry.category
                                session.selectedEntry = entry
                            } label: {
                                HStack {
                                    VStack(alignment: .leading, spacing: 4) {
                                        Text(entry.name).font(.headline)
                                        Text(entry.value).lineLimit(2).foregroundStyle(.secondary)
                                    }
                                    Spacer()
                                    Text(entry.category.capitalized).font(.caption).foregroundStyle(Color.iris)
                                    Image(systemName: "chevron.right")
                                }.padding(6).contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            Divider()
                        }
                    }
                }
            }
            Spacer(minLength: 0)
        }.task(id: request) {
            items = []
            unavailable = false
            searching = !query.isEmpty
            guard searching else { return }
            try? await Task.sleep(nanoseconds: 180_000_000)
            guard !Task.isCancelled else { return }
            let result = await request.search()
            guard !Task.isCancelled else { return }
            (items, unavailable) = result
            searching = false
        }
    }
}
