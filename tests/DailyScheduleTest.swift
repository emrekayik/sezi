import Foundation

@main struct DailyScheduleTest {
    static func main() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(secondsFromGMT: 0)!
        let today = Date(timeIntervalSince1970: 0)
        let nine = today.addingTimeInterval(9 * 3600)
        var task = DailySchedule(time: nine, now: today, calendar: calendar)
        task.update(now: nine.addingTimeInterval(-1), calendar: calendar)
        precondition(!task.pending)
        task.update(now: nine.addingTimeInterval(30), calendar: calendar)
        precondition(task.pending)
        task.dismiss()
        let data = try JSONEncoder().encode(task)
        var restored = try JSONDecoder().decode(DailySchedule.self, from: data)
        restored.update(now: nine.addingTimeInterval(60), calendar: calendar)
        precondition(!restored.pending)
        restored.update(now: nine.addingTimeInterval(86400), calendar: calendar)
        precondition(restored.pending)
        restored.update(now: today.addingTimeInterval(172800), calendar: calendar)
        precondition(!restored.pending)
        var late = DailySchedule(time: nine, now: nine.addingTimeInterval(3600), calendar: calendar)
        late.update(now: nine.addingTimeInterval(3600), calendar: calendar)
        precondition(!late.pending)
        print("Daily review checks passed.")
    }
}
