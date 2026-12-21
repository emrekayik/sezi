import SwiftUI
import AVFoundation

// One capture process. PCM stays in memory and is never added to history.
final class Listener: ObservableObject {
    enum Mode { case wake, hold }
    @Published private(set) var mode: Mode?
    private var process: Process?
    private var stream: FileHandle?
    private var pcm = Data()
    private var probing = false
    private var hasInput = false
    private var lastProbe = 0
    private var generation = 0
    weak var session: Session?
    var changed: (Mode?) -> Void = { _ in }

    func stop() {
        generation += 1
        stream?.readabilityHandler = nil
        stream = nil
        if let process, process.isRunning { process.terminate() }
        process = nil
        mode = nil
        changed(nil)
        probing = false
        hasInput = false
        pcm.removeAll()
        lastProbe = 0
    }

    func start(_ kind: Mode) {
        guard let session, !session.busy, !session.ready, mode == nil else { return }
        if kind == .hold && session.blockedOrigin {
            session.error = true
            session.message = "Commands from this app are blocked in Settings → Privacy."
            session.resize()
            return
        }
        guard AVCaptureDevice.authorizationStatus(for: .audio) == .authorized else {
            session.open(mode: "permissions")
            return
        }
        session.speaker.stopSpeaking(at: .immediate)
        let proc = Process(), pipe = Pipe()
        guard let path = ["/opt/homebrew/bin/ffmpeg","/usr/local/bin/ffmpeg"].first(where: FileManager.default.isExecutableFile) else {
            fail("Install FFmpeg to use voice commands.")
            return
        }
        proc.executableURL = URL(fileURLWithPath: path)
        proc.arguments = ["-nostdin","-loglevel","error","-f","avfoundation","-i",":default","-ac","1","-ar","16000","-f","s16le","pipe:1"]
        proc.standardOutput = pipe
        proc.standardError = FileHandle.nullDevice
        let token = generation
        do { try proc.run() } catch { fail(error.localizedDescription); return }
        process = proc
        stream = pipe.fileHandleForReading
        mode = kind
        changed(kind)
        stream?.readabilityHandler = { [weak self] file in
            let bytes = file.availableData
            DispatchQueue.main.async {
                guard let self, self.generation == token else { return }
                if bytes.isEmpty { self.fail("Microphone input stopped."); return }
                self.consume(bytes)
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now()+6) { [weak self] in
            if let self, self.generation == token, !self.hasInput { self.fail("Microphone unavailable.") }
        }
        if kind == .hold {
            DispatchQueue.main.asyncAfter(deadline: .now()+12) { [weak self] in
                if self?.generation == token { self?.release() }
            }
        }
    }

    private func fail(_ reason: String) {
        stop()
        guard let session, !session.busy, !session.ready else { return }
        session.open()
        session.error = true
        session.message = reason
        session.resize()
    }

    private func consume(_ bytes: Data) {
        guard let session else { stop(); return }
        hasInput = true
        if mode == .wake && (session.panel.isVisible || session.busy || session.ready || session.speaker.isSpeaking) {
            pcm.removeAll()
            return
        }
        pcm.append(bytes)
        guard mode == .wake else { return }
        if pcm.count > 80000 { pcm.removeFirst((pcm.count-80000) & ~1) }
        lastProbe += bytes.count
        guard !probing, lastProbe >= 32000 else { return }
        lastProbe = 0
        let samples = Self.samples(pcm)
        guard samples.contains(where: { $0.magnitude > 550 }) else { return }
        probing = true
        let token = generation
        session.decodeSpeech(samples) { [weak self] text in
            guard let self, token == self.generation else { return }
            self.probing = false
            guard !session.panel.isVisible, !session.busy, !session.ready else { return }
            guard let text else { self.fail("Whistle unavailable. Check the voice model."); return }
            guard Self.wakePhrase(text) else { return }
            self.pcm.removeAll()
            session.open()
            DispatchQueue.main.asyncAfter(deadline: .now()+0.15) {
                guard self.generation == token, session.panel.isKeyWindow, session.mode == "command",
                      session.text.isEmpty, !session.ready, !session.busy else { return }
                session.request("preview", voice: true)
            }
        }
    }

    static func wakePhrase(_ text: String) -> Bool {
        let words = text.lowercased().split(whereSeparator: { !$0.isLetter })
        // Whistle transcribes the English synthetic pronunciation as “Caesy”.
        return words == ["hey","sezi"] || words == ["hey","caesy"]
    }

    static func samples(_ bytes: Data) -> [Int16] {
        bytes.withUnsafeBytes { raw in
            stride(from: 0, to: max(0, raw.count - 1), by: 2).map {
                raw.loadUnaligned(fromByteOffset: $0, as: Int16.self)
            }
        }
    }

    func release() {
        guard mode == .hold, let session else { return }
        let samples = Self.samples(pcm)
        stop()
        guard session.panel.isVisible, !session.ready, !session.busy else { return }
        guard samples.count >= 4800 else { fail("Hold to talk a little longer."); return }
        let ticket = session.generation
        session.busy = true
        session.message = "Transcribing…"
        session.decodeSpeech(samples) { text in
            session.busy = false
            guard ticket == session.generation else { return }
            guard let text, !text.isEmpty else { self.fail("No speech detected."); return }
            session.text = text
            session.request("preview")
        }
    }
}

struct HoldToTalk: View {
    @ObservedObject var listener: Listener
    var body: some View {
        Label(listener.mode == .wake ? "Wake word on" : listener.mode == .hold ? "Release" : "Hold to talk", systemImage: "waveform")
            .font(.callout).foregroundStyle(listener.mode == .hold ? Color.red : Color.iris)
            .padding(.vertical, 6).contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { _ in
                if self.listener.mode == nil { self.listener.start(.hold) }
            }.onEnded { _ in self.listener.release() })
            .onDisappear { if listener.mode == .hold { listener.stop() } }
    }
}
