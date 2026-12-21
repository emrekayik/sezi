import Foundation

@main
struct ModelTest {
    static func main() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let data = try Data(contentsOf: URL(fileURLWithPath: "macos/models.json"))
        let models = try JSONDecoder().decode([OptionalModel].self, from: data)
        precondition(models.count == 2)
        for model in models {
            let source: URL
            if CommandLine.arguments.contains("--network") {
                let (file, response) = try await URLSession.shared.download(from: model.url)
                guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw URLError(.badServerResponse) }
                source = file
            } else {
                source = URL(fileURLWithPath: ".cactus/" + model.filename).resolvingSymlinksInPath()
            }
            try model.install(source, in: root)
            let bad = root.appendingPathComponent("bad")
            try Data(repeating: 0, count: model.bytes).write(to: bad)
            do {
                try model.install(bad, in: root)
                fatalError("Accepted corrupt model")
            } catch CocoaError.fileReadCorruptFile {}
            let installed = root.appendingPathComponent(model.filename)
            precondition(FileManager.default.contentsEqual(atPath: source.path, andPath: installed.path))
            print(model.name, "verified")
        }
    }
}
