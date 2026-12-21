import CryptoKit
import SwiftUI

struct OptionalModel: Decodable {
    let name: String
    let revision: String
    let bytes: Int
    let sha256: String

    var filename: String { name.lowercased() + ".cact" }
    var url: URL {
        URL(string: "https://huggingface.co/Cactus-Compute/\(name.lowercased())/resolve/\(revision)/\(filename)")!
    }

    func install(_ file: URL, in directory: URL) throws {
        guard try file.resourceValues(forKeys: [.fileSizeKey]).fileSize == bytes else {
            throw CocoaError(.fileReadCorruptFile)
        }
        let data = try Data(contentsOf: file)
        guard SHA256.hash(data: data).map({ String(format: "%02x", $0) }).joined() == sha256 else {
            throw CocoaError(.fileReadCorruptFile)
        }
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try data.write(to: directory.appendingPathComponent(filename), options: .atomic)
    }
}

final class ModelStore: ObservableObject {
    let models: [OptionalModel]
    private let folder = FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Application Support/Sezi/Models")
    @Published var active: String?
    @Published var note = ""
    private var task: URLSessionDownloadTask?

    init() {
        if let url = Bundle.main.url(forResource: "models", withExtension: "json"),
           let data = try? Data(contentsOf: url),
           let catalog = try? JSONDecoder().decode([OptionalModel].self, from: data) {
            models = catalog
        } else {
            models = []
            note = "Model catalog unavailable. Rebuild or reinstall Sezi."
        }
    }

    func bundled(_ model: OptionalModel) -> Bool {
        Bundle.main.url(forResource: model.filename, withExtension: nil) != nil
    }

    func installed(_ model: OptionalModel) -> Bool {
        FileManager.default.fileExists(atPath: folder.appendingPathComponent(model.filename).path)
    }

    func download(_ model: OptionalModel) {
        guard active == nil, !bundled(model) else { return }
        note = ""
        active = model.name
        task = URLSession.shared.downloadTask(with: model.url) { [weak self, folder] file, response, error in
            let result: String
            do {
                if let error { throw error }
                guard let file, (response as? HTTPURLResponse)?.statusCode == 200 else {
                    throw URLError(.badServerResponse)
                }
                try model.install(file, in: folder)
                result = model.name + " is ready."
            } catch {
                result = error.localizedDescription
            }
            DispatchQueue.main.async {
                self?.note = result
                self?.task = nil
                self?.active = nil
            }
        }
        task?.resume()
    }

    func cancel() { task?.cancel() }

    func remove(_ model: OptionalModel) {
        guard active == nil, !bundled(model) else { return }
        do {
            try FileManager.default.removeItem(at: folder.appendingPathComponent(model.filename))
            note = "Removed from disk. Quit Sezi to unload any active copy."
        } catch { note = error.localizedDescription }
    }
}

struct ModelsView: View {
    @ObservedObject var store: ModelStore
    @State private var removing: OptionalModel?

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            row("Needle 3", "Command planning · Required") { Text("Built in") }
            ForEach(store.models, id: \.name) { model in
                Divider()
                let detail = model.name == "Whistle" ? "English voice input · Requires FFmpeg" : "Visual verification"
                let size = ByteCountFormatter.string(fromByteCount: Int64(model.bytes), countStyle: .file)
                row(model.name, detail + " · " + size) {
                    if store.bundled(model) { Text("Built in") }
                    else if store.active == model.name {
                        ProgressView().controlSize(.small)
                        Button("Cancel") { store.cancel() }
                    } else if store.installed(model) {
                        Button("Remove…") { removing = model }.disabled(store.active != nil)
                    } else {
                        Button("Download") { store.download(model) }.disabled(store.active != nil)
                    }
                }
            }
            Divider()
            Text(store.note.isEmpty ? "Downloads come from Cactus on Hugging Face. Inference runs on this Mac." : store.note)
                .font(.callout).foregroundStyle(.secondary)
            Spacer(minLength: 0)
        }
        .alert("Remove \(removing?.name ?? "model") from this Mac?",
               isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
               presenting: removing) { model in
            Button("Remove", role: .destructive) { store.remove(model) }
            Button("Cancel", role: .cancel) {}
        }
    }

    private func row<Actions: View>(_ name: String, _ detail: String, @ViewBuilder actions: () -> Actions) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                Text(name).font(.headline)
                Text(detail).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            actions()
        }.frame(height: 52)
    }
}
