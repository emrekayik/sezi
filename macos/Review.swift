import Foundation

// Evaluate the decoded plan, never the user's wording or the display text.
struct Review {
    let id = UUID()
    let count: Int
    let risks: [String]
    let deadline: ContinuousClock.Instant

    init(preview: [String: Any], now: ContinuousClock.Instant = .now) {
        deadline = now.advanced(by: .seconds(120))
        let names: [String]
        if let calls = preview["tool_calls"] as? [[String: Any]], !calls.isEmpty {
            names = calls.map { $0["name"] as? String ?? "" }
        } else if let operation = preview["operation"] as? String {
            names = [operation == "focus" ? "focus_field" : "click_element"]
        } else if let operation = preview["operation"] as? [String: String], operation["set_text"] != nil {
            names = ["set_field_value"]
        } else {
            names = [""]
        }
        count = names.count
        var reasons = [String]()
        for name in names {
            let reason: String
            switch name {
            case "wait", "open_application", "list_applications", "set_volume", "mute_volume", "unmute_volume",
                 "get_active_window", "focus_field", "arrange_window", "scroll", "find_control",
                 "find_youtube_video", "browser_navigation":
                continue
            case "mcp_call": reason = "Start a local MCP server and call a tool"
            case "mcp_inspect": reason = "Start a local MCP server to list its tools"
            case "quit_application", "close_application": reason = "Quit an application"
            case "get_clipboard": reason = "Read the clipboard"
            case "take_screenshot": reason = "Capture the screen"
            case "type_text", "set_field_value": reason = "Enter or replace text"
            case "press_key": reason = "Send a keyboard shortcut"
            case "mouse", "drag", "click_element": reason = "Interact with a control or the pointer"
            case "open_url", "search_web", "search_youtube_and_play_random",
                 "play_random_video", "play_visible_video": reason = "Open web content or play a video"
            default: reason = "Perform an additional action"
            }
            if !reasons.contains(reason) { reasons.append(reason) }
        }
        risks = reasons
    }

    enum Decision: Equatable { case expired, confirm, allow }
    func decision(approval: UUID?, now: ContinuousClock.Instant = .now) -> Decision {
        if now >= deadline { return .expired }
        return risks.isEmpty || approval == id ? .allow : .confirm
    }
}
