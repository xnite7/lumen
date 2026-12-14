// The first-run tour: six quick cards on how couch works, once, right after
// signing in (Settings → Show the tour again brings it back).

import SwiftUI
import TipKit

struct TourPage: View {
    var done: () -> Void
    @State private var page = 0

    private struct Card: Identifiable { let id: Int; let symbol: String; let title: String; let text: String }
    private let cards: [Card] = [
        .init(id: 0, symbol: "sofa.fill", title: "Welcome to couch", text: "Everything you watch, in one place. Here's the 30-second version."),
        .init(id: 1, symbol: "hand.tap.fill", title: "Tap a poster", text: "It opens the title: the story, the cast, the episodes, and similar things to watch."),
        .init(id: 2, symbol: "play.circle.fill", title: "Tap Play, it just plays", text: "couch picks the best version for you. Hold Play to choose the quality or the language yourself."),
        .init(id: 3, symbol: "hand.draw.fill", title: "Swipe right to go back", text: "Anywhere on a page, not just from the edge. Like Snapchat."),
        .init(id: 4, symbol: "bookmark.fill", title: "Save it for later", text: "The bookmark puts a title on My List. Hold it to sort things into your own lists."),
        .init(id: 5, symbol: "person.2.fill", title: "Watch together", text: "Add friends on My couch, see what they're watching, and join them in sync. There's a daily scene-guessing game there too."),
    ]

    var body: some View {
        ZStack {
            Theme.bg.ignoresSafeArea()
            RadialGradient(colors: [GameTint.gold.opacity(0.16), .clear], center: .init(x: 0.5, y: 0.2), startRadius: 0, endRadius: 460).ignoresSafeArea()
            VStack(spacing: 0) {
                HStack {
                    Spacer()
                    Button("Skip") { done() }.font(.subheadline.weight(.semibold)).foregroundStyle(Theme.dim).padding()
                }
                TabView(selection: $page) {
                    ForEach(cards) { c in
                        VStack(spacing: 22) {
                            Spacer()
                            Image(systemName: c.symbol)
                                .font(.system(size: 64, weight: .semibold))
                                .foregroundStyle(.white)
                                .symbolEffect(.bounce, value: page == c.id)
                                .frame(width: 140, height: 140)
                                .background(Color.white.opacity(0.07), in: RoundedRectangle(cornerRadius: 36, style: .continuous))
                            Text(c.title).font(.system(size: 28, weight: .heavy)).multilineTextAlignment(.center)
                            Text(c.text).font(.body).foregroundStyle(Theme.dim).multilineTextAlignment(.center).frame(maxWidth: 320)
                            Spacer()
                            Spacer()
                        }
                        .padding(.horizontal, 28)
                        .tag(c.id)
                    }
                }
                .tabViewStyle(.page(indexDisplayMode: .always))
                Button {
                    if page < cards.count - 1 { withAnimation(.snappy) { page += 1 } } else { done() }
                } label: {
                    Text(page < cards.count - 1 ? "Next" : "Start watching")
                        .font(.headline).frame(maxWidth: .infinity).frame(height: 54)
                        .background(.white, in: Capsule()).foregroundStyle(.black)
                }
                .buttonStyle(PressScale())
                .padding(.horizontal, 24).padding(.bottom, 20)
                .sensoryFeedback(.selection, trigger: page)
            }
        }
        .foregroundStyle(.white)
    }
}

/// Holding Play is easy to miss: a bubble says so, the first few times.
struct HoldPlayTip: Tip {
    var title: Text { Text("Hold Play for more") }
    var message: Text? { Text("Choose the quality or the language yourself. A tap always plays the best one.") }
    var image: Image? { Image(systemName: "hand.tap") }
    var options: [TipOption] { [Tips.MaxDisplayCount(3)] }
}
