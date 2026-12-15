// The pieces of the home screen: rows of posters, wide Continue Watching
// cards and the Top 10 with big numbers.

import SwiftUI
import UIKit

/// A titled horizontal row.
struct Shelf<Content: View>: View {
    let title: String
    var subtitle: String? = nil
    /// an SF Symbol before the name, for the rows that have a character of their own
    var symbol: String? = nil
    var tint: Color = .white
    /// the row stops on a card's edge (off for the tall ones: they glide)
    var snap = false
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            if !title.isEmpty {
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    // (always white, whatever tint was asked for)
                    if let symbol { Image(systemName: symbol).font(.system(size: 15, weight: .semibold)).foregroundStyle(.white) }
                    Text(title).font(.rowTitle).tracking(0.35)
                        .multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                    if let subtitle { Text(subtitle).font(.meta).foregroundStyle(Theme.faint) }
                }
                .padding(.horizontal, Theme.row)
            }
            // (rows don't clip: a lifted poster can rise out of its row)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 8) { content }
                    .padding(.horizontal, Theme.row)
                    .scrollTargetLayout()
            }
            .modifier(Glide(snap: snap))
            .scrollClipDisabled()
        }
    }
}

/// Stops on a card's edge, or wherever it comes to rest.
private struct Glide: ViewModifier {
    let snap: Bool
    func body(content: Content) -> some View {
        if snap { content.scrollTargetBehavior(.viewAligned) } else { content }
    }
}

/// A 2:3 poster that opens the title.
struct PosterCard: View {
    let meta: MetaPreview
    /// (2:3, the picture centred and cropped to fit)
    var width: CGFloat = 107
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.zoomSpace) private var zoom

    var body: some View {
        TitleLink(meta) {
            // parallax: the picture is a touch bigger than its frame and drifts the other way as the row scrolls
            Art(url: meta.posterURL)
                .frame(width: w * 1.16, height: w * 1.5 * 1.16)
                .visualEffect { c, g in
                    let f = g.frame(in: .scrollView(axis: .horizontal))
                    let span = g.bounds(of: .scrollView(axis: .horizontal))?.width ?? 390
                    let t = max(-1, min(1, (f.midX - span / 2) / span))   // -1 left … 1 right
                    return c.offset(x: -t * w * 0.09)
                }
                .frame(width: w, height: w * 1.5)
                .clipped()
                .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                .zoomSource(meta.id, in: zoom)
                .contentShape(.contextMenuPreview, RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                .contextMenu { TitleMenu(meta: meta) } preview: { ScenePeek(meta: meta) }
        }
        .buttonStyle(PressScale())
        .accessibilityLabel(meta.name)
    }
    private var w: CGFloat { size == .regular ? width * 1.35 : width }
}

/// Long-press actions on any title.
struct TitleMenu: View {
    let meta: MetaPreview
    @State private var lib = Library.shared
    @State private var account = Account.shared

    var body: some View {
        Button {
            Task { if let m = try? await Cinemeta.shared.meta(meta.type, meta.id) { await Playback.shared.play(m) } }
        } label: { Label(lib.resume(meta.id) != nil ? "Resume" : "Play", systemImage: "play.fill") }
        Menu {
            Button {
                let was = lib.inList(meta.id)
                lib.toggleList(meta)
                HUD.show(was ? "bookmark.slash" : "bookmark.fill", was ? "Removed from My List" : "Saved to My List")
            } label: {
                Label("My List", systemImage: lib.inList(meta.id) ? "checkmark" : "plus")
            }
            Divider()
            ForEach(lib.lists) { l in
                Button {
                    let was = lib.isIn(l, meta.id)
                    lib.toggle(meta, in: l)
                    HUD.show(was ? "minus.circle" : "text.badge.checkmark", was ? "Removed \(meta.name) from \(l.name)" : "Added \(meta.name) to \(l.name)")
                } label: {
                    Label(l.name, systemImage: lib.isIn(l, meta.id) ? "checkmark" : "plus")
                }
            }
            Button { Router.shared.newListFor = meta } label: { Label("New list…", systemImage: "plus") }
        } label: { Label("Add to a list", systemImage: lib.inList(meta.id) ? "bookmark.fill" : "bookmark") }
        if let p = lib.resume(meta.id), !p.finished, p.fraction > 0.01 {
            Button {
                lib.finish(meta.id)
                HUD.show("checkmark.circle.fill", p.season != nil ? "Episode marked finished" : "\(meta.name) marked finished")
            } label: { Label("Mark as finished", systemImage: "checkmark.circle") }
        }
        if meta.type == .movie {
            Button {
                let was = lib.isWatched(meta.id)
                lib.setWatched(meta, !was)
                HUD.show(was ? "eye.slash" : "eye", was ? "\(meta.name) marked unwatched" : "\(meta.name) marked watched")
            } label: {
                lib.isWatched(meta.id) ? Label("Mark as unwatched", systemImage: "eye.slash") : Label("Mark as watched", systemImage: "eye")
            }
        }
        if account.isPerson, meta.id.hasPrefix("tt"), lib.hasSeen(meta) {
            Menu {
                ForEach((1...5).reversed(), id: \.self) { n in
                    Button(String(repeating: "★", count: n)) {
                        Task {
                            let r = Reviews(meta)
                            await r.load()
                            let e = await r.post(rating: n * 2, text: r.mine?.text ?? "")
                            HUD.show(e == nil ? "star.fill" : "exclamationmark.triangle", e ?? "Rated \(meta.name) \(String(repeating: "★", count: n))")
                        }
                    }
                }
            } label: { Label("Rate", systemImage: "star") }
        }
        if account.crew {
            Button { Router.shared.party = meta } label: { Label("Throw a watch party", systemImage: "party.popper") }
        }
        ShareLink(item: URL(string: "\(crewURL)/t/\(meta.type.rawValue)/\(meta.id)")!) { Label("Share", systemImage: "square.and.arrow.up") }
        if lib.resume(meta.id) != nil {
            Button(role: .destructive) { lib.forget(meta.id); HUD.show("xmark.circle", "Removed \(meta.name) from Continue Watching") } label: { Label("Remove from Continue Watching", systemImage: "xmark") }
        }
    }
}

