import Foundation

@main struct SearchTest {
    static func main() async {
        let library = ["notes": ["work": "private project", "task": "Open Safari"],
                       "routines": ["work": "Open Notes", "work day": "Open Calendar"],
                       "preferences": ["browser": "Safari"], "history": ["work": "ignored"]]
        let query = MemorySearch(library: library, query: " WORK ", related: false)
        precondition(query.ranked(distance: nil).map(\.id) == ["notes:work", "routines:work", "routines:work day"])
        let multi = MemorySearch(library: library, query: "safari open", related: false)
        precondition(multi.ranked(distance: nil).map(\.name) == ["task"])
        let semantic = MemorySearch(library: library, query: "browser", related: true)
        precondition(semantic.ranked { _, text in text.contains("safari") ? 0.2 : 0.9 }.map(\.name) == ["browser", "task"])
        let (results, unavailable) = await semantic.search()
        precondition(results.first?.name == "browser")
        print("Search passed. English sentence model available:", !unavailable)
    }
}
