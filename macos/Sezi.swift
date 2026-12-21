import AppKit
import SwiftUI
import AVFoundation

public typealias Stop = @convention(c) () -> Void
public typealias Reply = @convention(c) (UnsafePointer<CChar>) -> Void
public typealias Submit = @convention(c) (UnsafePointer<CChar>, Reply) -> Void

// Both the request and the response are copied before returning across the ABI.
private let worker = DispatchQueue(label: "com.emrekayik.sezi.inference")
private var response = ""
private func receive(_ ptr: UnsafePointer<CChar>) { response = String(cString: ptr) }

final class Session: ObservableObject {
    let submit: Submit
    let activity = Activity()
    let usage = UsageMonitor()
    let listener = Listener()
    let models = ModelStore()
    let updates = Updates()
    var scheduleChanged: () -> Void = {}
    @Published var schedules = (try? JSONDecoder().decode([String: DailySchedule].self, from:
        UserDefaults.standard.data(forKey: "sezi.schedules") ?? Data())) ?? [:] {
        didSet {
            if let data = try? JSONEncoder().encode(schedules) {
                UserDefaults.standard.set(data, forKey: "sezi.schedules")
            }
            scheduleChanged()
        }
    }

    func checkSchedules() {
        guard !testing, !schedules.isEmpty else { return }
        let now = Date()
        var updated = schedules
        for name in schedules.keys { updated[name]?.update(now: now) }
        if updated != schedules { schedules = updated }
    }

    @Published var tools = (try? JSONDecoder().decode([ToolPreset].self, from:
        UserDefaults.standard.data(forKey: "sezi.tools") ?? Data())) ?? [] {
        didSet {
            if let data = try? JSONEncoder().encode(tools) {
                UserDefaults.standard.set(data, forKey: "sezi.tools")
            }
        }
    }
    let speaker = AVSpeechSynthesizer()
    @Published var shortcutChoice = HotKey.Choice.off
    @Published var shortcutError = ""
    var selectShortcut: (HotKey.Choice) -> Void = { _ in }
    var changeSpeech: () -> Void = {}
    @Published var spokenFeedback = UserDefaults.standard.bool(forKey: "sezi.speak")
    @Published var feedbackStyle = FeedbackStyle(rawValue: UserDefaults.standard.string(forKey: "sezi.feedbackStyle") ?? "") ?? .brief {
        didSet { UserDefaults.standard.set(feedbackStyle.rawValue, forKey: "sezi.feedbackStyle") }
    }
    @Published var speechRate = UserDefaults.standard.object(forKey: "sezi.speechRate") as? Double ?? 1.0 {
        didSet { UserDefaults.standard.set(speechRate, forKey: "sezi.speechRate") }
    }

    func announce(_ text: String) {
        guard spokenFeedback else { return }
        speaker.stopSpeaking(at: .immediate)
        let phrase = AVSpeechUtterance(string: text)
        phrase.voice = AVSpeechSynthesisVoice(language: "en-US")
        phrase.rate = AVSpeechUtteranceDefaultSpeechRate * Float(min(1.3, max(0.7, speechRate)))
        speaker.speak(phrase)
    }
    @Published var blockedApps = UserDefaults.standard.dictionary(forKey: "sezi.blockedApps") as? [String: String] ?? [:] {
        didSet { UserDefaults.standard.set(blockedApps, forKey: "sezi.blockedApps") }
    }
    @Published var confirmation: Review?
    private(set) var review: Review?
    var blockedOrigin: Bool {
        guard let id = target?.bundleIdentifier else { return false }
        return blockedApps[id] != nil
    }
    private var pointer = false
    var armEscape: () -> Bool = { false }
    var disarmEscape: () -> Void = {}
    @Published var alias = ""
    @Published var preference = ""
    @Published var keepHistory = UserDefaults.standard.bool(forKey: "sezi.keepHistory") {
        didSet { UserDefaults.standard.set(keepHistory, forKey: "sezi.keepHistory") }
    }
    @Published var history = UserDefaults.standard.stringArray(forKey: "sezi.history") ?? [] {
        didSet { UserDefaults.standard.set(history, forKey: "sezi.history") }
    }
    var testing = false
    private var actionNames = ""
    var selectedEntry: MemorySearch.Item?
    @Published var category = "preferences"
    @Published var library: [String: [String:String]] = [:]
    var entries: [String:String] { library[category] ?? [:] }
    @Published var recent = ""
    var memoryLoaded = false
    @Published var text = ""
    @Published var mirage = false
    @Published var voicePreview = false
    @Published var mode = "command"
    @Published var message = ""
    @Published var busy = false
    @Published var ready = false
    @Published var error = false
    @Published var target: NSRunningApplication?
    var panel: NSPanel!
    @Published var generation = 0

