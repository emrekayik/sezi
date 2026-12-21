#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target
swift_flags=(-module-cache-path "$PWD/target/swift-cache")
run_check() {
    local name=$1
    shift
    swiftc "${swift_flags[@]}" "$@" "tests/${name}Test.swift" -o "target/${name}Test"
    "target/${name}Test"
}
run_check ToolPreset macos/ToolPreset.swift macos/Review.swift
run_check DailySchedule macos/DailySchedule.swift
run_check MemorySearch macos/MemorySearch.swift
run_check Review macos/Review.swift macos/Feedback.swift
run_check PrivateNotes macos/PrivateNotes.swift
if [[ "${1:-}" == --models ]]; then
    run_check Model macos/Models.swift
fi
