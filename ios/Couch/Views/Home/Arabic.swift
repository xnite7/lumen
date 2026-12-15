// Arabic on Home: one row called "Arabic" whose posters are collections
// (Egyptian, Khaleeji, Syrian & Lebanese, Maghreb, comedy, new), each
// opening a page of its rows. The collections you watch come first, and the
// more Arabic you watch, the more of it shows up on Home as rows of its own.

import SwiftUI

@MainActor @Observable
final class ArabicStore {
    static let shared = ArabicStore()
    struct Row: Decodable, Hashable { let title: String; let items: [MetaPreview] }
    struct Coll: Decodable, Identifiable, Hashable {
        let key: String
        let name: String
        let flavour: String
        let blurb: String?
        let poster: String?
        let background: String?
        let rows: [Row]
        var id: String { key }
    }
    private(set) var all: [Coll] = []
    private var loading = false

    /// The server builds these a bit at a time: ask again while it's filling.
    private var at = Date.distantPast
    func load() async {
        // (once in a while is plenty: they change once a day)
        guard !loading, all.isEmpty || Date().timeIntervalSince(at) > 1800 else { return }
        at = Date()
        loading = true
        defer { loading = false }
        struct R: Decodable { let collections: [Coll]; let filling: Bool? }
        for attempt in 0..<6 {
            guard let r = try? await Net.json(URL(string: crewURL + "/arabic")!, as: R.self, fresh: attempt > 0) else { return }
            if r.collections.count >= all.count { all = r.collections }
            for c in r.collections { for row in c.rows { Regional.note(row.items, as: c.flavour) } }
            guard r.filling == true else { return }
            try? await Task.sleep(for: .seconds(4))
        }
    }

    /// the collections, the ones you watch first (the rest in today's order)
    var ordered: [Coll] {
        let t = Regional.taste()
        var rng = Daily(seed: "arabic")
        return all.shuffled(using: &rng).enumerated()
            .sorted { (t[$0.element.flavour] ?? 0, -$0.offset) > (t[$1.element.flavour] ?? 0, -$1.offset) }
            .map(\.element)
    }

    /// How many Arabic titles you've watched (all kinds).
    var watched: Int { Regional.taste()["all"] ?? 0 }

    /// Extra rows for Home: none until you've watched one; then one, then up to three,
    /// from the collections you watch (one you haven't tried in there too).
    var extraRows: [(title: String, items: [MetaPreview])] {
        let n = watched
        guard n > 0 else { return [] }
        let room = n >= 3 ? 3 : 1
        let t = Regional.taste()
        var out: [(title: String, items: [MetaPreview])] = []
        let mine = ordered.filter { (t[$0.flavour] ?? 0) > 0 }
        let other = ordered.filter { (t[$0.flavour] ?? 0) == 0 }
        var rng = Daily(seed: "arabic-rows")
        for c in mine + other.prefix(1) {
            guard out.count < room, let r = c.rows.randomElement(using: &rng) else { continue }
            out.append((r.title, r.items))
        }
        return out
    }
}

/// A collection as a poster: its picture, its name, "Collection".
struct ArabicCard: View {
    let c: ArabicStore.Coll
    var width: CGFloat = 103

    var body: some View {
        NavigationLink(value: Page.arabic(c.key)) {
            ZStack(alignment: .bottom) {
                Art(url: c.poster.flatMap(URL.init(string:)))
                    .frame(width: width, height: width * 1.38)
                    .clipped()
                LinearGradient(colors: [.clear, .black.opacity(0.8)], startPoint: .center, endPoint: .bottom)
                VStack(spacing: 2) {
                    Text(c.name.uppercased()).font(.system(size: 13, weight: .black).width(.condensed)).multilineTextAlignment(.center).lineLimit(2)
                    Text("Collection").font(.caption.weight(.semibold))
                }
                .padding(.horizontal, 6).padding(.bottom, 10)
            }
            .frame(width: width, height: width * 1.38)
            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous).strokeBorder(.white.opacity(0.25), lineWidth: 1))
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .accessibilityLabel("\(c.name), a collection")
    }
}

/// A collection's page: its picture, name, a line about it, then its rows.
struct ArabicCollectionView: View {
    let key: String
    @State private var store = ArabicStore.shared
    private var c: ArabicStore.Coll? { store.all.first { $0.key == key } }

    var body: some View {
        ScrollView {
            if let c {
                VStack(alignment: .leading, spacing: 24) {
                    VStack(spacing: 12) {
                        Color.clear.aspectRatio(16 / 9, contentMode: .fit)
                            .overlay { Art(url: (c.background ?? c.poster).flatMap(URL.init(string:)), px: 1400) }
                            .clipped()
                            .overlay(Grain())
                            .padding(.horizontal, Theme.pad)
                        Text(c.name.uppercased())
                            .font(.system(size: 34, weight: .medium, design: .serif))
                            .multilineTextAlignment(.center)
                        if let b = c.blurb {
                            Text(b).font(.subheadline).foregroundStyle(.white.opacity(0.85)).multilineTextAlignment(.center).padding(.horizontal, 28)
                        }
                    }
                    .frame(maxWidth: .infinity)
                    ForEach(c.rows, id: \.title) { r in
                        Shelf(title: r.title) { ForEach(r.items) { PosterCard(meta: $0, width: 116) } }
                    }
                }
                .padding(.bottom, 30)
            } else {
                CouchLoader().frame(maxWidth: .infinity).padding(.top, 80)
            }
        }
        .background(Theme.bg)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        .task { if store.all.isEmpty { await store.load() } }
    }
}