    init(_ submit: @escaping Submit) { self.submit = submit }

    func open(mode initialMode: String = "command") {
        if busy { return }
        let active = NSWorkspace.shared.frontmostApplication
        if active?.processIdentifier != ProcessInfo.processInfo.processIdentifier {
            target = active
        }
        mode = initialMode
        clear()
        text = ""
        present()
    }

    var panelHeight: CGFloat {
        if mode == "welcome" { return 528 }
        if mode == "settings" { return 520 }
        if mode == "permissions" { return 491 }
        if mode == "memory" { return 494 }
        if busy { return 291 }
        return ready || !message.isEmpty ? 421 : 291
    }

    func resize() {
        panel.level = ["permissions", "welcome"].contains(mode) ? .normal : .floating
        let height = panelHeight
        var frame = panel.frame
        frame.origin.y += (frame.height - height) / 2
        frame.size.height = height
        panel.setFrame(frame, display: true)
    }

    func present() {
        resize()
        NSApp.activate(ignoringOtherApps: true)
        panel.makeKeyAndOrderFront(nil)
    }

    func clear() {
        generation += 1
        confirmation = nil
        review = nil
        ready = false
        voicePreview = false
        message = ""
        error = false
        resize()
        let send = submit
        worker.async { send("{\"command\":\"cancel\"}", receive) }
    }

    func decodeSpeech(_ samples: [Int16], completion: @escaping (String?) -> Void) {
        let send = submit
        worker.async {
            var result: String?
            if let data = try? JSONSerialization.data(withJSONObject: ["command":"speech","samples":samples] as [String:Any]) {
                response = ""
                String(decoding: data, as: UTF8.self).withCString { send($0, receive) }
                result = (try? JSONSerialization.jsonObject(with: Data(response.utf8)) as? [String:Any])?["text"] as? String
            }
            let text = result
            DispatchQueue.main.async { completion(text) }
        }
    }

    func dismiss() {
        if listener.mode == .hold { listener.stop() }
        clear()
        panel.orderOut(nil)
        if NSApp.isActive { target?.activate() }
    }

    func memory(_ command: String = "memory", name: String = "", value: String = "") {
        guard !busy else { return }
        var request: [String: Any] = ["command": command]
        if command == "save" || command == "forget" { request["name"] = name; request["category"] = category }
        if command == "save" {
            request["value"] = value
            if category == "routines" { request["tools"] = tools.compactMap(\.payload) }
        }
        guard let data = try? JSONSerialization.data(withJSONObject: request) else { return }
        let input = String(decoding: data, as: UTF8.self)
        let send = submit
        let ticket = generation
        busy = true
        ready = false
        error = false
        message = ""
        worker.async {
            response = ""
            input.withCString { send($0, receive) }
            let result = Data(response.utf8)
            DispatchQueue.main.async {
                self.busy = false
                guard self.generation == ticket else { return }
                let object = (try? JSONSerialization.jsonObject(with: result)) as? [String: Any]
                if let entries = object?["preferences"] as? [String: String],
                   let context = object?["context"] as? [String: Any] {
                    self.memoryLoaded = true
                    self.library = ["preferences": entries, "notes": object?["notes"] as? [String:String] ?? [:], "routines": object?["routines"] as? [String:String] ?? [:]]
                    if command == "forget", self.category == "routines", self.schedules[name] != nil {
                        self.schedules.removeValue(forKey: name)
                    }
                    if command == "save" { self.alias = ""; self.preference = "" }
                    let app = context["app"] as? String
                    let level = (context["volume"] as? Int).map { "Volume \($0)%" }
                    self.recent = [app, level].compactMap { $0 }.joined(separator: " · ")
                } else {
                    self.error = true
                    self.message = object?["error"] as? String ?? "Could not load memory."
                }
            }
        }
    }

