// couch: title pages as cards.
// Title pages as cards over the app, the way Netflix does them.
//
// Open: the screen goes out of focus and darker, a plain card grows out of the
// poster you tapped, and the page fades up in it. While it's open you can grab
// it anywhere (a sideways drag, or down from the top of the page) and it comes
// off the screen under your finger: it follows you around, shrinking the
// further you take it, with the screen behind coming back into focus. Let go
// far enough (or flick) and it's gone; otherwise it springs back.
//
// Each card has its own navigation (cast pages and the like push inside it),
// and a title opened from a card is another card on top.

import SwiftUI

/// One open title page.
@MainActor @Observable
final class TitleCard: Identifiable {
    let id = UUID()
    let meta: MetaPreview
    /// the poster it grew out of (screen coordinates), if we know it
    let from: CGRect?
    var path = NavigationPath()
    /// 0: the poster's size and place; 1: the whole screen
    var grown: CGFloat = 0
    /// the page itself is showing (after the card has grown)
    var shown = false
    /// where a drag has taken it
    var drag: CGSize = .zero
    /// on its way out
    var leaving = false
    /// the page is scrolled to its very top (so a pull down lifts the card)
    var atTop = true

    init(meta: MetaPreview, from: CGRect?) { self.meta = meta; self.from = from }

    /// how far a drag has taken it, 0…1
    var lift: CGFloat { min(1, hypot(drag.width, drag.height) / 520) }

    /// X, a pull or a flick: the page melts into the grey card, which shrinks back into the poster it came
    /// out of (the poster comes back as it lands); with no poster to go back to, it sinks and fades.
    func close() {
        guard !leaving else { return }
        if from != nil {
            leaving = true
            withAnimation(.easeOut(duration: 0.16)) { shown = false }
            // exponential in and out
            withAnimation(.timingCurve(0.87, 0, 0.13, 1, duration: 0.5)) {
                grown = 0
                drag = .zero
            }
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(500))
                Router.shared.titles.removeAll { $0 === self }
            }
        } else {
            withAnimation(.timingCurve(0.3, 0, 0.6, 1, duration: 0.32)) {
                leaving = true
                gone = true
                drag = CGSize(width: drag.width * 1.25, height: max(90, drag.height * 1.25))
            }
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(320))
                Router.shared.titles.removeAll { $0 === self }
            }
        }
    }
    /// faded right out (only when it has no poster to go back to)
    var gone = false
}

/// Opens a title as a card, growing out of this poster.
struct TitleLink<Label: View>: View {
    let meta: MetaPreview
    @ViewBuilder var label: Label
    /// (where it is on screen, kept without redrawing anything as rows scroll)
    @State private var box = FrameBox()

    init(_ meta: MetaPreview, @ViewBuilder label: () -> Label) {
        self.meta = meta
        self.label = label()
    }

    var body: some View {
        Button { Router.shared.present(meta, from: box.rect == .zero ? nil : box.rect) } label: { label }
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { box.rect = $0 }
            // (while its card is out, the poster it grew from is the card: it isn't also left behind here)
            .opacity(Router.shared.titles.contains { $0.meta.id == meta.id && $0.from.map { abs($0.minX - box.rect.minX) < 2 && abs($0.minY - box.rect.minY) < 2 } == true } ? 0 : 1)
    }
}

final class FrameBox { var rect: CGRect = .zero }

/// All the open cards, over everything.
struct TitleCardsLayer: View {
    @State private var router = Router.shared

    var body: some View {
        GeometryReader { g in
            let full = CGRect(origin: .zero, size: g.size)
            ZStack {
                if let top = router.titles.last {
                    // the screen behind: out of focus and darker, coming back as the card is pulled away
                    ClearBlur(radius: 24)
                        .overlay(Color.black.opacity(0.35))
                        .opacity(Double(top.gone ? 0 : top.grown * (1 - top.lift * 0.85)))
                        .ignoresSafeArea()
                        .allowsHitTesting(!top.leaving)
                        .accessibilityHidden(true)
                }
                ForEach(router.titles) { card in
                    CardView(card: card, full: full, isTop: card === router.titles.last)
                }
            }
        }
        .ignoresSafeArea()
    }
}

