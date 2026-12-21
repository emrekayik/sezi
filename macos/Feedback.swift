import Foundation

enum FeedbackStyle: String, CaseIterable {
    case brief = "Brief"
    case detailed = "Detailed"
    case errors = "Errors only"

    // Intentionally no text, transcript, argument or result inputs.
    func status(failed: Bool, executing: Bool, review: Review?) -> String? {
        if failed {
            return executing ? "Action stopped. Check the panel before trying again."
                             : "Could not prepare the request. Check the panel."
        }
        guard self != .errors else { return nil }
        guard self == .detailed else {
            return executing ? "Done." : review == nil ? "Result ready." : "Ready for review."
        }
        guard let review else { return "Your result is ready in the panel." }
        let amount = review.count == 1 ? "One action" : "\(review.count) actions"
        if executing { return amount + " completed." }
        return amount + " ready for review." + (review.risks.isEmpty ? "" : " Extra confirmation required.")
    }
}