    func request(_ kind: String, voice: Bool = false, approval: UUID? = nil) {
        guard !busy, kind != "execute" || ready else { return }
        guard let target, !target.isTerminated else {
            ready = false
            error = true
            message = "Reopen Sezi from the app you want to control."
            resize()
            return
        }
        if blockedOrigin {
            clear()
            error = true
            message = "Commands from this app are blocked in Settings → Privacy."
            resize()
            return
        }
        if kind == "execute" {
            guard let review else { clear(); return }
            switch review.decision(approval: approval) {
            case .expired:
                clear()
                error = true
                message = "This preview expired. Review the request again."
                resize()
                return
            case .confirm:
                confirmation = review
                return
            case .allow:
                confirmation = nil
            }
        }
        var request: [String: Any] = ["command": kind, "pid": target.processIdentifier]
        let executing = kind == "execute"
        if executing, let approval, approval == review?.id {
            request["external_approved"] = true
        }
        let verifying = kind == "verify"
        if kind == "preview" {
            review = nil
            speaker.stopSpeaking(at: .immediate)
            voicePreview = voice
            request["voice"] = voice
            request["mirage"] = mirage
            request["text"] = text
            request["tools"] = tools.compactMap(\.payload)
        }
        guard let data = try? JSONSerialization.data(withJSONObject: request) else { return }
        let input = String(decoding: data, as: UTF8.self)
        let stoppingEnabled = executing && pointer
        if stoppingEnabled && !armEscape() {
            error = true
            message = "Escape is unavailable. Close the conflicting shortcut and preview again."
            ready = false
            return
        }
        if executing && !mirage { activity.show("Running", cancellable: stoppingEnabled) }
        let start = ProcessInfo.processInfo.systemUptime
        let hide = executing || verifying
        if hide {
            panel.orderOut(nil)
            target.activate()
        }
        busy = true
        ready = false
        error = false
        message = executing ? "Running…" : voice ? "Listening for 5 seconds…" : "Preparing preview…"
        resize()
        let ticket = generation
        let send = submit
        worker.asyncAfter(deadline: .now() + (hide ? 0.3 : 0)) {
            response = ""
            input.withCString { send($0, receive) }
            let result = response
            DispatchQueue.main.async {
                if kind == "preview" {
                    self.usage.previewMS = Int((ProcessInfo.processInfo.systemUptime - start) * 1000)
                }
                self.activity.hide()
                if stoppingEnabled { self.disarmEscape() }
                self.busy = false
                guard ticket == self.generation else { return }
                if kind == "preview", self.mirage,
                   let object = try? JSONSerialization.jsonObject(with: Data(result.utf8)) as? [String: Any],
                   object["verify"] as? Bool == true {
                    self.request("verify")
                    return
                }
                self.finish(result)
                // Never read the clipboard, field values or arbitrary screen text aloud.
                if executing && !self.testing && !self.error && self.keepHistory {
                    let date = Date().formatted(date: .abbreviated, time: .shortened)
                    self.history = [date + "  ·  " + self.actionNames] + Array(self.history.prefix(49))
                }
                if let status = self.feedbackStyle.status(failed: self.error, executing: executing, review: self.review) {
                    self.announce(status)
                }
                if !self.ready { self.review = nil }
                if !self.ready { self.voicePreview = false }
                self.resize()
                if hide && (!executing || self.error || !self.message.isEmpty) {
                    self.present()
                }
            }
        }
    }

