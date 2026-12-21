// Two more of Home's own things.
//
// The preview row: a big screen at the top playing a scene from whichever
// title is picked, its name and what it is under that, and a row of wide
// cards to pick from (the picked one ringed in white).
//
// Collections: a theme with a page of its own (a picture, a name, a line
// about it, then its rows). They're reached from the pills at the top of
// Home, and from a "Collection" card at the head of a row.

import SwiftUI
import UIKit

/// The preview row.
/// The cards come to rest one whole card at a time (the frame they stop in doesn't move).
private struct CardSnap: ScrollTargetBehavior {
    let step: CGFloat
    let last: Int
    /// the card in the frame when the swipe began: a swipe moves at most one card on from it
    let from: Int
    func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {
        var i = (target.rect.origin.x / step).rounded()
        i = min(max(i, CGFloat(from - 1)), CGFloat(from + 1))
        i = min(max(i, 0), CGFloat(max(last, 0)))
        target.rect.origin.x = i * step
    }
}

struct PreviewRow: View {
    let title: String
    let items: [MetaPreview]
    /// the card in the white frame (the row's scroll position): it's the one on the screen
    @State private var at: String?
    @State private var inView = false
    /// what's under each title's name: "Thriller • 8 Episodes • 16+"
    @State private var facts: [String: String] = [:]
    @State private var sound = ClipSound.shared
    /// the screen and the cards under it are two strips that move as one: whichever you drag leads
    @State private var screen = ScrollPosition()
    @State private var cards = ScrollPosition()
    private enum Lead { case none, screen, cards }
    @State private var lead = Lead.none
    @State private var pageW: CGFloat = Screen.bounds.width
    @Environment(\.horizontalSizeClass) private var size
    private var current: MetaPreview? { items.first { $0.id == at } ?? items.first }
    private var cardW: CGFloat { size == .regular ? 216 : 154 }
    private var cardH: CGFloat { cardW * 9 / 16 }

    private var step: CGFloat { cardW + gap }
    private let gap: CGFloat = 11

