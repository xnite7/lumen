// The rows on Home with a character of their own: wide cards with the
// title's logo stitched along the foot, rows with a point of view ("I
// Don't Trust That Man"), the series on your list you still haven't
// started (each as its first episode, ready to play), a row picked for
// you, and the two signs between rows for Clips and the scenes game.

import SwiftUI

/// A wide card: the backdrop, with the title's logo along its foot.
struct WideCard: View {
    let meta: MetaPreview
    @State private var detail: MetaDetail?
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.zoomSpace) private var zoom

    /// a series' first episode (what the card is a way into)
    private var first: Episode? {
        guard meta.type == .series, let d = detail, let s = d.seasons.first(where: { $0 > 0 }) else { return nil }
        return d.episodes(s).first
    }
    private var length: String? {
        guard let n = (detail?.runtime ?? "").split(whereSeparator: { !$0.isNumber }).first.flatMap({ Int($0) }), n > 0 else { return nil }
        return n >= 60 ? "\(n / 60)h \(n % 60)m" : "\(n)m"
    }
    private var line: String {
        if let e = first { return "S\(e.season ?? 1):E\(e.episode ?? 1) - \(e.label)" }
        return meta.type == .movie ? (meta.year.isEmpty ? "Movie" : meta.year) : "Series"
    }

    var body: some View {
        let w: CGFloat = size == .regular ? 282 : 220   // (12% smaller than they were)
        let h = (w * 9 / 16).rounded()
        TitleLink(meta) {
            VStack(alignment: .leading, spacing: 0) {
                Color.clear
                    .frame(width: w, height: h)
                    .overlay { if let t = first?.thumbnail.flatMap(URL.init(string:)) { Art(url: t, fallback: meta.backdropURL) } else { CleanArt(meta: meta) } }
                    .clipped()
                    .overlay(alignment: .bottomTrailing) {
                        // (how long, and play: one small glass pill)
                        HStack(spacing: 6) {
                            if let length { Text(length).font(.caption.weight(.semibold)).monospacedDigit() }
                            Image(systemName: "play.fill").font(.system(size: 12, weight: .bold))
                        }
                        .padding(.horizontal, 11).frame(height: 32)
                        .glass(Capsule())
                        .padding(9)
                    }
                    .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                    .zoomSource(meta.id, in: zoom)
                    .contentShape(.contextMenuPreview, RoundedRectangle(cornerRadius: 8, style: .continuous))
                SmallLogo(meta: meta, maxWidth: 110, maxHeight: 30)
                    .frame(maxWidth: w - 44, alignment: .leading)
                    .padding(.top, 7)
                Text(line).font(.caption.weight(.medium)).lineLimit(1).padding(.top, 3)
                Text(((detail?.genres ?? meta.genres) ?? []).prefix(2).joined(separator: " · ").isEmpty ? " " : ((detail?.genres ?? meta.genres) ?? []).prefix(2).joined(separator: " · "))
                    .font(.caption.weight(.medium)).foregroundStyle(Theme.dim).lineLimit(1).padding(.top, 3)
            }
            .frame(width: w, alignment: .leading)
            .contextMenu { TitleMenu(meta: meta) }
        }
        .buttonStyle(PressScale())
        // the "…" beside the logo: the same menu a long press gives
        .overlay(alignment: .topTrailing) {
            Menu { TitleMenu(meta: meta) } label: {
                Image(systemName: "ellipsis").font(.system(size: 16, weight: .semibold)).foregroundStyle(.white)
                    .frame(width: 40, height: 34).contentShape(Rectangle())
            }
            .padding(.top, h + 6)
            .accessibilityLabel("More")
        }
        .task(id: meta.id) { if detail == nil { detail = try? await Cinemeta.shared.meta(meta.type, meta.id) } }
        .accessibilityLabel(meta.name)
    }
}

