import Foundation

struct ToolPreset: Codable, Identifiable, Equatable {
    var alias = ""
    var executable = ""
    var arguments = "[]"
    var tool = ""
    var input = "{}"
    var id: String { alias }

    static var example: Self? {
        guard let path = Bundle.main.path(forResource: "word_count", ofType: "py"),
              let args = try? JSONEncoder().encode(["-I", path]) else { return nil }
        return ToolPreset(alias: "words", executable: "/usr/bin/python3",
                          arguments: String(decoding: args, as: UTF8.self), tool: "word_count",
                          input: #"{"text":"Hello from Sezi"}"#)
    }

    var issue: String? {
        guard alias.range(of: "^[a-zA-Z0-9-]{1,48}$", options: .regularExpression) != nil else {
            return "Use an alias of 1–48 letters, digits or hyphens."
        }
        guard executable.hasPrefix("/"), executable.utf8.count <= 1024,
              executable.rangeOfCharacter(from: .controlCharacters) == nil else {
            return "Choose an absolute path to a local server executable."
        }
        guard let args = parsedArguments, args.count <= 16,
              args.allSatisfy({ $0.utf8.count <= 1024 && $0.rangeOfCharacter(from: .controlCharacters) == nil }) else {
            return "Server arguments must be a JSON array of up to 16 strings."
        }
        guard tool.range(of: "^[a-zA-Z0-9._-]{0,128}$", options: .regularExpression) != nil else {
            return "Use the server’s exact tool name or leave it blank for discovery."
        }
        guard input.utf8.count <= 4096, parsedInput != nil else {
            return "Tool input must be a JSON object of up to 4,096 bytes."
        }
        return nil
    }

    private var parsedArguments: [String]? {
        try? JSONDecoder().decode([String].self, from: Data(arguments.utf8))
    }
    private var parsedInput: [String: Any]? {
        try? JSONSerialization.jsonObject(with: Data(input.utf8)) as? [String: Any]
    }
    var payload: [String: Any]? {
        guard issue == nil, let args = parsedArguments, let input = parsedInput else { return nil }
        return ["alias": alias, "executable": executable, "args": args, "tool": tool, "input": input]
    }
}