/// Wide card: tap the picture for the title's page, tap the play button to carry on right away.
/// The progress line sits under the picture, three quarters of its width.
struct ContinueCard: View {
    let p: Progress
    @State private var art: URL?
    @Environment(\.horizontalSizeClass) private var size
    @Environment(\.zoomSpace) private var zoom

    var body: some View {
        let w: CGFloat = size == .regular ? 282 : 220   // (12% smaller than they were)
        VStack(alignment: .leading, spacing: 6) {
            ZStack(alignment: .bottomTrailing) {
                TitleLink(p.meta) {
                    ZStack(alignment: .bottomLeading) {
                        Color.clear
                            .frame(width: w, height: w * 9 / 16)
                            .overlay { if let art { Art(url: art) } else { CleanArt(meta: p.meta) } }
                            .clipped()
                            // (a soft blur at the foot, not a dark band)
                            .footBlur(0.42, darken: 0.3)
                        // the title's own logo, bottom left (its name when it has none)
                        SmallLogo(meta: p.meta)
                            .padding(.leading, 10).padding(.bottom, 11).padding(.trailing, 52)
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomLeading)
                    }
                    .frame(width: w, height: w * 9 / 16)
                    .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                    .zoomSource(p.meta.id, in: zoom)
                }
                .buttonStyle(PressScale())
                // play: straight back in, where you stopped
                Button {
                    Task {
                        if let m = try? await Cinemeta.shared.meta(p.meta.type, p.meta.id) {
                            await Playback.shared.play(m, episode: m.videos?.first { $0.id == p.videoId })
                        }
                    }
                } label: {
                    Image(systemName: "play.fill")
                        .font(.system(size: 13, weight: .bold))
                        .frame(width: 34, height: 34)
                        .glass(Circle())
                        .padding(10)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressScale())
                .foregroundStyle(.white)
                .accessibilityLabel("Play \(p.meta.name)")
            }
            ProgressBar(value: p.fraction)
                .frame(width: w * 0.75, height: 3)
                .clipShape(Capsule())
                .frame(width: w)
            Text(p.season != nil ? "\(p.subtitle) · \(p.left)" : p.left)
                .font(.caption).foregroundStyle(Theme.dim).lineLimit(1)
                .frame(width: w, alignment: .leading)
        }
        .frame(width: w, alignment: .leading)
        .task(id: p.meta.id) {
            if let u = p.meta.backdropURL, await blankPicture(u) { art = p.meta.posterURL }
        }
        .contextMenu {
            Button { Router.shared.present(p.meta) } label: { Label("Details", systemImage: "info.circle") }
            TitleMenu(meta: p.meta)
        }
    }
}

struct ProgressBar: View {
    let value: Double
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Rectangle().fill(.white.opacity(0.25))
                Rectangle().fill(.white).frame(width: g.size.width * min(1, max(0, value)))
            }
        }
    }
}

/// Top 10: the rank as a big outlined number behind the poster.
struct RankCard: View {
    let rank: Int
    let meta: MetaPreview
    @Environment(\.zoomSpace) private var zoom

