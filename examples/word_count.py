"""Small, offline MCP stdio example for Sezi. Requires Python 3."""
import json
import sys

TOOL = {
    "name": "word_count",
    "description": "Count whitespace-separated words in the supplied text.",
    "inputSchema": {
        "type": "object",
        "properties": {"text": {"type": "string"}},
        "required": ["text"],
        "additionalProperties": False,
    },
}


def respond(request):
    method = request.get("method")
    params = request.get("params", {})
    if method == "initialize":
        return {
            "protocolVersion": "2025-11-25",
            "serverInfo": {"name": "word-count", "version": "1.0"},
            "capabilities": {"tools": {}},
        }
    if method == "tools/list":
        return {"tools": [TOOL]}
    if method == "tools/call" and params.get("name") == TOOL["name"]:
        args = params.get("arguments", {})
        if set(args) != {"text"} or not isinstance(args["text"], str):
            return {"isError": True, "content": [{"type": "text", "text": "Expected text."}]}
        return {"content": [{"type": "text", "text": f"Words: {len(args['text'].split())}"}]}
    if method == "ping":
        return {}
    return None


if __name__ == "__main__":
    for line in sys.stdin:
        request = json.loads(line)
        if "id" not in request:
            continue
        response = {"jsonrpc": "2.0", "id": request["id"]}
        result = respond(request)
        if result is None:
            response["error"] = {"code": -32601, "message": "Method not found"}
        else:
            response["result"] = result
        print(json.dumps(response), flush=True)