/// A tall card (1:2), for a row that should stand out: the title's artwork
/// cropped tall, with its logo at the foot.
struct TallCard: View {
    let meta: MetaPreview
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.zoomSpace) private var zoom

    var body: some View {
        let w: CGFloat = size == .regular ? 210 : 162
        TitleLink(meta, wide: true) {
            ZStack(alignment: .bottom) {
                // parallax: the (wide) picture sits wider than the card and pans the other way as the row scrolls,
                // like looking through a window that moves past it
                Color.clear
                    .frame(width: w, height: w * 2)
                    .overlay {
                        CleanArt(meta: meta, px: 1400)
                            .frame(width: w * 1.7, height: w * 2)
                            .visualEffect { c, g in
                                let f = g.frame(in: .scrollView(axis: .horizontal))
                                let span = g.bounds(of: .scrollView(axis: .horizontal))?.width ?? 390
                                let t = max(-1.2, min(1.2, (f.midX - span / 2) / span))   // left … right of the screen
                                return c.offset(x: -t * w * 0.32)
                            }
                    }
                    .clipped()
                LinearGradient(stops: [.init(color: .clear, location: 0.55), .init(color: .black.opacity(0.75), location: 1)], startPoint: .top, endPoint: .bottom)
                SmallLogo(meta: meta, maxWidth: w * 0.78, maxHeight: 64, onArt: true)
                    .padding(.bottom, 16)
            }
            .frame(width: w, height: w * 2)
            .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
            .zoomSource(meta.id, in: zoom)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressScale())
        .contextMenu { TitleMenu(meta: meta) }
        .accessibilityLabel(meta.name)
    }
}

/// A row with a point of view: a name, a symbol, and the titles that fit it
/// (looked up by name in the catalogue the first time, then kept).
struct Themed: Identifiable {
    let title: String
    let symbol: String
    let tint: Color
    let names: [(String, Kind)]
    var id: String { title }

    static let all: [Themed] = [
        Themed(title: "I Don't Trust That Man", symbol: "eye.trianglebadge.exclamationmark.fill", tint: GameTint.red, names: [
            ("You", .series), ("Ozark", .series), ("Power", .series), ("Lucifer", .series), ("Dexter", .series), ("Mindhunter", .series),
            ("Hannibal", .series), ("Fool Me Once", .series), ("The Night Agent", .series), ("Gone Girl", .movie), ("Nightcrawler", .movie),
        ]),
        Themed(title: "One More Episode (It's 3 AM)", symbol: "moon.zzz.fill", tint: GameTint.violet, names: [
            ("Breaking Bad", .series), ("Prison Break", .series), ("Squid Game", .series), ("Severance", .series), ("The Bear", .series),
            ("Money Heist", .series), ("Peaky Blinders", .series), ("The Last of Us", .series), ("Stranger Things", .series), ("Dark", .series),
        ]),
        Themed(title: "Rich People Behaving Badly", symbol: "dollarsign.circle.fill", tint: GameTint.gold, names: [
            ("Succession", .series), ("The White Lotus", .series), ("Big Little Lies", .series), ("Billions", .series), ("Gossip Girl", .series),
            ("Saltburn", .movie), ("The Wolf of Wall Street", .movie), ("Knives Out", .movie), ("The Great Gatsby", .movie), ("Triangle of Sadness", .movie),
        ]),
        Themed(title: "The Plan Was Perfect", symbol: "lock.open.fill", tint: GameTint.flame, names: [
            ("Ocean's Eleven", .movie), ("Heat", .movie), ("Inside Man", .movie), ("The Italian Job", .movie), ("Baby Driver", .movie),
            ("The Town", .movie), ("Now You See Me", .movie), ("Logan Lucky", .movie), ("Lupin", .series), ("Kaleidoscope", .series),
        ]),
        Themed(title: "Small Town, Big Secrets", symbol: "house.lodge.fill", tint: GameTint.green, names: [
            ("Twin Peaks", .series), ("Mare of Easttown", .series), ("Broadchurch", .series), ("Sharp Objects", .series), ("True Detective", .series),
            ("Riverdale", .series), ("Wayward Pines", .series), ("Prisoners", .movie), ("Three Billboards Outside Ebbing, Missouri", .movie), ("Fargo", .series),
        ]),
        Themed(title: "Bring Tissues", symbol: "drop.fill", tint: Color(red: 0.45, green: 0.72, blue: 1), names: [
            ("The Notebook", .movie), ("Me Before You", .movie), ("Marley & Me", .movie), ("The Fault in Our Stars", .movie), ("Coco", .movie),
            ("Up", .movie), ("A Star Is Born", .movie), ("Manchester by the Sea", .movie), ("This Is Us", .series), ("Normal People", .series),
        ]),
        Themed(title: "Turn Your Brain Off", symbol: "bolt.fill", tint: GameTint.flame, names: [
            ("John Wick", .movie), ("Fast Five", .movie), ("Mad Max: Fury Road", .movie), ("Bullet Train", .movie), ("Nobody", .movie),
            ("Bad Boys", .movie), ("The Meg", .movie), ("Top Gun: Maverick", .movie), ("Reacher", .series), ("The Boys", .series),
        ]),
    ]