    var body: some View {
        TitleLink(meta) {
            // the place as a tall outlined numeral, the poster standing a little over its right side
            HStack(alignment: .bottom, spacing: rank >= 10 ? -36 : -24) {
                OutlineNumber(n: rank)
                    .fixedSize()
                    .offset(y: 30)
                Art(url: meta.posterURL)
                    .frame(width: 108, height: 162)
                    .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                    .zoomSource(meta.id, in: zoom)
            }
            .frame(height: 162, alignment: .bottom)
        }
        .buttonStyle(PressScale())
        .contextMenu { TitleMenu(meta: meta) }
        .accessibilityLabel("Number \(rank): \(meta.name)")
    }
}

/// A numeral drawn as an outline only (SwiftUI's Text can't stroke).
private struct OutlineNumber: UIViewRepresentable {
    let n: Int
    func makeUIView(context: Context) -> UILabel {
        let l = UILabel()
        l.setContentHuggingPriority(.required, for: .horizontal)
        l.setContentHuggingPriority(.required, for: .vertical)
        return l
    }
    func updateUIView(_ l: UILabel, context: Context) {
        l.attributedText = NSAttributedString(string: "\(n)", attributes: [
            .font: UIFont.systemFont(ofSize: 148, weight: .bold, width: .standard),
            .strokeColor: UIColor(white: 0.92, alpha: 1),
            .strokeWidth: 0.8,
            .kern: n >= 10 ? -12 : 0,
        ])
    }
}

/// Is this picture missing or a blank placeholder (all one near-white colour)?
/// Checked on a tiny copy; remembered per address.
@MainActor private var blankKnown: [URL: Bool] = [:]
@MainActor func blankPicture(_ url: URL) async -> Bool {
    if let k = blankKnown[url] { return k }
    guard let (d, res) = try? await Net.session.data(from: url), (res as? HTTPURLResponse)?.statusCode == 200,
          let img = UIImage(data: d)?.cgImage else {
        blankKnown[url] = true
        return true
    }
    let n = 8
    var px = [UInt8](repeating: 0, count: n * n * 4)
    let blank: Bool = px.withUnsafeMutableBytes { buf in
        guard let ctx = CGContext(data: buf.baseAddress, width: n, height: n, bitsPerComponent: 8, bytesPerRow: n * 4,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return false }
        ctx.draw(img, in: CGRect(x: 0, y: 0, width: n, height: n))
        let b = buf.bindMemory(to: UInt8.self)
        for i in 0..<(n * n) where b[i * 4] < 235 || b[i * 4 + 1] < 235 || b[i * 4 + 2] < 235 { return false }
        return true
    }
    blankKnown[url] = blank
    return blank
}

/// A title's logo, small, for the corner of a wide picture (its name in
/// bold when it has none).
struct SmallLogo: View {
    let meta: MetaPreview
    var maxWidth: CGFloat = 104
    var maxHeight: CGFloat = 38
    /// it sits on the title's wide artwork: when there's none without the name painted on it, the picture says it already
    var onArt = false
    @State private var said = false

    var body: some View {
        Pic(url: meta.logoURL, px: 420) { img, bad in
            if onArt, said {
                Color.clear.frame(width: 1, height: 1)
            } else if let img {
                Image.logo(img).scaledToFit().frame(maxWidth: maxWidth, maxHeight: maxHeight, alignment: .bottomLeading)
            } else if bad || meta.logoURL == nil {
                Text(meta.name).font(.footnote.weight(.heavy)).lineLimit(2).multilineTextAlignment(.leading).frame(maxWidth: maxWidth + 20, alignment: .leading)
            } else {
                Color.clear.frame(width: 1, height: 1)
            }
        }
        .shadow(color: .black.opacity(0.6), radius: 6, y: 1)
        .accessibilityLabel(meta.name)
        .task(id: meta.id) {
            guard onArt else { return }
            if let x = await TitleExtras.shared.get(meta, wait: 2.5) { said = x.backdrop == nil && meta.backdropURL != nil }
        }
    }
}

/// A long press on a poster: its scene plays right there (wide, with sound off), over its picture
/// until it starts; just the poster, bigger, when there's no scene for it.
struct ScenePeek: View {
    let meta: MetaPreview
    @State private var url: URL?
    @State private var none = false
    @State private var playing = false

    var body: some View {
        Group {
            if none {
                Art(url: meta.posterURL).frame(width: 220, height: 330)
            } else {
                ZStack(alignment: .bottomLeading) {
                    CleanArt(meta: meta, px: 900)
                    if let url {
                        LoopingVideo(url: url, active: true, playing: $playing)
                            .opacity(playing ? 1 : 0)
                            .animation(.easeInOut(duration: 0.35), value: playing)
                    }
                    LinearGradient(colors: [.clear, .black.opacity(0.75)], startPoint: .center, endPoint: .bottom)
                    TitleLogo(meta: meta, maxHeight: 44, maxWidth: 180).padding(14)
                }
                .frame(width: 340, height: 191)
            }
        }
        .task {
            url = await Clips.shared.url(for: meta)
            none = url == nil
        }
    }
}