    /// slide to a title (both strips)
    private func go(_ m: MetaPreview, animated: Bool = true) {
        guard let i = items.firstIndex(of: m) else { return }
        if animated {
            lead = .cards
            withAnimation(.snappy) { cards.scrollTo(x: CGFloat(i) * step) }
        } else {
            cards.scrollTo(x: CGFloat(i) * step)
            screen.scrollTo(x: CGFloat(i) * pageW)
            at = m.id
        }
    }
    /// the one a strip has come to rest nearest
    private func settle(_ i: Int) {
        let i = min(max(i, 0), items.count - 1)
        if items.indices.contains(i), at != items[i].id { at = items[i].id }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.rowTitle).padding(.horizontal, Theme.row).padding(.bottom, -1)
            if let m = current {
                // the screen: one page a title, a scene playing on the one that's in front (artwork on the rest).
                // it's a strip like any other: slide it and the next title's picture comes in beside this one
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(spacing: 0) {
                        ForEach(items) { p in
                            Color.black
                                .overlay { ClipBackdrop(meta: p, active: inView && p.id == m.id, subs: true) }
                                .clipped()
                                .overlay(alignment: .topLeading) { ServiceBadge(meta: p).padding(10) }
                                .containerRelativeFrame(.horizontal)
                                .contentShape(Rectangle())
                                .onTapGesture { Router.shared.open(p) }
                                .accessibilityLabel("Preview of \(p.name)")
                                .accessibilityAddTraits(.isButton)
                        }
                    }
                    .scrollTargetLayout()
                }
                .scrollTargetBehavior(.paging)
                .scrollPosition($screen)
                .aspectRatio(16 / 9, contentMode: .fit)
                .onScrollPhaseChange { _, now, c in
                    if now == .interacting { lead = .screen } else if now == .idle, lead == .screen {
                        lead = .none
                        // (at rest: the two strips agree exactly)
                        let i = (c.geometry.contentOffset.x / max(1, c.geometry.containerSize.width)).rounded()
                        cards.scrollTo(x: i * step); settle(Int(i))
                    }
                }
                .onScrollGeometryChange(for: CGPoint.self) { CGPoint(x: $0.contentOffset.x, y: $0.containerSize.width) } action: { _, v in
                    if v.y > 0 { pageW = v.y }
                    guard lead == .screen, v.y > 0 else { return }
                    // (the cards keep pace)
                    cards.scrollTo(x: v.x / v.y * step)
                    settle(Int((v.x / v.y).rounded()))
                }
                .overlay(alignment: .bottomTrailing) {
                    // the speaker once a scene is playing; how long is left of it, under that
                    VStack(alignment: .trailing, spacing: 6) {
                        ClipSoundButton(compact: true)
                        if let left = sound.left, sound.live > 0 {
                            Text("\(Int(left) / 60):\(String(format: "%02d", Int(left) % 60))")
                                .font(.caption2.weight(.semibold)).monospacedDigit()
                                .padding(.horizontal, 8).frame(height: 22)
                                .glass(RoundedRectangle(cornerRadius: 8, style: .continuous))
                                .contentTransition(.numericText())
                                .allowsHitTesting(false)
                        }
                    }
                    .padding(10)
                    .animation(.easeOut(duration: 0.25), value: sound.live > 0)
                }
                .onScrollVisibilityChange(threshold: 0.7) { inView = $0 }
                TitleLink(m, wide: true) {
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 7.2) {
                            Text(m.name).font(.system(size: 16, weight: .semibold)).lineLimit(1)
                            Image(systemName: "chevron.right").font(.system(size: 14, weight: .medium)).foregroundStyle(Theme.dim)
                        }
                        Text(facts[m.id] ?? (m.genres?.first ?? (m.type == .movie ? "Movie" : "Series")))
                            .font(.footnote.weight(.semibold)).foregroundStyle(.white.opacity(0.7)).lineLimit(1)
                            .contentTransition(.opacity)
                            .padding(.bottom, 4)
                    }
                    .padding(.horizontal, Theme.row)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padding(.top, 4)
                .task(id: m.id) {
                    // (the next two scenes fetched onto the phone while this one plays)
                    if let i = items.firstIndex(where: { $0.id == m.id }) {
                        let ahead = Array(items.dropFirst(i + 1).prefix(2))
                        Task.detached(priority: .utility) { for n in ahead { await ClipFiles.shared.prefetch(n) } }
                    }
                    await learn(m)
                }
            }
            // the cards slide under a white frame that stays put: whichever is in it is on the screen
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: gap) {
                    ForEach(items) { m in
                        Button {
                            // in the frame already: on to its page; else it slides into the frame
                            if m.id == current?.id { Router.shared.open(m) } else { go(m) }
                        } label: {
                            ZStack(alignment: .bottom) {
                                Color.clear.frame(width: cardW, height: cardH)
                                    .overlay { CleanArt(meta: m) }
                                    .clipped()
                                    .footBlur(0.5, darken: 0.4)
                                SmallLogo(meta: m, maxWidth: cardW * 0.6, maxHeight: 30, onArt: true).padding(.bottom, 8)
                            }
                            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                        }
                        .buttonStyle(PressScale())
                        .contextMenu { TitleMenu(meta: m) }
                        .accessibilityLabel(m.name)
                        .accessibilityAddTraits(m.id == current?.id ? .isSelected : [])
                    }
                }
                // (room after the last card, so it too can slide all the way into the frame)
                .padding(.leading, Theme.row)
                .padding(.trailing, max(Theme.row, pageW - cardW - Theme.row))
            }
            .scrollTargetBehavior(CardSnap(step: step, last: items.count - 1, from: items.firstIndex { $0.id == current?.id } ?? 0))
            .scrollPosition($cards)
            .onScrollPhaseChange { _, now, c in
                if now == .interacting { lead = .cards } else if now == .idle, lead == .cards {
                    lead = .none
                    let i = (c.geometry.contentOffset.x / step).rounded()
                    screen.scrollTo(x: i * pageW); settle(Int(i))
                }
            }
            .onScrollGeometryChange(for: CGFloat.self) { $0.contentOffset.x } action: { _, x in
                guard lead == .cards else { return }
                // (and the screen keeps pace with the cards)
                screen.scrollTo(x: x / step * pageW)
                settle(Int((x / step).rounded()))
            }
            .frame(height: cardH)
            .overlay(alignment: .leading) {
                RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous)
                    .strokeBorder(.white, lineWidth: 2)
                    .frame(width: cardW, height: cardH)
                    .padding(.leading, Theme.row)
                    .allowsHitTesting(false)
            }
            .sensoryFeedback(.selection, trigger: at)
        }
        // not every title has a scene to play: start on the first of the leading few that does
        .task(id: items.first?.id) {
            guard at == nil else { return }
            for m in items.prefix(4) {
                if await Clips.shared.url(for: m) != nil {
                    if at == nil, m.id != items.first?.id { go(m, animated: false) }
                    return
                }
            }
        }
    }

    /// What goes under a title's name: its first genre, how much of it there is
    /// (episodes for one season, seasons for more, a film's length), and how old you should be.
    private func learn(_ m: MetaPreview) async {
        guard facts[m.id] == nil else { return }
        var parts: [String] = []
        let d = try? await Cinemeta.shared.meta(m.type, m.id)
        if let g = (d?.genres ?? m.genres)?.first { parts.append(g) }
        if let d {
            if m.type == .series {
                let seasons = d.seasons.filter { $0 > 0 }
                if seasons.count > 1 {
                    parts.append("\(seasons.count) Seasons")
                } else if let s = seasons.first {
                    let n = d.episodes(s).count
                    if n > 0 { parts.append(n == 1 ? "1 Episode" : "\(n) Episodes") }
                }
            } else if let n = (d.runtime ?? "").split(whereSeparator: { !$0.isNumber }).first.flatMap({ Int($0) }), n > 0 {
                parts.append(n >= 60 ? "\(n / 60)h \(n % 60)m" : "\(n)m")
            }
        }
        if let age = (await TitleExtras.shared.get(m))?.age { parts.append(age) }
        if !parts.isEmpty { withAnimation(.easeOut(duration: 0.2)) { facts[m.id] = parts.joined(separator: "  •  ") } }
    }
}

