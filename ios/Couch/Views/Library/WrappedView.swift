// couch Wrapped (Pro): your year as a story. Tap the right side for the
// next card, the left side to go back. Every number comes from your Simkl
// history (or what couch saw you watch on this device).

import SwiftUI

struct WrappedView: View {
    @State private var page = 0
    @State private var posters: [UIImage] = []
    @Environment(\.dismiss) private var dismiss

    private let year = Calendar.current.component(.year, from: .now)
    private var items: [WatchedTitle] { History.shared.year(year) }
    private var films: [WatchedTitle] { items.filter { $0.type == .movie } }
    private var shows: [WatchedTitle] { items.filter { $0.type == .series } }
    /// a rough count: each film's length; for a show, its episodes watched × an episode's length
    private var hours: Int {
        let mins = items.reduce(0) { n, w in
            n + (w.type == .movie ? (w.minutes ?? 110) : max(1, w.episodes ?? 1) * (w.minutes ?? 45))
        }
        return Int((Double(mins) / 60).rounded())
    }
    private var busiest: (name: String, count: Int)? {
        let cal = Calendar.current
        let by = Dictionary(grouping: items) { cal.component(.month, from: $0.at) }
        guard let top = by.max(by: { $0.value.count < $1.value.count }) else { return nil }
        return (DateFormatter().monthSymbols[top.key - 1], top.value.count)
    }
    /// the show you put the most episodes into
    private var binge: WatchedTitle? { shows.filter { ($0.episodes ?? 0) > 1 }.max { ($0.episodes ?? 0) < ($1.episodes ?? 0) } }

    private struct Card: Identifiable {
        let id = UUID()
        let tint: Color
        let kicker: String
        let big: String
        let line: String
    }
    private var cards: [Card] {
        var c: [Card] = [Card(tint: GameTint.gold, kicker: "Your \(year) on couch", big: "\(items.count)", line: items.count == 1 ? "title watched" : "titles watched")]
        c.append(Card(tint: GameTint.flame, kicker: "That's about", big: "\(hours)", line: "hours on the couch"))
        c.append(Card(tint: GameTint.green, kicker: "You watched", big: "\(films.count) · \(shows.count)", line: "films · shows"))
        if let b = busiest { c.append(Card(tint: GameTint.violet, kicker: "Your busiest month", big: b.name, line: "\(b.count) title\(b.count == 1 ? "" : "s")")) }
        if let b = binge { c.append(Card(tint: GameTint.red, kicker: "Your biggest binge", big: b.name, line: "\(b.episodes ?? 0) episodes")) }
        if let f = items.first { c.append(Card(tint: GameTint.gold, kicker: "It started with", big: f.name, line: f.at.formatted(.dateTime.day().month(.wide)))) }
        return c
    }

    var body: some View {
        let cs = cards
        ZStack {
            Color.black.ignoresSafeArea()
            if items.isEmpty {
                VStack(spacing: 14) {
                    Image(systemName: "sparkles").font(.largeTitle).foregroundStyle(GameTint.gold)
                    Text("Nothing to wrap yet").font(.title3.weight(.bold))
                    Text(Simkl.shared.connected ? "Watch something and come back." : "Link Simkl in Settings to bring in your whole year.")
                        .font(.subheadline).foregroundStyle(Theme.dim).multilineTextAlignment(.center)
                    Button("Close") { dismiss() }.buttonStyle(.bordered).padding(.top, 8)
                }
                .padding(30)
            } else {
                let last = page >= cs.count
                let tint = last ? GameTint.gold : cs[page].tint
                RadialGradient(colors: [tint.opacity(0.45), .black], center: .init(x: 0.5, y: 0.2), startRadius: 0, endRadius: 620)
                    .ignoresSafeArea()
                    .animation(.easeInOut(duration: 0.5), value: page)
                Group {
                    if last { wall } else { slide(cs[page]) }
                }
                .id(page)
                .transition(.opacity.combined(with: .scale(scale: 0.96)))
                // left third goes back, the rest goes on
                HStack(spacing: 0) {
                    Color.clear.contentShape(Rectangle()).onTapGesture { if page > 0 { withAnimation(.snappy) { page -= 1 } } }
                        .frame(maxWidth: .infinity).accessibilityLabel("Previous")
                    Color.clear.contentShape(Rectangle()).onTapGesture { if page < cs.count { withAnimation(.snappy) { page += 1 } } }
                        .frame(maxWidth: .infinity).frame(maxWidth: .infinity).accessibilityLabel("Next")
                }
                .padding(.top, 70)
                .padding(.bottom, last ? 150 : 0)
                VStack {
                    HStack(spacing: 4) {
                        ForEach(0...cs.count, id: \.self) { i in
                            Capsule().fill(i <= page ? Color.white : Color.white.opacity(0.25)).frame(height: 3)
                        }
                    }
                    HStack {
                        Image("Mark").resizable().scaledToFit().frame(width: 34)
                        Text("wrapped").font(.headline)
                        Spacer()
                        Button { dismiss() } label: { Image(systemName: "xmark").font(.headline).frame(width: 36, height: 36).background(.ultraThinMaterial, in: Circle()) }
                            .accessibilityLabel("Close")
                    }
                    .padding(.top, 6)
                    Spacer()
                }
                .padding(.horizontal, 16)
                .padding(.top, 8)
            }
        }
        .foregroundStyle(.white)
        .sensoryFeedback(.selection, trigger: page)
        .task { await loadPosters() }
    }

    private func slide(_ c: Card) -> some View {
        VStack(spacing: 14) {
            Text(c.kicker).font(.title3.weight(.semibold)).foregroundStyle(.white.opacity(0.75))
            Text(c.big).font(.system(size: 92, weight: .black)).foregroundStyle(c.tint)
                .multilineTextAlignment(.center).lineLimit(3).minimumScaleFactor(0.3)
            Text(c.line).font(.title2.weight(.bold))
        }
        .padding(.horizontal, 28)
        .frame(maxWidth: 520)
    }

    /// the last card: the year's posters, and the share button
    private var wall: some View {
        VStack(spacing: 18) {
            Text("Your \(String(year))").font(.title.weight(.heavy))
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 4), spacing: 6) {
                ForEach(Array(posters.prefix(12).enumerated()), id: \.offset) { _, p in
                    Image(uiImage: p).resizable().aspectRatio(2 / 3, contentMode: .fill)
                        .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                }
            }
            .frame(maxWidth: 420)
            Text("\(items.count) titles · ~\(hours) hours").font(.headline).foregroundStyle(.white.opacity(0.8))
            if let img = shareImage {
                ShareLink(item: img, preview: SharePreview("My \(String(year)) on couch", image: img)) {
                    Label("Share your year", systemImage: "square.and.arrow.up")
                }
                .buttonStyle(PillButton())
                .frame(maxWidth: 320)
            }
        }
        .padding(.horizontal, 24)
    }

    private var shareImage: Image? {
        let r = ImageRenderer(content: MonthCard(title: String(year), titles: items.count, films: films.count, shows: shows.count, hours: hours,
                                                 posters: posters, name: Account.shared.discord?.name ?? Account.shared.couch?.name ?? ""))
        r.scale = 1
        return r.uiImage.map { Image(uiImage: $0) }
    }

    private func loadPosters() async {
        var out: [UIImage] = []
        // the latest first: what you'd recognise the year by
        for w in items.reversed().prefix(12) {
            guard let u = MetaPreview(id: w.id, type: w.type, name: w.name).posterURL,
                  let (d, _) = try? await Net.session.data(from: u), let img = UIImage(data: d) else { continue }
            out.append(img)
            posters = out
        }
    }
}