    /// Three a day (a different three tomorrow).
    static var today: [Themed] {
        let day = Int(Date().timeIntervalSince1970 / 86400)
        return (0..<3).map { all[(day + $0 * 2) % all.count] }
    }

    private static var file: URL { FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("themed-2.json") }

    /// names more than one show has: the one we mean (the anime, not the live-action One Piece or the Dahmer one)
    private static let meant: [String: String] = ["One Piece": "tt0388629", "Monster": "tt0434706"]

    /// The titles of a row (from the kept copy, else looked up now, a few at a time).
    @MainActor func items() async -> [MetaPreview] { await Self.resolve(key: title, names: names) }

    /// Names to titles: each looked up in the catalogue the first time, then kept under `key`.
    @MainActor static func resolve(key: String, names: [(String, Kind)]) async -> [MetaPreview] {
        var kept = (try? JSONDecoder().decode([String: [MetaPreview]].self, from: Data(contentsOf: file))) ?? [:]
        if let have = kept[key], have.count >= 5 { return have }
        var found: [Int: MetaPreview] = [:]
        await withTaskGroup(of: (Int, MetaPreview?).self) { g in
            for (i, n) in names.enumerated() {
                let id = meant[n.0]
                g.addTask {
                    let hits = await Cinemeta.shared.search(n.0).filter { $0.type == n.1 }
                    if let id, let m = hits.first(where: { $0.id == id }) { return (i, m) }
                    let same = hits.first { $0.name.compare(n.0, options: [.caseInsensitive, .diacriticInsensitive]) == .orderedSame }
                    return (i, same ?? hits.first { $0.name.localizedCaseInsensitiveContains(n.0) })
                }
            }
            for await (i, m) in g { if let m { found[i] = m } }
        }
        var seen = Set<String>()
        let out = names.indices.compactMap { found[$0] }.filter { seen.insert($0.id).inserted }
        if out.count >= 5 {
            kept = (try? JSONDecoder().decode([String: [MetaPreview]].self, from: Data(contentsOf: file))) ?? kept
            kept[key] = out
            if let d = try? JSONEncoder().encode(kept) { try? d.write(to: file, options: .atomic) }
        }
        return out
    }
}

/// A series on your list you haven't started, as its first episode: a still
/// from it with Play and its length, then the show's logo, "S1:E1 - name",
/// what kind of show it is, and a menu (the episode, share, the show).
struct FreshStartCard: View {
    let detail: MetaDetail
    let first: Episode
    @Environment(\.horizontalSizeClass) private var size

    private var meta: MetaPreview { detail.preview }
    private var line: String { "S\(first.season ?? 1):E\(first.episode ?? 1) - \(first.label)" }
    /// "53m", from the show's running time
    private var length: String? {
        guard let n = (detail.runtime ?? "").split(whereSeparator: { !$0.isNumber }).first.flatMap({ Int($0) }), n > 0 else { return nil }
        return "\(n)m"
    }
    private var link: URL { URL(string: "\(crewURL)/t/series/\(detail.id)")! }

