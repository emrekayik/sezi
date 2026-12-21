import CryptoKit
import Foundation
import Security

// Private notes have a separate store and never enter the command or search library.
struct PrivateNotes {
    typealias Notes = [String: String]
    let url: URL
    let key: (_ create: Bool) throws -> SymmetricKey

    static let local = PrivateNotes(
        url: FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/Sezi/PrivateNotes.sealed"),
        key: keychain
    )

    private static func keychain(create: Bool) throws -> SymmetricKey {
        let item: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "com.emrekayik.sezi.private-notes",
            kSecAttrAccount as String: "local-v1",
            kSecAttrSynchronizable as String: false
        ]
        var query = item
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecSuccess {
            guard let bytes = result as? Data, bytes.count == 32 else { throw CocoaError(.fileReadCorruptFile) }
            return SymmetricKey(data: bytes)
        }
        guard create && status == errSecItemNotFound else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(status))
        }
        let secret = SymmetricKey(size: .bits256)
        var entry = item
        entry[kSecValueData as String] = secret.withUnsafeBytes { Data($0) }
        entry[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        let saved = SecItemAdd(entry as CFDictionary, nil)
        guard saved == errSecSuccess else { throw NSError(domain: NSOSStatusErrorDomain, code: Int(saved)) }
        return secret
    }

    func read() throws -> Notes {
        let data: Data
        do { data = try Data(contentsOf: url) }
        catch CocoaError.fileReadNoSuchFile { return [:] }
        let box = try AES.GCM.SealedBox(combined: data)
        let clear = try AES.GCM.open(box, using: key(false))
        return try JSONDecoder().decode(Notes.self, from: clear)
    }

    func save(_ notes: Notes, replacing original: Notes) throws {
        let exists = FileManager.default.fileExists(atPath: url.path)
        guard try read() == original else { throw CocoaError(.fileWriteFileExists) }
        let data = try JSONEncoder().encode(notes)
        let box = try AES.GCM.seal(data, using: key(!exists))
        guard let encrypted = box.combined else { throw CocoaError(.fileWriteUnknown) }
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(),
                                                withIntermediateDirectories: true,
                                                attributes: [.posixPermissions: 0o700])
        try encrypted.write(to: url, options: .atomic)
    }
}
