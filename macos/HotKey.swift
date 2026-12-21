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
    private static let escapeID = EventHotKeyID(signature: identifier.signature, id: 2)
    private var escape: EventHotKeyRef?
    private var cancel: (() -> Void)?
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
                  (id.id == HotKey.identifier.id || id.id == HotKey.escapeID.id) else { return OSStatus(eventNotHandledErr) }
            let owner = Unmanaged<HotKey>.fromOpaque(context).takeUnretainedValue()
            if id.id == HotKey.escapeID.id { owner.cancel?() }
            else { owner.action() }
            return noErr
        }, 1, &spec, Unmanaged.passUnretained(self).toOpaque(), &handler)
    }

    func armEscape(_ action: @escaping () -> Void) -> Bool {
        guard handler != nil, escape == nil,
              RegisterEventHotKey(UInt32(kVK_Escape), 0, Self.escapeID,
                                  GetApplicationEventTarget(), 0, &escape) == noErr else { return false }
        cancel = action
        return true
    }

    func disarmEscape() {
        if let escape { UnregisterEventHotKey(escape) }
        escape = nil
        cancel = nil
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
    func testDispatch(stop: Bool = false) -> Bool {
        var event: EventRef?
        guard (stop ? escape : registration) != nil, CreateEvent(nil, OSType(kEventClassKeyboard),
            UInt32(kEventHotKeyPressed), GetCurrentEventTime(), 0, &event) == noErr, let event else { return false }
        defer { ReleaseEvent(event) }
        var id = stop ? Self.escapeID : Self.identifier
        guard SetEventParameter(event, EventParamName(kEventParamDirectObject),
            EventParamType(typeEventHotKeyID), MemoryLayout<EventHotKeyID>.size, &id) == noErr else { return false }
        return SendEventToEventTarget(event, GetApplicationEventTarget()) == noErr
    }

    deinit {
        disarmEscape()
        if let registration { UnregisterEventHotKey(registration) }
        if let handler { RemoveEventHandler(handler) }
    }
}
