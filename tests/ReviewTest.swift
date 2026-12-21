import Foundation

@main struct ReviewTest {
    static func main() {
        let now = ContinuousClock.now
        let safe = Review(preview: ["tool_calls": [["name":"open_application"]]], now: now)
        precondition(safe.decision(approval: nil) == .allow)
        precondition(safe.decision(approval: nil, now: now.advanced(by: .seconds(120))) == .expired)
        let cases: [[String: Any]] = [
            ["operation": ["set_text": "PRIVATE"]],
            ["operation": "press"],
            ["tool_calls": [["name":"scroll"], ["name":"get_clipboard"]]],
            ["tool_calls": [["name":"quit_application"]]],
            ["tool_calls": [["name":"unknown"]]], [:]
        ]
        for raw in cases {
            let review = Review(preview: raw, now: now)
            precondition(review.decision(approval: nil) == .confirm)
            precondition(review.decision(approval: safe.id) == .confirm)
            precondition(review.decision(approval: review.id) == .allow)
            precondition(review.decision(approval: review.id, now: now.advanced(by: .seconds(121))) == .expired)
            precondition(!review.risks.joined().contains("PRIVATE"))
        }
        print("Review checks passed.")
    }
}
