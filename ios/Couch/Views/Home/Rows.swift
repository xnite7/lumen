// The pieces of the home screen: rows of posters, wide Continue Watching
// cards and the Top 10 with big numbers.

import SwiftUI
import UIKit

/// A titled horizontal row.
struct Shelf<Content: View>: View {
    let title: String
    var subtitle: String? = nil
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(title).font(.rowTitle)
                if let subtitle { Text(subtitle).font(.meta).foregroundStyle(Theme.faint) }
            }
            .padding(.horizontal, Theme.pad)
            // (rows don't clip: a lifted poster can rise out of its row)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 10) { content }
                    .padding(.horizontal, Theme.pad)
                    .scrollTargetLayout()
            }
            .scrollTargetBehavior(.viewAligned)
            .scrollClipDisabled()
        }
    }
}

/// A 2:3 poster that opens the title.
struct PosterCard: View {
    let meta: MetaPreview
    var width: CGFloat = 116
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        NavigationLink(value: meta) {
            Art(url: meta.posterURL)
                .frame(width: w, height: w * 1.5)
                .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous).strokeBorder(Theme.line, lineWidth: 0.5))
                .contentShape(.contextMenuPreview, RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                .contextMenu { TitleMenu(meta: meta) } preview: {
                    // the poster itself, bigger (not a different picture)
                    Art(url: meta.posterURL).frame(width: 190, height: 285)
                }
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
        Button {
            let was = lib.inList(meta.id)
            lib.toggleList(meta)
            HUD.show(was ? "minus.circle" : "checkmark.circle", was ? "Removed \(meta.name) from My List" : "Added \(meta.name) to My List")
        } label: {
            lib.inList(meta.id) ? Label("Remove from My List", systemImage: "checkmark") : Label("Add to My List", systemImage: "plus")
        }
        Menu {
            ForEach(lib.lists) { l in
                Button {
                    let was = lib.isIn(l, meta.id)
                    lib.toggle(meta, in: l)
                    HUD.show(was ? "minus.circle" : "text.badge.checkmark", was ? "Removed \(meta.name) from \(l.name)" : "Added \(meta.name) to \(l.name)")
                } label: {
                    lib.isIn(l, meta.id) ? Label(l.name, systemImage: "checkmark") : Label(l.name, systemImage: "list.bullet")
                }
            }
            Button { Router.shared.newListFor = meta } label: { Label("New list…", systemImage: "plus") }
        } label: { Label("Add to a list", systemImage: "text.badge.plus") }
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

/// Wide card with a progress line: picks up where you stopped.
struct ContinueCard: View {
    let p: Progress
    @State private var art: URL?
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        let w: CGFloat = size == .regular ? 320 : 250
        Button {
            Task {
                if let m = try? await Cinemeta.shared.meta(p.meta.type, p.meta.id) {
                    await Playback.shared.play(m, episode: m.videos?.first { $0.id == p.videoId })
                }
            }
        } label: {
            VStack(alignment: .leading, spacing: 6) {
                ZStack(alignment: .bottomLeading) {
                    Color.clear
                        .frame(width: w, height: w * 9 / 16)
                        .overlay { Art(url: art ?? p.meta.backdropURL) }
                        .clipped()
                        .bottomFade(0.5)
                    Image(systemName: "play.fill")
                        .font(.system(size: 13, weight: .bold))
                        .frame(width: 34, height: 34)
                        .background(.ultraThinMaterial, in: Circle())
                        .padding(10)
                    VStack { Spacer(); ProgressBar(value: p.fraction).frame(height: 3) }
                }
                .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                Text(p.meta.name).font(.subheadline.weight(.semibold)).lineLimit(1)
                Text(p.season != nil ? p.subtitle : p.left).font(.caption).foregroundStyle(Theme.dim).lineLimit(1)
            }
            .frame(width: w)
        }
        .buttonStyle(PressScale())
        .task(id: p.meta.id) {
            if let u = p.meta.backdropURL, await blankPicture(u) { art = p.meta.posterURL }
        }
        .contextMenu {
            NavigationLink(value: p.meta) { Label("Details", systemImage: "info.circle") }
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

    var body: some View {
        NavigationLink(value: meta) {
            HStack(alignment: .bottom, spacing: -12) {
                Text("\(rank)")
                    .font(.system(size: 110, weight: .black, design: .rounded))
                    .foregroundStyle(.black)
                    .shadow(color: .white.opacity(0.9), radius: 0.6)
                    .shadow(color: .white.opacity(0.9), radius: 0.6)
                    .offset(y: 16)
                    .frame(minWidth: 64)
                Art(url: meta.posterURL)
                    .frame(width: 104, height: 156)
                    .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
            }
            .clipped()
        }
        .buttonStyle(PressScale())
        .contextMenu { TitleMenu(meta: meta) }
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
