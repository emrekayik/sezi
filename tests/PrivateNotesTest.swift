import CryptoKit
import Foundation

@main struct PrivateNotesTest {
    static func main() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: url) }
        let secret = SymmetricKey(size: .bits256)
        let store = PrivateNotes(url: url) { _ in secret }
        let notes = ["private test name": "private test body"]
        try store.save(notes, replacing: [:])
        let loaded = try store.read()
        precondition(loaded == notes)
        let bytes = try Data(contentsOf: url)
        precondition(bytes.range(of: Data("private test".utf8)) == nil)
        let missing = PrivateNotes(url: url) { create in
            precondition(!create)
            throw CocoaError(.fileReadNoPermission)
        }
        precondition((try? missing.read()) == nil)
        precondition((try? store.save([:], replacing: [:])) == nil)
        try store.save([:], replacing: notes)
        let empty = try store.read()
        precondition(empty.isEmpty)
        print("Private note storage passed with a temporary key.")
    }
}