    func finish(_ raw: String) {
        let obj = (try? JSONSerialization.jsonObject(with: Data(raw.utf8))) as? [String: Any]
        if let preview = obj?["preview"] as? [String: Any],
           let data = try? JSONSerialization.data(withJSONObject: preview, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]) {
            if let calls = preview["tool_calls"] as? [[String: Any]] {
                actionNames = calls.compactMap { $0["name"] as? String }
                    .map { $0.replacingOccurrences(of: "_", with: " ").capitalized }.joined(separator: " → ")
                message = calls.enumerated().map { index, call in
                    let rawName = call["name"] as? String ?? ""
                    let name = rawName.replacingOccurrences(of: "_", with: " ").capitalized
                    let args = call["arguments"] as? [String: Any] ?? [:]
                    if rawName == "mcp_call" || rawName == "mcp_inspect" {
                        let label = rawName == "mcp_call" ? "Call MCP tool" : "Inspect MCP server"
                        let data = try? JSONSerialization.data(withJSONObject: args, options: [.sortedKeys, .prettyPrinted, .withoutEscapingSlashes])
                        return "\(index + 1). " + label + "\n" + String(decoding: data ?? Data(), as: UTF8.self)
                    }
                    let details = args.keys.sorted().map { key in
                        "   " + key + " = " + String(describing: args[key]!)
                    }
                    return (["\(index + 1). " + name] + details).joined(separator: "\n")
                }.joined(separator: "\n\n")
            } else if let control = preview["target"] as? [String: Any],
                      let label = control["label"] as? String, let app = preview["application"] as? String {
                actionNames = "UI control"
                let window = preview["root_label"] as? String ?? ""
                let operation = preview["operation"]
                let action: String
                if let value = (operation as? [String: String])?["set_text"] {
                    action = "Set “" + label + "” to “" + value + "”"
                } else if let verb = operation as? String, ["press", "focus"].contains(verb) {
                    action = verb.capitalized + " “" + label + "”"
                } else {
                    error = true
                    message = "Unknown control operation."
                    return
                }
                let source = preview["mirage_verified_bounds"] == nil ? "Accessibility" : "Accessibility · Mirage verified"
                message = [action, window.isEmpty ? app : app + " — " + window, source].joined(separator: "\n")
            } else {
                message = String(decoding: data, as: UTF8.self)
            }
            pointer = obj?["pointer"] as? Bool == true
            if obj?["workflow"] as? Bool == true {
                if let calls = preview["tool_calls"] as? [[String: Any]],
                   calls.contains(where: { ["find_control","find_youtube_video"].contains($0["name"] as? String ?? "") }) {
                    message += "\nEach search may scroll down up to 8 times."
                }
                if obj?["mirage"] as? Bool == true { message += "\nVerify named controls with Mirage during execution." }
                message += "\nPress Escape to stop between steps."
            } else if pointer {
                let calls = preview["tool_calls"] as? [[String: Any]]
                switch calls?.first?["name"] as? String {
                case "find_control", "find_youtube_video": message += "\nUp to 8 scrolls. Stops without clicking."
                case "search_youtube_and_play_random":
                    message = "1. Open YouTube in your default browser.\n2. Search YouTube for “" +
                        ((calls?.first?["arguments"] as? [String: String])?["query"] ?? "") +
                        "”.\n3. Click one random visible video on the results page."
                case "play_random_video": message += "\nClicks one visible YouTube video."
                default: break
                }
                message += "\nPress Escape to stop."
            }
            review = Review(preview: preview)
            ready = true
        } else if let result = obj?["result"] as? String {
            message = result
        } else {
            error = true
            message = obj?["error"] as? String ?? "Unexpected response from Sezi."
        }
    }
}

let buildLabel: String = {
    let info = Bundle.main.infoDictionary ?? [:]
    let version = info["CFBundleShortVersionString"] as? String ?? "dev"
    let build = info["CFBundleVersion"] as? String ?? "?"
    let revision = info["SeziRevision"] as? String ?? "local"
    return "\(version) (\(build)) · \(revision)"
}()

