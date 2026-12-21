import Sparkle
import SwiftUI

final class Updates: ObservableObject {
    private var controller: SPUStandardUpdaterController?
    @Published private(set) var failure = ""
    private var updater: SPUUpdater? { controller?.updater }

    func start(in menu: NSMenu) {
        let service = SPUStandardUpdaterController(startingUpdater: false, updaterDelegate: nil, userDriverDelegate: nil)
        do {
            try service.updater.start()
            controller = service
            let item = menu.addItem(withTitle: "Check for Updates…",
                                    action: #selector(SPUStandardUpdaterController.checkForUpdates(_:)), keyEquivalent: "")
            item.target = service
        } catch { failure = error.localizedDescription }
    }

    var available: Bool { controller != nil }
    var automatic: Bool {
        get { updater?.automaticallyChecksForUpdates ?? false }
        set {
            objectWillChange.send()
            if !newValue { updater?.automaticallyDownloadsUpdates = false }
            updater?.automaticallyChecksForUpdates = newValue
        }
    }
    var install: Bool {
        get { updater?.automaticallyDownloadsUpdates ?? false }
        set {
            objectWillChange.send()
            updater?.automaticallyDownloadsUpdates = newValue
        }
    }
}

struct UpdatePreferences: View {
    @ObservedObject var updates: Updates
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Toggle("Check GitHub for updates daily", isOn: $updates.automatic)
                .disabled(!updates.available)
            if updates.automatic {
                Toggle("Download and install updates automatically", isOn: $updates.install)
            }
            if !updates.failure.isEmpty {
                Text(updates.failure).foregroundStyle(.red).font(.callout)
            }
        }
    }
}