/// A collection: a theme with a page of its own.
struct Collection: Identifiable {
    let key: String
    let name: String
    let chip: String
    let words: String
    /// the picture at the top of its page (in the app)
    let art: String
    let rows: [(String, [(String, Kind)])]
    /// when it's in season (nil: always)
    var months: Set<Int>? = nil
    var id: String { key }

    static let all: [Collection] = [
        Collection(key: "holiday", name: "Holiday Season", chip: "Holidays", words: "Snow, lights and the films that come back every year. Cosy ones, funny ones, and a few for when the family finally goes to bed.",
                   art: "CollectionHoliday", rows: [
            ("Iconic Holiday Classics", [("Home Alone", .movie), ("Home Alone 2: Lost in New York", .movie), ("Elf", .movie), ("How the Grinch Stole Christmas", .movie), ("The Polar Express", .movie),
                                         ("Love Actually", .movie), ("The Nightmare Before Christmas", .movie), ("Die Hard", .movie), ("A Christmas Carol", .movie), ("Miracle on 34th Street", .movie)]),
            ("For the Whole Family", [("Klaus", .movie), ("Arthur Christmas", .movie), ("The Christmas Chronicles", .movie), ("The Grinch", .movie), ("Rise of the Guardians", .movie),
                                      ("Frozen", .movie), ("The Santa Clause", .movie), ("Jingle Jangle: A Christmas Journey", .movie), ("Noelle", .movie)]),
            ("Cosy Holiday Romance", [("The Holiday", .movie), ("Last Christmas", .movie), ("Love Hard", .movie), ("Holidate", .movie), ("Single All the Way", .movie),
                                      ("The Princess Switch", .movie), ("A Castle for Christmas", .movie), ("Falling for Christmas", .movie), ("While You Were Sleeping", .movie)]),
            ("Not Exactly Wholesome", [("Violent Night", .movie), ("Bad Santa", .movie), ("Gremlins", .movie), ("Krampus", .movie), ("The Night Before", .movie),
                                       ("Black Christmas", .movie), ("Kiss Kiss Bang Bang", .movie), ("Lethal Weapon", .movie)]),
        ], months: [11, 12, 1]),
        Collection(key: "anime", name: "Home of Anime", chip: "Anime", words: "The ones everybody means when they say you have to watch it, the films that leave a mark, and the ones that go somewhere dark.",
                   art: "CollectionAnime", rows: [
            ("Start Here", [("Attack on Titan", .series), ("Death Note", .series), ("Fullmetal Alchemist: Brotherhood", .series), ("Hunter x Hunter", .series), ("Demon Slayer: Kimetsu no Yaiba", .series),
                            ("Jujutsu Kaisen", .series), ("One Punch Man", .series), ("Naruto", .series), ("One Piece", .series), ("Vinland Saga", .series)]),
            ("Films That Leave a Mark", [("Spirited Away", .movie), ("Your Name.", .movie), ("Princess Mononoke", .movie), ("A Silent Voice", .movie), ("Akira", .movie),
                                         ("Howl's Moving Castle", .movie), ("Suzume", .movie), ("Perfect Blue", .movie), ("Weathering with You", .movie), ("Grave of the Fireflies", .movie)]),
            ("Dark and Twisted", [("Monster", .series), ("Tokyo Ghoul", .series), ("Parasyte: The Maxim", .series), ("Chainsaw Man", .series), ("Berserk", .series),
                                  ("Psycho-Pass", .series), ("Made in Abyss", .series), ("Erased", .series), ("Paranoia Agent", .series)]),
            ("Easy Watching", [("Spy x Family", .series), ("Haikyu!!", .series), ("Frieren: Beyond Journey's End", .series), ("My Hero Academia", .series), ("Mob Psycho 100", .series),
                               ("Kaguya-sama: Love Is War", .series), ("Dr. Stone", .series), ("Blue Lock", .series)]),
        ]),
    ]