private struct CardView: View {
    let card: TitleCard
    let full: CGRect
    let isTop: Bool
    @State private var dragging = false
    @State private var engaged: Bool?

    var body: some View {
        let start = card.from ?? full.insetBy(dx: full.width * 0.18, dy: full.height * 0.18)
        let g = card.grown
        // the grey card: from the poster's rect to the screen's
        let rect = CGRect(x: start.minX + (full.minX - start.minX) * g,
                          y: start.minY + (full.minY - start.minY) * g,
                          width: start.width + (full.width - start.width) * g,
                          height: start.height + (full.height - start.height) * g)
        let s = 1 - card.lift * 0.42
        let corner = g < 1 ? Theme.posterRadius + (40 - Theme.posterRadius) * g : (card.lift > 0.001 || card.leaving ? 40 : 0)

        ZStack(alignment: .topLeading) {
            // (the grey card that grows, with the poster melting into it)
            RoundedRectangle(cornerRadius: corner, style: .continuous)
                .fill(Color(white: 0.14))
                .overlay {
                    // (it softens as it grows instead of fading to grey: the page opens on the same
                    // soft poster under its art, so there's no dark beat in between)
                    Art(url: card.meta.posterURL, px: 300)
                        .blur(radius: 24 * g)
                        .overlay(Color.black.opacity(0.28 * Double(g)))
                        .clipShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
                }
                .frame(width: rect.width, height: rect.height)
                .offset(x: rect.minX, y: rect.minY)
                .opacity(card.shown ? 0 : 1)

            // the page
            NavigationStack(path: Binding(get: { card.path }, set: { card.path = $0 })) {
                DetailView(preview: card.meta)
                    .withPageDestinations()
            }
            .environment(card)
            .frame(width: full.width, height: full.height)
            .clipShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
            .opacity(card.shown ? 1 : 0)
        }
        .frame(width: full.width, height: full.height, alignment: .topLeading)
        .scaleEffect(s)
        .offset(card.drag)
        .opacity(card.gone ? 0 : 1)
        .shadow(color: .black.opacity(card.lift > 0 ? 0.5 : 0), radius: 30)
        .allowsHitTesting(isTop && !card.leaving)
        .simultaneousGesture(lift, including: card.shown && card.path.isEmpty ? .all : .subviews)
        .onAppear {
            guard card.grown == 0 else { return }
            if UIAccessibility.isReduceMotionEnabled {
                card.grown = 1; card.shown = true
                return
            }
            // exponential in and out
            withAnimation(.timingCurve(0.87, 0, 0.13, 1, duration: 0.55)) { card.grown = 1 }
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(380))
                withAnimation(.easeOut(duration: 0.22)) { card.shown = true }
            }
        }
    }

    /// grab the card: sideways from anywhere, or down from the top of the page; then it follows the finger
    private var lift: some Gesture {
        DragGesture(minimumDistance: 14, coordinateSpace: .global)
            .onChanged { v in
                guard !card.leaving else { return }
                let w = v.translation.width, h = v.translation.height
                if engaged == nil {
                    engaged = abs(w) > abs(h) * 1.3 && w > 0
                }
                guard engaged == true else { return }
                card.drag = CGSize(width: w, height: h)
            }
            .onEnded { v in
                defer { engaged = nil }
                guard engaged == true, !card.leaving else { return }
                let far = hypot(v.translation.width, v.translation.height)
                let flung = hypot(v.predictedEndTranslation.width, v.predictedEndTranslation.height)
                if far > 120 || flung > 420 {
                    card.close()
                } else {
                    withAnimation(.spring(duration: 0.38, bounce: 0.25)) { card.drag = .zero }
                }
            }
    }
}
// ci 1797444575
// ci 1797604510
// ci 1797742859
