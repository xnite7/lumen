// What the crew server knows about a title beyond the catalogue: its artwork
// with no words on it, the one service it belongs to, how old you should be.
// Asked once per title and kept while the app runs (the answer is cached for
// a day by the network layer too).

import SwiftUI

@MainActor
final class TitleExtras {
    static let shared = TitleExtras()
    private var known: [String: DetailView.Extras] = [:]
    private var asking: [String: Task<DetailView.Extras?, Never>] = [:]

    /// what's already in hand (nil: not asked yet, or nothing came back)
    func peek(_ id: String) -> DetailView.Extras? { known[id] }

    func get(_ m: MetaPreview) async -> DetailView.Extras? {
        if let k = known[m.id] { return k }
        if let t = asking[m.id] { return await t.value }
        guard m.id.hasPrefix("tt"), let u = URL(string: "\(crewURL)/extras?id=\(m.id)&type=\(m.type.rawValue)") else { return nil }
        let t = Task { try? await Net.json(u, as: DetailView.Extras.self) }
        asking[m.id] = t
        let x = await t.value
        asking[m.id] = nil
        if let x { known[m.id] = x }
        return x
    }

    /// the same, but no longer than `wait` seconds (a card can't sit empty)
    func get(_ m: MetaPreview, wait: Double) async -> DetailView.Extras? {
        if let k = known[m.id] { return k }
        return await withTaskGroup(of: DetailView.Extras?.self) { g in
            g.addTask { await self.get(m) }
            g.addTask { try? await Task.sleep(for: .seconds(wait)); return nil }
            let first = await g.next() ?? nil
            g.cancelAll()
            return first
        }
    }
}

/// A title's wide artwork with no title painted on it, when there is one
/// (so the logo laid over it doesn't say the name twice); the catalogue's
/// artwork otherwise.
struct CleanArt: View {
    let meta: MetaPreview
    var px: Int = 900
    /// until the wide artwork is in: the title's poster (already on screen a moment ago), soft, filling the space
    var under = false
    @State private var clean: URL?
    @State private var ready = false

    var body: some View {
        // (already known from before: no waiting at all)
        let known = TitleExtras.shared.peek(meta.id)
        ZStack {
            if under {
                Art(url: meta.posterURL, px: 300).blur(radius: 24).overlay(Color.black.opacity(0.28))
            } else {
                Color(white: 0.07)
            }
            if ready || known != nil {
                Art(url: (known?.backdrop.flatMap(URL.init(string:)) ?? clean) ?? meta.backdropURL, fallback: meta.posterURL, px: px)
                    .transition(.opacity)
            }
        }
        .clipped()
        .animation(.easeOut(duration: 0.25), value: ready)
        .task(id: meta.id) {
            if let k = TitleExtras.shared.peek(meta.id) {
                clean = k.backdrop.flatMap(URL.init(string:))
            } else {
                clean = (await TitleExtras.shared.get(meta, wait: 1.2))?.backdrop.flatMap(URL.init(string:))
            }
            ready = true
        }
    }
}

/// The mark of the one service a title belongs to (its own logo, from the
/// catalogue of where things stream), with what kind of thing it is.
struct ServiceBadge: View {
    let meta: MetaPreview
    /// just the mark (a corner of a card), or the mark and "SERIES" / "FILM" (a title's page)
    var words = false
    var side: CGFloat = 22
    @State private var service: DetailView.Extras.Service?

    var body: some View {
        HStack(spacing: 7) {
            if words, meta.type == .movie, let s = service, let w = s.wordmark.flatMap(URL.init(string:)) {
                // a film on its own service's page: the service's wide name mark, on its own (Netflix's red NETFLIX;
                // the others' dark marks drawn white so they read on the dark page)
                Pic(url: w, px: 600) { img, _ in
                    if let img {
                        if s.name.lowercased().contains("netflix") {
                            Image(uiImage: img).resizable().scaledToFit()
                        } else {
                            Image(uiImage: img).renderingMode(.template).resizable().scaledToFit().foregroundStyle(.white)
                        }
                    } else { Color.clear }
                }
                .frame(maxWidth: 120, maxHeight: side * 1.15)
                .accessibilityLabel(s.name)
            } else if let s = service, let u = s.logo.flatMap(URL.init(string:)) {
                Pic(url: u, px: 120) { img, _ in
                    if let img { Image(uiImage: img).resizable().scaledToFill() } else { Color.clear }
                }
                .frame(width: side, height: side)
                .clipShape(RoundedRectangle(cornerRadius: side * 0.22, style: .continuous))
                .accessibilityLabel(s.name)
                if words {
                    Text(meta.type == .movie ? "FILM" : "SERIES").font(.system(size: 11, weight: .semibold)).kerning(2.2).foregroundStyle(.white.opacity(0.8))
                }
            }
        }
        .task(id: meta.id) { service = (await TitleExtras.shared.get(meta))?.service }
    }
}