final class Delegate: NSObject, NSApplicationDelegate {
    let session: Session
    var item: NSStatusItem!
    private var shortcut: HotKey!
    private let choices = NSMenu()
    private let reminders = NSMenuItem(title: "Routine reviews", action: nil, keyEquivalent: "")
    private let shortcutItem = NSMenuItem(title: "Shortcut", action: nil, keyEquivalent: "")
    private let preference = "sezi.shortcut"
    private let stop: Stop
    init(_ submit: @escaping Submit, _ stop: @escaping Stop) {
        session = Session(submit)
        self.stop = stop
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let panel = NSPanel(contentRect: NSRect(x:0,y:0,width:CommandView.width,height:session.panelHeight),
                            styleMask: [.titled, .fullSizeContentView], backing: .buffered, defer:false)
        panel.titleVisibility = .hidden
        panel.titlebarAppearsTransparent = true
        panel.isMovableByWindowBackground = true
        panel.isReleasedWhenClosed = false
        panel.hidesOnDeactivate = false
        panel.level = .floating
        panel.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        session.panel = panel
        let host = NSHostingView(rootView: CommandView(session: session))
        host.safeAreaRegions = []
        panel.contentView = host
        panel.center()
        item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item.button?.image = NSImage(systemSymbolName:"waveform.circle", accessibilityDescription:"Sezi")
        item.button?.toolTip = "Sezi"
        session.listener.session = session
        let menu = NSMenu()
        menu.addItem(withTitle: "Sezi " + buildLabel, action: nil, keyEquivalent: "")
        menu.addItem(.separator())
        let stats = menu.addItem(withTitle: "Measuring usage…", action: nil, keyEquivalent: "")
        session.usage.update(stats)
        Timer.scheduledTimer(withTimeInterval: 3, repeats: true) { [weak self] _ in
            self?.session.usage.update(stats)
        }.tolerance = 0.5
        let open = menu.addItem(withTitle:"Open Sezi…", action:#selector(showPanel), keyEquivalent:"")
        open.target = self
        reminders.isHidden = true
        menu.addItem(reminders)
        session.scheduleChanged = { [weak self] in self?.refreshReminders() }
        if !CommandLine.arguments.contains("--workflow-test") && !CommandLine.arguments.contains("--smoke-test") {
            session.checkSchedules()
            refreshReminders()
            Timer.scheduledTimer(withTimeInterval: 15, repeats: true) { [weak self] _ in
                self?.session.checkSchedules()
            }.tolerance = 2
        }
        let settings = menu.addItem(withTitle: "Settings…", action: #selector(showSettings), keyEquivalent: ",")
        settings.target = self
        if !CommandLine.arguments.contains("--workflow-test") {
            session.updates.start(in: menu)
        }
        let permissions = menu.addItem(withTitle: "Permissions…", action: #selector(showPermissions), keyEquivalent: "")
        permissions.target = self
        let speech = menu.addItem(withTitle: "Spoken feedback", action: #selector(toggleSpeech(_:)), keyEquivalent: "")
        speech.state = session.spokenFeedback ? .on : .off
        speech.target = self
        session.changeSpeech = { [weak self, weak speech] in
            if let speech { self?.toggleSpeech(speech) }
        }
        session.selectShortcut = { [weak self] in self?.configure($0, save: true) }
        let wake = menu.addItem(withTitle: "Listen for Hey Sezi", action: #selector(toggleWake), keyEquivalent: "")
        wake.target = self
        session.listener.changed = { [weak self] mode in
            wake.state = mode == .wake ? .on : .off
            self?.item.button?.title = mode == nil ? "" : " Listening"
        }
        shortcut = HotKey { [weak self] in
            guard let self, !self.session.busy else { return }
            if self.session.panel.isKeyWindow { self.session.dismiss() }
            else { self.showPanel() }
        }
        session.armEscape = { [weak self] in
            guard let self else { return false }
            return self.shortcut.armEscape(self.stop)
        }
        session.disarmEscape = { [weak self] in self?.shortcut.disarmEscape() }
        for choice in HotKey.Choice.allCases {
            let option = choices.addItem(withTitle: choice.label, action: #selector(changeShortcut(_:)), keyEquivalent: "")
            option.tag = choice.rawValue
            option.target = self
        }
        menu.addItem(shortcutItem)
        shortcutItem.submenu = choices
        let saved = HotKey.Choice(rawValue: UserDefaults.standard.integer(forKey: preference)) ?? .controlOption
        configure(saved, save: false)
        menu.addItem(.separator())
        menu.addItem(withTitle:"Quit Sezi", action:#selector(NSApplication.terminate(_:)), keyEquivalent:"q")
        item.menu = menu
        if !CommandLine.arguments.contains("--workflow-test"),
           !CommandLine.arguments.contains("--smoke-test"),
           !UserDefaults.standard.bool(forKey: "sezi.finishedWelcome") {
            session.open(mode: "welcome")
        }
        if CommandLine.arguments.contains("--workflow-test") {
            session.testing = true
            DispatchQueue.main.async { WorkflowTest(self.session).start() }
        }
        if CommandLine.arguments.contains("--smoke-test") {
            session.testing = true
            session.spokenFeedback = false
            DispatchQueue.main.async {
                var stopped = false
                guard self.shortcut.armEscape({ stopped = true }),
                      self.shortcut.testDispatch(stop: true), stopped else {
                    print("Escape dispatch failed.")
                    exit(1)
                }
                self.shortcut.disarmEscape()
                guard !self.shortcut.testDispatch(stop: true), self.shortcut.testDispatch(), self.session.panel.isVisible else {
                    print("Global shortcut registration or event dispatch failed.")
                    exit(1)
                }
                self.session.mirage = true
                self.session.text = "Open Safari and set the volume to 40 percent"
                self.session.request("preview")
                self.checkPreview(100)
            }
        }
    }

    private func refreshReminders() {
        let due = session.schedules.filter { $0.value.pending }.keys.sorted()
        reminders.isHidden = due.isEmpty
        item.button?.image = NSImage(systemSymbolName: due.isEmpty ? "waveform.circle" : "clock.badge.checkmark",
                                    accessibilityDescription: due.isEmpty ? "Sezi" : "Sezi routine due")
        let submenu = NSMenu()
        for name in due {
            let entry = submenu.addItem(withTitle: name, action: #selector(reviewRoutine(_:)), keyEquivalent: "")
            entry.representedObject = name
            entry.target = self
        }
        if !due.isEmpty {
            submenu.addItem(.separator())
            submenu.addItem(withTitle: "Dismiss all", action: #selector(dismissReminders), keyEquivalent: "").target = self
        }
        reminders.submenu = submenu
    }

    @objc private func reviewRoutine(_ sender: NSMenuItem) {
        guard !session.busy, !session.ready, let name = sender.representedObject as? String,
              session.schedules[name]?.pending == true else { return }
        session.open()
        session.text = name
        session.schedules[name]?.dismiss()
    }

    @objc private func dismissReminders() {
        session.schedules = session.schedules.mapValues {
            var updated = $0
            updated.dismiss()
            return updated
        }
    }

    @objc private func changeShortcut(_ sender: NSMenuItem) {
        if let choice = HotKey.Choice(rawValue: sender.tag) { configure(choice, save: true) }
    }

    private func configure(_ choice: HotKey.Choice, save: Bool) {
        let success = shortcut.select(choice)
        if save && success { UserDefaults.standard.set(choice.rawValue, forKey: preference) }
        session.shortcutChoice = shortcut.selected
        session.shortcutError = success ? "" : choice.label + " is unavailable. Choose another shortcut."
        shortcutItem.title = success ? "Shortcut  " + choice.label : choice.label + " unavailable — choose another"
        for option in choices.items {
            option.state = option.tag == shortcut.selected.rawValue ? .on : .off
        }
        item.button?.toolTip = success ? "Sezi · " + choice.label : "Sezi · Shortcut unavailable"
    }

    func applicationWillTerminate(_ notification: Notification) {
        session.listener.stop()
        shortcut.disarmEscape()
        _ = shortcut.select(.off)
    }

    private func checkPreview(_ attempts: Int, youtube: Bool = false) {
        if session.busy && attempts > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { self.checkPreview(attempts - 1, youtube: youtube) }
            return
        }
        let expected = youtube ? ["1. Open YouTube", "2. Search YouTube", "Rust tutorials", "3. Click", "Escape"] : ["Safari", "40"]
        guard item.button != nil, session.panel.isVisible, session.ready,
              expected.allSatisfy({ session.message.contains($0) }) else {
            print("Preview test failed: " + session.message)
            exit(1)
        }
        session.clear()
        if !youtube {
            session.text = "Open YouTube, search for Rust tutorials and play a random video"
            session.request("preview")
            checkPreview(100, youtube: true)
            return
        }
        // Exercise both forms of control preview without interacting with another app.
        session.finish(#"{"preview":{"application":"Example","target":{"label":"Name"},"operation":{"set_text":"Alice"}}}"#)
        guard session.ready, session.message.contains("Alice"), !session.message.contains("Mirage verified") else {
            print("Field preview failed.")
            exit(1)
        }
        session.clear()
        session.finish(#"{"preview":{"application":"Example","target":{"label":"Save"},"operation":"press","mirage_verified_bounds":[1,2,3,4]}}"#)
        guard session.ready, session.message.contains("Save"), session.message.contains("Mirage verified") else {
            print("Verified control preview failed.")
            exit(1)
        }
        session.clear()
        session.mode = "memory"
        checkMemory(100)
    }

    private func checkMemory(_ attempts: Int) {
        if !session.memoryLoaded && attempts > 0 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { self.checkMemory(attempts - 1) }
            return
        }
        guard session.memoryLoaded, !session.error, !session.ready else {
            print("Memory tab failed: " + session.message)
            exit(1)
        }
        showPermissions()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { self.checkPermissions() }
    }

    private func checkPermissions() {
        guard Listener.wakePhrase("Hey, Sezi!"), Listener.wakePhrase("Hey Caesy."), !Listener.wakePhrase("Don't say hey Sezi"),
              Listener.samples(Data([1,0,255,255,0])) == [1,-1],
              windowFrame("right", .zero, CGRect(x: 0, y: 0, width: 1200, height: 800))?.minX == 600 else {
            print("Audio and window checks failed.")
            exit(1)
        }
        let links = Permission.allCases.map { $0.settingsURL }
        guard session.mode == "permissions", session.panel.isVisible,
              session.panel.level == .normal, !session.ready,
              Set(links).count == 4, links.allSatisfy({ NSWorkspace.shared.urlForApplication(toOpen: $0) != nil }),
              Permission.automation.status == .review else {
            print("Permissions panel failed.")
            exit(1)
        }
        for permission in Permission.allCases {
            print(permission.rawValue, permission.status.rawValue)
        }
        showSettings()
        guard session.mode == "settings", session.shortcutChoice == shortcut.selected,
              session.models.models.map(\.name) == ["Whistle", "Mirage"],
              session.updates.available, ToolPreset.example?.payload != nil,
              Bundle.main.url(forResource: "Sezi", withExtension: "icns") != nil else {
            print("Settings, icon or model catalog failed.")
            exit(1)
        }
        session.open(mode: "welcome")
        guard session.mode == "welcome", !session.ready, session.panel.level == .normal else {
            print("Welcome guide failed.")
            exit(1)
        }
        session.dismiss()
        print("Menu, shortcut, previews, memory, permissions, settings, model catalog and welcome guide passed.")
        NSApp.terminate(nil)
    }

    @objc func toggleSpeech(_ sender: NSMenuItem) {
        session.spokenFeedback.toggle()
        UserDefaults.standard.set(session.spokenFeedback, forKey: "sezi.speak")
        sender.state = session.spokenFeedback ? .on : .off
        session.speaker.stopSpeaking(at: .immediate)
        if session.feedbackStyle != .errors { session.announce("Spoken feedback on.") }
    }
    @objc func toggleWake() {
        if session.listener.mode != nil { session.listener.stop() }
        else { session.listener.start(.wake) }
    }
    @objc func showSettings() { session.open(mode: "settings") }
    @objc func showPermissions() { session.open(mode: "permissions") }
    @objc func showPanel() { session.open() }
}

@_cdecl("sezi_start_v3")
public func start(_ submit: @escaping Submit, _ stop: @escaping Stop, _ progress: @escaping ProgressRead) {
    let app = NSApplication.shared
    let delegate = Delegate(submit, stop)
    delegate.session.activity.progress = progress
    app.setActivationPolicy(.accessory)
    app.delegate = delegate
    withExtendedLifetime(delegate) { app.run() }
}
