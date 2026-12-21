import SwiftUI

extension Color {
    static let iris = Color(nsColor: NSColor(name: nil) { appearance in
        appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            ? NSColor(srgbRed: 0.72, green: 0.66, blue: 1, alpha: 1)
            : NSColor(srgbRed: 0.33, green: 0.23, blue: 0.78, alpha: 1)
    })
}

struct ActionStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.system(size: 13, weight: .semibold))
            .foregroundStyle(.white).padding(.horizontal, 15).frame(height: 32)
            .background(Color(red: 0.38, green: 0.28, blue: 0.84).gradient,
                        in: RoundedRectangle(cornerRadius: 9))
            .opacity(enabled ? configuration.isPressed ? 0.75 : 1 : 0.48)
    }
}

struct CommandView: View {
    static let width: CGFloat = 584
    @ObservedObject var session: Session
    @FocusState private var editing: Bool
    private var locked: Bool { session.busy || session.ready }
    private var empty: Bool { session.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    private let modes = [
        ("command", "Command", "command"),
        ("memory", "Memory", "tray.full"),
        ("permissions", "Permissions", "lock.shield"),
        ("settings", "Settings", "gearshape")
    ]

    var body: some View {
        VStack(spacing: 0) {
            header
            if session.mode != "welcome" { tabs }
            Divider()
            if session.mode == "welcome" {
                WelcomeView(session: session)
            } else if session.mode == "settings" {
                SettingsView(session: session).padding(20)
            } else if session.mode == "permissions" {
                PermissionsView().padding(20)
            } else if session.mode == "memory" {
                MemoryView(session: session).padding(20)
            } else {
                VStack(alignment: .leading, spacing: 14) {
                    composer
                    if session.ready || !session.message.isEmpty { result }
                    else { suggestions }
                    Spacer(minLength: 0)
                }.padding(.horizontal, 20).padding(.top, 18)
                Divider()
                footer
            }
        }
        .frame(width: Self.width, height: session.panelHeight, alignment: .top)
        .background(LinearGradient(colors: [Color.iris.opacity(0.08), .clear],
                                   startPoint: .topLeading, endPoint: .center))
        .background(Color(nsColor: .windowBackgroundColor))
        .tint(.iris)
        .alert("Run sensitive actions?", isPresented: Binding(
            get: { session.confirmation != nil },
            set: { if !$0 { session.confirmation = nil } }
        ), presenting: session.confirmation) { review in
            Button("Cancel", role: .cancel) {}
            Button("Run once", role: .destructive) { session.request("execute", approval: review.id) }
        } message: { review in
            Text(review.risks.map { "• " + $0 }.joined(separator: "\n") +
                 "\n\nCheck the reviewed steps and target before continuing.")
        }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { note in
            if note.object as? NSWindow === session.panel { editing = !locked && session.mode == "command" }
        }
        .onChange(of: session.mode) { _, mode in
            session.clear()
            if mode == "memory" {
                session.alias = ""
                session.preference = ""
                session.memory()
            } else { editing = mode == "command" }
        }
    }

    private var header: some View {
        HStack(spacing: 9) {
            Image(systemName: "waveform").font(.system(size: 17, weight: .bold))
                .foregroundStyle(.white).frame(width: 31, height: 31)
                .background(LinearGradient(colors: [.purple, .indigo], startPoint: .topLeading,
                                           endPoint: .bottomTrailing), in: RoundedRectangle(cornerRadius: 10))
            Text("Sezi").font(.system(size: 20, weight: .bold, design: .rounded))
            Text(buildLabel).font(.caption).foregroundStyle(.secondary).fixedSize()
            Spacer()
            if let icon = session.target?.icon {
                Image(nsImage: icon).resizable().frame(width: 18, height: 18)
            }
            Text(session.target?.localizedName ?? "No active app")
                .lineLimit(1).foregroundStyle(.secondary).font(.callout)
            Button { session.dismiss() } label: {
                Image(systemName: "xmark").font(.system(size: 11, weight: .semibold))
                    .frame(width: 23, height: 23).background(.primary.opacity(0.07), in: Circle())
            }.buttonStyle(.plain).keyboardShortcut(.cancelAction).help("Dismiss (Esc)").accessibilityLabel("Dismiss")
        }.padding(.horizontal, 20).padding(.top, 17).padding(.bottom, 9)
    }

    private var tabs: some View {
        HStack(spacing: 0) {
            ForEach(modes, id: \.0) { mode in
                let selected = session.mode == mode.0
                Button { session.mode = mode.0 } label: {
                    Label(mode.1, systemImage: mode.2)
                        .labelStyle(.titleAndIcon).font(.system(size: 13, weight: .medium))
                        .foregroundStyle(selected ? Color.iris : Color.secondary)
                        .frame(maxWidth: .infinity).frame(height: 39).contentShape(Rectangle())
                        .overlay(alignment: .bottom) {
                            if selected { Capsule().fill(Color.iris).frame(height: 2) }
                        }
                }.buttonStyle(.plain).disabled(locked)
                    .accessibilityAddTraits(selected ? .isSelected : [])
            }
        }.padding(.horizontal, 14)
    }

    private var composer: some View {
        HStack(spacing: 12) {
            Image(systemName: "chevron.right")
                .font(.system(size: 16, weight: .bold)).foregroundStyle(Color.iris)
            if locked {
                Text(session.voicePreview ? "Voice command" : session.text)
                    .font(.system(size: 16)).lineLimit(2).truncationMode(.middle)
                    .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                TextField("Enter a command or describe a UI action",
                          text: $session.text, axis: .vertical)
                    .font(.system(size: 16)).textFieldStyle(.plain).lineLimit(1...2).focused($editing)
                    .onSubmit { if !empty { session.request("preview") } }
            }
            Button { session.request("preview", voice: true) } label: {
                Image(systemName: session.busy && session.voicePreview ? "waveform" : "mic.fill").font(.system(size: 16))
                        .symbolEffect(.pulse, isActive: session.busy && session.voicePreview)
                    .foregroundStyle(Color.iris).frame(width: 34, height: 34)
                    .background(Color.iris.opacity(0.12), in: Circle())
            }.buttonStyle(.plain).help("Record a five-second English command")
                .accessibilityLabel("Record voice command").disabled(locked)
        }.padding(.horizontal, 14).frame(height: 62)
            .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 14))
            .overlay(RoundedRectangle(cornerRadius: 14).stroke(editing ? Color.iris.opacity(0.7) : .primary.opacity(0.13)))
    }

    private var suggestions: some View {
        HStack(spacing: 9) {
            Text("Try").foregroundStyle(.secondary)
            example("Safari", "safari", "Open Safari")
            example("Click Save", "cursorarrow.click", "Click the Save button")
            example("Scroll down", "arrow.down", "Scroll down")
            example("YouTube", "play.rectangle", "Open YouTube, search for Rust tutorials and play a random video")
        }.font(.callout)
    }

    private func example(_ title: String, _ icon: String, _ text: String) -> some View {
        Button { session.text = text; editing = true } label: {
            Label(title, systemImage: icon).padding(.horizontal, 10).frame(height: 26)
                .background(.primary.opacity(0.055), in: Capsule())
        }.buttonStyle(.plain).help(text)
    }

    private var result: some View {
        VStack(alignment: .leading, spacing: 10) {
            if session.busy {
                HStack { ProgressView().controlSize(.small); Text(session.message) }.frame(height: 26)
            } else {
                Label(session.ready ? "Review actions" : session.error ? "Unable to continue" : "Result",
                      systemImage: session.ready ? "list.number" : session.error ? "exclamationmark.triangle" : "checkmark.circle")
                    .font(.headline).foregroundStyle(session.error ? Color.red : .iris)
                ScrollView {
                    Text(verbatim: session.message).lineSpacing(5).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }.padding(session.busy ? 0 : 14).frame(maxWidth: .infinity, alignment: .leading)
            .background(.primary.opacity(session.busy ? 0 : 0.04), in: RoundedRectangle(cornerRadius: 12))
    }

    private var footer: some View {
        HStack(spacing: 12) {
            Toggle("Verify UI with Mirage", isOn: $session.mirage)
                .toggleStyle(.checkbox).disabled(locked)
                .help("Check the target control’s label on screen before preview and execution. Requires Screen Recording.")
            if !session.ready {
                HoldToTalk(listener: session.listener).disabled(session.busy)
            }
            Spacer()
            if session.ready {
                Button("Discard") { session.clear(); editing = true }.buttonStyle(.plain)
                Button("Run actions") { session.request("execute") }.buttonStyle(ActionStyle())
            } else {
                Button { session.request("preview") } label: {
                    Label("Preview", systemImage: "return")
                }.buttonStyle(ActionStyle()).keyboardShortcut(.defaultAction).disabled(session.busy || empty)
            }
        }.padding(.horizontal, 20).frame(height: 60)
    }
}
