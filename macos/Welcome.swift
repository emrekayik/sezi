import SwiftUI

struct WelcomeView: View {
    @ObservedObject var session: Session
    @State private var step = 0

    var body: some View {
        VStack(spacing: 0) {
            if step == 0 {
                VStack(alignment: .leading, spacing: 22) {
                    Text("Welcome to Sezi").font(.largeTitle.bold())
                    tip("command", "Start in any app", session.shortcutChoice == .off
                        ? "Choose Open Sezi from the waveform menu."
                        : "Press " + session.shortcutChoice.label + " or use the waveform menu.")
                    tip("lock.shield", "Choose what to share",
                        "Commands are processed on your Mac. You can try a text preview without granting any permissions.")
                    tip("list.number", "Review before running",
                        "Type a request in English, choose Preview, then check each step. Only Run actions applies the plan.")
                }.padding(28)
            } else if step == 1 {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Choose local models").font(.title2.bold())
                    ModelsView(store: session.models)
                }.padding(20)
            } else {
                PermissionsView().padding(20)
            }
            Spacer(minLength: 0)
            Divider()
            HStack {
                Button("Skip setup") { finish(false) }.buttonStyle(.plain)
                Spacer()
                if step > 0 { Button("Back") { step -= 1 } }
                Button(["Choose models", "Review permissions", "Try a command"][step]) {
                    if step < 2 { step += 1 } else { finish(true) }
                }.buttonStyle(ActionStyle())
            }.padding(18)
        }
    }

    private func tip(_ icon: String, _ title: String, _ detail: String) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Image(systemName: icon).font(.title2).foregroundStyle(Color.iris).frame(width: 28)
            VStack(alignment: .leading, spacing: 5) {
                Text(title).font(.headline)
                Text(detail).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private func finish(_ sample: Bool) {
        UserDefaults.standard.set(true, forKey: "sezi.finishedWelcome")
        session.mode = "command"
        if sample { session.text = "Open Safari and set the volume to 40 percent" }
    }
}
