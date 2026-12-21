import SwiftUI

struct VoiceSettings: View {
    @ObservedObject var session: Session
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Toggle("Spoken feedback", isOn: Binding(get: { session.spokenFeedback },
                                                    set: { _ in session.changeSpeech() }))
                .toggleStyle(.switch)
            Text("Hear English status updates without sharing command text, notes, field values or results aloud.")
                .foregroundStyle(.secondary)
            Divider()
            Picker("Announcements", selection: $session.feedbackStyle) {
                ForEach(FeedbackStyle.allCases, id: \.self) { Text($0.rawValue).tag($0) }
            }.pickerStyle(.segmented)
            HStack {
                Image(systemName: "tortoise")
                Slider(value: $session.speechRate, in: 0.7...1.3, step: 0.1)
                    .accessibilityLabel("Speech rate")
                Image(systemName: "hare")
                Text(session.speechRate, format: .percent.precision(.fractionLength(0)))
                    .monospacedDigit().frame(width: 48)
            }
            HStack {
                Button("Test voice") { session.announce("Sezi is ready. This is your current speech rate.") }
                    .disabled(!session.spokenFeedback)
                Button("Reset speed") { session.speechRate = 1 }
            }
            Spacer(minLength: 0)
        }
    }
}
