import Foundation

struct DailySchedule: Codable, Equatable {
    let minute: Int
    private var lastDay: Date?
    private(set) var pending = false

    init(time: Date, now: Date = Date(), calendar: Calendar = .current) {
        minute = Self.minutes(time, calendar)
        if minute < Self.minutes(now, calendar) { lastDay = now }
    }

    private static func minutes(_ date: Date, _ calendar: Calendar) -> Int {
        calendar.component(.hour, from: date) * 60 + calendar.component(.minute, from: date)
    }

    func time(on date: Date = Date(), calendar: Calendar = .current) -> Date {
        calendar.date(bySettingHour: minute / 60, minute: minute % 60, second: 0, of: date) ?? date
    }

    // Queue at most one review per local day. A missed minute while asleep is fine.
    mutating func update(now: Date, calendar: Calendar = .current) {
        if let lastDay, calendar.isDate(lastDay, inSameDayAs: now) { return }
        pending = Self.minutes(now, calendar) >= minute
        if pending { lastDay = now }
    }

    mutating func dismiss() { pending = false }
}