    var body: some View {
        let w: CGFloat = size == .regular ? 282 : 220   // (12% smaller than they were)
        VStack(alignment: .leading, spacing: 7) {
            Button {
                Task { await Playback.shared.play(detail, episode: first) }
            } label: {
                ZStack(alignment: .bottomTrailing) {
                    Color.clear
                        .frame(width: w, height: w * 9 / 16)
                        .overlay { Art(url: first.thumbnail.flatMap(URL.init(string:)) ?? meta.backdropURL, fallback: meta.backdropURL) }
                        .clipped()
                    HStack(spacing: 6) {
                        if let length { Text(length).font(.caption.weight(.semibold)).monospacedDigit() }
                        Image(systemName: "play.fill").font(.system(size: 12, weight: .bold))
                    }
                    .padding(.horizontal, 11).frame(height: 32)
                    .glass(Capsule())
                    .padding(9)
                }
                .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
            }
            .buttonStyle(PressScale())
            .accessibilityLabel("Play \(detail.name), season 1 episode 1")
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 3) {
                    SmallLogo(meta: meta, maxWidth: 110, maxHeight: 30)
                    Text(line).font(.caption.weight(.medium)).lineLimit(1)
                    if let g = detail.genres?.prefix(2), !g.isEmpty {
                        Text(g.joined(separator: " · ")).font(.caption.weight(.medium)).foregroundStyle(Theme.dim).lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
                Menu {
                    Section("\(detail.name)\n\(line)") {
                        Button {
                            // the title's page, on this episode
                            Router.shared.focus = (detail.id, first.season ?? 1)
                            Router.shared.present(meta)
                        } label: { Label("Episode details", systemImage: "list.bullet.rectangle") }
                        ShareLink(item: link, message: Text(detail.name)) { Label("Share", systemImage: "square.and.arrow.up") }
                        Button { Router.shared.present(meta) } label: { Label("Show info", systemImage: "info.circle") }
                    }
                } label: {
                    Image(systemName: "ellipsis").font(.system(size: 15, weight: .bold)).frame(width: 34, height: 30).contentShape(Rectangle())
                }
                .foregroundStyle(Theme.dim)
                .accessibilityLabel("More about \(detail.name)")
            }
        }
        .frame(width: w, alignment: .leading)
        .foregroundStyle(.white)
    }
}

/// A sign between rows for another part of the app: a moving picture, a few words, a way in.
struct PromoCard: View {
    let video: String
    /// a small label over the title (nil: none)
    let eyebrow: String?
    let title: String
    let words: String
    let button: String
    let symbol: String
    let go: () -> Void
    @State private var playing = false
    @State private var shown = false

    var body: some View {
        Button(action: go) {
            ZStack(alignment: .leading) {
                Color.black
                // the picture lives on the right and melts into the page on every other side
                GeometryReader { g in
                    if let u = Bundle.main.url(forResource: video, withExtension: "mp4") {
                        LoopingVideo(url: u, active: shown, playing: $playing, muted: true, fill: true)
                            .frame(width: g.size.height, height: g.size.height)
                            .frame(maxWidth: .infinity, alignment: .trailing)
                            .opacity(playing ? 1 : 0)
                            .animation(.easeInOut(duration: 0.4), value: playing)
                            .allowsHitTesting(false)
                    }
                }
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0.08), .init(color: .black.opacity(0.5), location: 0.45), .init(color: .black, location: 0.75)], startPoint: .leading, endPoint: .trailing))
                .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.2), .init(color: .black, location: 0.8), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom))
                VStack(alignment: .leading, spacing: 0) {
                    if let eyebrow {
                        Text(eyebrow).font(.caption2.weight(.heavy)).kerning(1).foregroundStyle(.white.opacity(0.6)).padding(.bottom, 8)
                    }
                    Text(title).font(.system(size: 30, weight: .heavy)).lineSpacing(2)
                        // (white into a dusty rose, across the words)
                        .foregroundStyle(LinearGradient(colors: [Color(red: 0.98, green: 0.93, blue: 0.95), Color(red: 0.86, green: 0.62, blue: 0.70)], startPoint: .leading, endPoint: .trailing))
                        .fixedSize(horizontal: false, vertical: true)
                    Text(words).font(.system(size: 15)).lineSpacing(3).foregroundStyle(.white.opacity(0.92))
                        .frame(maxWidth: 190, alignment: .leading)
                        .fixedSize(horizontal: false, vertical: true)
                        .padding(.top, 12)
                    Text(button).font(.system(size: 16, weight: .semibold)).foregroundStyle(.black)
                        .padding(.horizontal, 18).frame(height: 40).background(.white, in: Capsule())
                        .padding(.top, 18)
                }
                .multilineTextAlignment(.leading)
                .padding(.leading, 32)
            }
            // (edge to edge, no card: it's part of the page)
            .frame(maxWidth: .infinity)
            .frame(height: 320)
            .clipped()
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        // (it only plays while it's on screen)
        .onScrollVisibilityChange(threshold: 0.3) { shown = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }
}
