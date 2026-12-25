// Hints: Apple's small tip bubbles, for the things that are there but not
// in plain sight. Each shows a few times at most, and never again once you've
// done the thing (or closed it).

import SwiftUI
import TipKit

struct PullToSearchTip: Tip {
    var title: Text { Text("Pull down to search") }
    var message: Text? { Text("Pull Home down and let go: the search bar opens right where you are.") }
    var image: Image? { Image(systemName: "arrow.down.to.line") }
    var options: [TipOption] { [Tips.MaxDisplayCount(3)] }
}

struct SwipeToUnlinkTip: Tip {
    var title: Text { Text("Swipe right to unlink") }
    var message: Text? { Text("Swipe a linked account to the right to sign out of it or unlink it.") }
    var image: Image? { Image(systemName: "hand.draw") }
    var options: [TipOption] { [Tips.MaxDisplayCount(3)] }
}

struct ListLooksTip: Tip {
    var title: Text { Text("Four ways to look at a list") }
    var message: Text? { Text("Lines, a grid, bubbles you push around, or a deck of cards to flick through.") }
    var image: Image? { Image(systemName: "circle.hexagongrid.fill") }
    var options: [TipOption] { [Tips.MaxDisplayCount(2)] }
}

struct BellTip: Tip {
    var title: Text { Text("Hear when they watch something") }
    var message: Text? { Text("Turn the bell on and couch tells you when they sit down to a film or a show.") }
    var image: Image? { Image(systemName: "bell.badge") }
    var options: [TipOption] { [Tips.MaxDisplayCount(2)] }
}

enum Hints {
    /// once, when the launch is over
    static func start() {
        // (not on the screenshot runs)
        guard Intro.wanted else { return }
        try? Tips.configure([.displayFrequency(.daily), .datastoreLocation(.applicationDefault)])
    }
}
