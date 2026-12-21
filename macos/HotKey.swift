import AppKit
import Carbon.HIToolbox

// Register only the requested combination. No keyboard monitor or event tap.
final class HotKey {
    enum Choice: Int, CaseIterable {
        case controlOption, controlShift, off
        var label: String {
            switch self {
            case .controlOption: return "⌃⌥Space"
            case .controlShift: return "⌃⇧Space"
            case .off: return "Off"
            }
        }
        var modifiers: UInt32 {
            UInt32(controlKey | (self == .controlOption ? optionKey : shiftKey))
        }
    }

    private static let identifier = EventHotKeyID(signature: 0x53657A69, id: 1)
    private var registration: EventHotKeyRef?
    private var handler: EventHandlerRef?
    private let action: () -> Void
    private(set) var selected = Choice.off

    init(action: @escaping () -> Void) {
        self.action = action
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard),
                                 eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, event, context in
            guard let event, let context else { return OSStatus(eventNotHandledErr) }
            var id = EventHotKeyID()
            let status = GetEventParameter(event, EventParamName(kEventParamDirectObject),
                EventParamType(typeEventHotKeyID), nil, MemoryLayout<EventHotKeyID>.size, nil, &id)
            guard status == noErr, id.signature == HotKey.identifier.signature,
                  id.id == HotKey.identifier.id else { return OSStatus(eventNotHandledErr) }
            let owner = Unmanaged<HotKey>.fromOpaque(context).takeUnretainedValue()
            owner.action()
            return noErr
        }, 1, &spec, Unmanaged.passUnretained(self).toOpaque(), &handler)
    }

    func select(_ choice: Choice) -> Bool {
        if choice == selected { return true }
        var next: EventHotKeyRef?
        if choice != .off {
            guard handler != nil, RegisterEventHotKey(UInt32(kVK_Space), choice.modifiers,
                Self.identifier, GetApplicationEventTarget(), 0, &next) == noErr else {
                return false
            }
        }
        if let registration { UnregisterEventHotKey(registration) }
        registration = next
        selected = choice
        return true
    }

    // Test dispatch through the installed handler without injecting keyboard input.
    func testDispatch() -> Bool {
        var event: EventRef?
        guard registration != nil, CreateEvent(nil, OSType(kEventClassKeyboard),
            UInt32(kEventHotKeyPressed), GetCurrentEventTime(), 0, &event) == noErr, let event else { return false }
        defer { ReleaseEvent(event) }
        var id = Self.identifier
        guard SetEventParameter(event, EventParamName(kEventParamDirectObject),
            EventParamType(typeEventHotKeyID), MemoryLayout<EventHotKeyID>.size, &id) == noErr else { return false }
        return SendEventToEventTarget(event, GetApplicationEventTarget()) == noErr
    }

    deinit {
        if let registration { UnregisterEventHotKey(registration) }
        if let handler { RemoveEventHandler(handler) }
    }
}
