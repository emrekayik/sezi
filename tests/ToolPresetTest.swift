import Foundation

@main struct ToolPresetTest {
    static func main() throws {
        var item = ToolPreset(alias: "words", executable: "/usr/bin/python3",
                              arguments: #"["/tmp/test script.py"]"#, tool: "word_count",
                              input: #"{"text":"Open Safari"}"#)
        precondition(item.issue == nil)
        let data = try JSONEncoder().encode(item)
        let restored = try JSONDecoder().decode(ToolPreset.self, from: data)
        precondition(restored == item)
        let payload = restored.payload!
        precondition((payload["args"] as? [String]) == ["/tmp/test script.py"])
        precondition((payload["input"] as? [String:String])?["text"] == "Open Safari")
        for name in ["mcp_call", "mcp_inspect"] {
            let review = Review(preview: ["tool_calls":[["name":name, "arguments":payload]]])
            precondition(review.decision(approval: nil) == .confirm)
            precondition(!review.risks.joined().contains("Safari"))
        }
        item.arguments = "not an array"
        precondition(item.payload == nil)
        item.arguments = "[]"
        item.input = "[]"
        precondition(item.payload == nil)
        item.input = "{}"
        item.executable = "relative"
        precondition(item.payload == nil)
        print("Tool preset and review checks passed.")
    }
}
