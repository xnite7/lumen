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

/// The preview row.
struct PreviewRow: View {
    let title: String
    let items: [MetaPreview]
    @State private var pick: String?
    @State private var inView = false
    @Environment(\.horizontalSizeClass) private var size

    private var current: MetaPreview? { items.first { $0.id == pick } ?? items.first }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.rowTitle).padding(.horizontal, Theme.pad)
            if let m = current {
                // the screen: a scene from the picked title (its artwork until it starts)
                Color.black
                    .aspectRatio(16 / 9, contentMode: .fit)
                    .overlay { ClipBackdrop(meta: m, active: inView).id(m.id) }
                    .clipped()
                    .overlay(alignment: .bottomTrailing) { ClipSoundButton(always: true).padding(10) }
                    .onScrollVisibilityChange(threshold: 0.7) { inView = $0 }
                NavigationLink(value: m) {
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 8) {
                            Text(m.name).font(.title3.weight(.bold)).lineLimit(1)
                            Image(systemName: "chevron.right").font(.system(size: 14, weight: .bold)).foregroundStyle(Theme.dim)
                        }
                        Text(([m.type == .movie ? "Movie" : "Series", m.year].filter { !$0.isEmpty } + (m.genres ?? []).prefix(2)).joined(separator: "  •  "))
                            .font(.subheadline.weight(.medium)).foregroundStyle(Theme.dim).lineLimit(1)
                    }
                    .padding(.horizontal, Theme.pad)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 10) {
                    ForEach(items) { m in
                        let on = m.id == current?.id
                        let w: CGFloat = size == .regular ? 240 : 176
                        Button {
                            // picked already: on to its page; else it takes the screen
                            if on { Router.shared.home.append(m) } else { withAnimation(.snappy) { pick = m.id } }
                        } label: {
                            ZStack(alignment: .bottom) {
                                Color.clear.frame(width: w, height: w * 9 / 16)
                                    .overlay { Art(url: m.backdropURL, fallback: m.posterURL) }
                                    .clipped()
                                    .footBlur(0.5, darken: 0.4)
                                SmallLogo(meta: m, maxWidth: w * 0.6, maxHeight: 30).padding(.bottom, 8)
                            }
                            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius + 2, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: Theme.posterRadius + 2, style: .continuous).strokeBorder(.white.opacity(on ? 1 : 0), lineWidth: 2.5))
                            .padding(2)
                        }
                        .buttonStyle(PressScale())
                        .contextMenu { TitleMenu(meta: m) }
                        .accessibilityLabel(m.name)
                        .accessibilityAddTraits(on ? .isSelected : [])
                    }
                }
                .padding(.horizontal, Theme.pad - 2)
                .scrollTargetLayout()
            }
            .scrollTargetBehavior(.viewAligned)
            .scrollClipDisabled()
            .sensoryFeedback(.selection, trigger: pick)
        }
        // not every title has a scene to play: start on the first of the leading few that does
        .task(id: items.first?.id) {
            guard pick == nil else { return }
            for m in items.prefix(4) {
                if await Clips.shared.url(for: m) != nil {
                    if pick == nil, m.id != items.first?.id { pick = m.id }
                    return
                }
            }
        }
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
    var width: CGFloat = 103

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
