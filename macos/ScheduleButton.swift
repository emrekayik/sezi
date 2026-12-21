import SwiftUI

struct ScheduleButton: View {
    @ObservedObject var session: Session
    let name: String
    @State private var showing = false
    @State private var time = Date()

    var body: some View {
        let saved = session.schedules[name]
        Button {
            time = saved?.time() ?? Date()
            showing = true
        } label: {
            Image(systemName: saved == nil ? "clock" : "clock.fill")
                .foregroundStyle(saved == nil ? Color.secondary : Color.iris)
                .frame(width: 24, height: 26)
        }
        .help(saved.map { "Daily at " + $0.time().formatted(date: .omitted, time: .shortened) } ?? "Schedule a daily review")
        .accessibilityLabel("Schedule " + name)
        .popover(isPresented: $showing) {
            VStack(alignment: .leading, spacing: 12) {
                Text("Daily review").font(.headline)
                DatePicker("Local time", selection: $time, displayedComponents: .hourAndMinute)
                Text("A menu bar reminder opens this routine for review. Nothing runs automatically.")
                    .lineLimit(nil).fixedSize(horizontal: false, vertical: true).foregroundStyle(.secondary)
                HStack {
                    if saved != nil {
                        Button("Remove", role: .destructive) {
                            session.schedules.removeValue(forKey: name)
                            showing = false
                        }
                    }
                    Spacer()
                    Button("Save") {
                        session.schedules[name] = DailySchedule(time: time)
                        session.checkSchedules()
                        showing = false
                    }.buttonStyle(ActionStyle())
                }
            }.buttonStyle(.automatic).padding(18).frame(width: 290)
        }
    }
}
