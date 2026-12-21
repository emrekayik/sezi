import Foundation
import NaturalLanguage

struct MemorySearch: Equatable {
    struct Item: Identifiable, Equatable {
        let category: String
        let name: String
        let value: String
        var id: String { category + ":" + name }
    }
    let library: [String: [String: String]]
    let query: String
    let related: Bool

    // Plain text results always outrank suggestions. Never send matches to the planner.
    func ranked(distance: ((String, String) -> Double)?) -> [Item] {
        let term = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !term.isEmpty else { return [] }
        let words = term.split(whereSeparator: \.isWhitespace)
        var matches = [(Double, Item)]()
        for category in ["preferences", "routines", "notes"] {
            for (name, value) in library[category] ?? [:] {
                if Task.isCancelled { return [] }
                let title = name.lowercased()
                let text = title + " " + value.lowercased()
                let score: Double
                if title == term { score = 0 }
                else if title.hasPrefix(term) { score = 1 }
                else if title.contains(term) { score = 2 }
                else if words.allSatisfy({ text.contains($0) }) { score = 3 }
                else if related, let distance {
                    let d = distance(term, String(text.prefix(512)))
                    guard d.isFinite, (0...0.55).contains(d) else { continue }
                    score = 4 + d
                } else { continue }
                matches.append((score, Item(category: category, name: name, value: value)))
            }
        }
        return matches.sorted {
            ($0.0, $0.1.name, $0.1.category) < ($1.0, $1.1.name, $1.1.category)
        }.map(\.1)
    }

    func search() async -> ([Item], Bool) {
        let model = related ? NLEmbedding.sentenceEmbedding(for: .english) : nil
        let matches = ranked(distance: model.map { embedding in
            { a, b in embedding.distance(between: a, and: b, distanceType: .cosine) }
        })
        return (matches, related && model == nil)
    }
}