    /// the ones to offer right now (a seasonal one only in its season)
    static var current: [Collection] {
        let m = Calendar.current.component(.month, from: .now)
        return all.filter { $0.months?.contains(m) ?? true }
    }
}

/// The card that leads a row into its collection.
struct CollectionCard: View {
    let collection: Collection
    var width: CGFloat = 107

    var body: some View {
        NavigationLink(value: Page.collection(collection.key)) {
            ZStack(alignment: .bottom) {
                Image(collection.art).resizable().scaledToFill()
                    .frame(width: width, height: width * 1.5)
                    .clipped()
                LinearGradient(colors: [.clear, .black.opacity(0.75)], startPoint: .center, endPoint: .bottom)
                VStack(spacing: 2) {
                    Text(collection.name.uppercased()).font(.system(size: 13, weight: .black).width(.condensed)).multilineTextAlignment(.center).lineLimit(2)
                    Text("Collection").font(.caption.weight(.semibold))
                }
                .padding(.horizontal, 6).padding(.bottom, 10)
            }
            .frame(width: width, height: width * 1.5)
            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous).strokeBorder(.white.opacity(0.25), lineWidth: 1))
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .accessibilityLabel("\(collection.name), a collection")
    }
}

/// A collection's page: its picture, its name, a line about it, then its rows.
struct CollectionView: View {
    let key: String
    @State private var rows: [(String, [MetaPreview])] = []
    @State private var loading = true

    private var c: Collection? { Collection.all.first { $0.key == key } }

    var body: some View {
        ScrollView {
            if let c {
                VStack(alignment: .leading, spacing: 24) {
                    VStack(spacing: 12) {
                        Color.clear.aspectRatio(16 / 9, contentMode: .fit)
                            .overlay { Image(c.art).resizable().scaledToFill() }
                            .clipped()
                            .padding(.horizontal, Theme.pad)
                        Text(c.name.uppercased())
                            .font(.system(size: 34, weight: .medium, design: .serif))
                            .multilineTextAlignment(.center)
                            .lineSpacing(-4)
                        Text(c.words).font(.subheadline).foregroundStyle(.white.opacity(0.85)).multilineTextAlignment(.center)
                            .padding(.horizontal, 28)
                    }
                    .frame(maxWidth: .infinity)
                    ForEach(rows, id: \.0) { r in
                        Shelf(title: r.0) { ForEach(r.1) { PosterCard(meta: $0, width: 116) } }
                    }
                    if loading { CouchLoader().frame(maxWidth: .infinity).padding(.top, 20) }
                }
                .padding(.bottom, 30)
            }
        }
        .background(Theme.bg)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        .task {
            guard let c, rows.isEmpty else { return }
            for r in c.rows {
                let items = await Themed.resolve(key: "\(c.key)|\(r.0)", names: r.1)
                if items.count >= 4 { rows.append((r.0, items)) }
            }
            loading = false
        }
    }
}
