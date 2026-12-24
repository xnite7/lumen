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
import CoreImage

/// One Core Image context for the app's blurs (making one is slow).
enum Blur { nonisolated(unsafe) static let context = CIContext(options: [.cacheIntermediates: false]) }

/// One open title page.
@MainActor @Observable
final class TitleCard: Identifiable {
    let id = UUID()
    let meta: MetaPreview
    /// the poster it grew out of (screen coordinates), if we know it
    var from: CGRect?
    /// the poster it grew from, wherever it is now (so the way back lands exactly on it)
    weak var source: FrameBox?
    /// what it grows out of shows the wide art (a billboard, a backdrop card): the way in and out uses that, never the poster
    var wideArt: Bool?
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
    /// the screen behind it, as it was when it opened, with a true gaussian blur (made off the main thread)
    var behind: UIImage?
    /// comes up from the bottom (and goes back down) instead of growing out of a poster
    var slide = false

    init(meta: MetaPreview, from: CGRect?) { self.meta = meta; self.from = from }

    /// how far a drag has taken it, 0…1
    var lift: CGFloat { min(1, hypot(drag.width, drag.height) / 520) }

    /// X, a pull or a flick: the page melts into the grey card, which shrinks back into the poster it came
    /// out of (the poster comes back as it lands); with no poster to go back to, it sinks and fades.
    func close() {
        guard !leaving else { return }
        if from != nil || slide {
            leaving = true
            // back to where the poster is right now (it may have moved since)
            if let r = source?.rect, r != .zero, !slide { from = r }
            // Stop exactly at the source. Only the landed poster compresses.
            withAnimation(.timingCurve(0.3, 0, 0.2, 1, duration: 0.4)) {
                grown = 0
                drag = .zero
            } completion: {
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

    /// a quick start and a long, soft landing (the ease out is longer than the ease in)
    static func ease(_ d: Double) -> Animation { .timingCurve(0.42, 0, 0.12, 1, duration: d) }

    /// The screen as it is now, small (the blur hides it), blurred for real: a gaussian, edges clamped so it doesn't go dark at the sides.
    static func snapshotBehind(into card: TitleCard) {
        guard let win = UIApplication.shared.connectedScenes.compactMap({ ($0 as? UIWindowScene)?.keyWindow }).first else { return }
        let f = UIGraphicsImageRendererFormat()
        f.scale = 0.5
        let shot = UIGraphicsImageRenderer(bounds: win.bounds, format: f).image { _ in
            win.drawHierarchy(in: win.bounds, afterScreenUpdates: false)
        }
        guard let cg = shot.cgImage else { return }
        Task { @MainActor in
            let ui = await Task.detached(priority: .userInitiated) { () -> UIImage? in
                let ci = CIImage(cgImage: cg)
                let out = ci.clampedToExtent().applyingGaussianBlur(sigma: 11).cropped(to: ci.extent)
                guard let img = Blur.context.createCGImage(out, from: ci.extent) else { return nil }
                return UIImage(cgImage: img, scale: 0.5, orientation: .up)
            }.value
            guard let ui else { return }
            withAnimation(.easeOut(duration: 0.15)) { card.behind = ui }
        }
    }

}

/// Opens a title as a card, growing out of this poster.
struct TitleLink<Label: View>: View {
    let meta: MetaPreview
    @ViewBuilder var label: Label
    /// (where it is on screen, kept without redrawing anything as rows scroll)
    @State private var box = FrameBox()
    /// the tapped thing shows the wide art, whatever its shape (nil: judged by its shape)
    var wide: Bool?

    init(_ meta: MetaPreview, wide: Bool? = nil, @ViewBuilder label: () -> Label) {
        self.meta = meta
        self.wide = wide
        self.label = label()
    }

    private var card: TitleCard? { Router.shared.titles.first { $0.grew(from: box) } }
    private var out: Bool { card != nil }
    // The real billboard includes gradients, controls and a different crop.
    // Reveal it under the returning card before the transition completes.
    private var hideSource: Bool { out && !(wide == true && card?.leaving == true) }
    /// counts the times its card came home (for the little squash as it lands)
    @State private var landed = 0
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Button { Router.shared.present(meta, from: box.rect == .zero ? nil : box.rect, source: box, wide: wide) } label: { label }
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { box.rect = $0 }
            // (while its card is out, the poster it grew from is the card: it isn't also left behind here)
            .opacity(hideSource ? 0 : 1)
            .animation(nil, value: hideSource)
            // Keep the bottom edge planted and the width fixed.
            .keyframeAnimator(initialValue: CGFloat(1), trigger: landed) { v, s in v.scaleEffect(x: 1, y: s, anchor: .bottom) } keyframes: { _ in
                CubicKeyframe(0.965, duration: 0.09, startVelocity: 0, endVelocity: 0)
                CubicKeyframe(1, duration: 0.16, startVelocity: 0, endVelocity: 0)
            }
            .onChange(of: out) { was, now in if was && !now && !reduceMotion && wide != true && box.rect.height > box.rect.width { landed += 1 } }
    }
}

final class FrameBox { var rect: CGRect = .zero }

extension TitleCard {
    /// is this card out of that very poster?
    func grew(from box: FrameBox) -> Bool { source === box }
}

/// All the open cards, over everything.
struct TitleCardsLayer: View {
    @State private var router = Router.shared

    var body: some View {
        GeometryReader { g in
            let full = CGRect(origin: .zero, size: g.size)
            ZStack {
                if let top = router.titles.last {
                    // the screen behind: out of focus and darker, coming back as the card is pulled away
                    ZStack {
                        Color.black
                        if let img = top.behind {
                            Image(uiImage: img).resizable().scaledToFill()
                        } else {
                            ClearBlur(radius: 24)
                        }
                    }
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
    @State private var engaged: Bool?
    /// true while a finger is on it; iOS resets it when the touch is cut off (leaving the app),
    /// so the card never stays stuck halfway
    @GestureState private var touching = false
    @Environment(\.scenePhase) private var phase

    /// 0 below a, 1 above b, smooth in between
    private func step(_ a: CGFloat, _ b: CGFloat, _ x: CGFloat) -> CGFloat {
        let t = min(1, max(0, (x - a) / (b - a)))
        return t * t * (3 - 2 * t)
    }

    var body: some View {
        let start = card.slide ? full : (card.from ?? full.insetBy(dx: full.width * 0.18, dy: full.height * 0.18))
        let g = card.grown
        let gc = max(0, min(1, g))
        // The page is never squashed: it's scaled evenly, from the poster's width to the screen's,
        // and cut to a window that goes from the poster's shape to the whole screen.
        let small = start.width / full.width
        let scale = small + (1 - small) * g
        let windowH = (start.height / small) + (full.height - start.height / small) * g
        let x = start.minX * (1 - g), y = card.slide ? full.height * (1 - g) : start.minY * (1 - g)
        // (corners in the page's own points, so they come out as the poster's once it's scaled down)
        let corner = card.slide ? (card.lift > 0.001 || g < 0.999 ? 44 : 0) : (Theme.posterRadius / small) * (1 - gc) + (card.lift > 0.001 || card.leaving ? 44 : 0) * gc
        // opening: the poster softens into a dark card, then the page fades up; closing: the page shows until late, then the poster comes up through it
        let posterUp = card.slide ? 0 : card.leaving ? 1 - step(0.02, 0.4, gc) : 1 - step(0.15, 0.6, gc)
        let pageUp = card.slide ? 1 : card.leaving ? step(0.12, 0.55, gc) : step(0.42, 0.9, gc)
        let soft = card.leaving ? step(0.14, 0.42, gc) : min(1, gc * 3.5)
        let dragScale = 1 - min(0.22, card.lift * 0.32)

        ZStack(alignment: .top) {
            Color(white: 0.09)
            // the page
            NavigationStack(path: Binding(get: { card.path }, set: { card.path = $0 })) {
                DetailView(preview: card.meta)
                    .withPageDestinations()
            }
            .environment(card)
            .frame(width: full.width, height: full.height)
            // (the page lays itself out once at full size and is only scaled: nothing inside shifts as it lands)
            .geometryGroup()
            .opacity(Double(pageUp))
            // the poster: sharp at its own size, softening as it grows
            Group {
                // (out of a wide card, its wide art: a poster cut to a wide shape looked wrong)
                if card.wideArt ?? (start.width > start.height) { CleanArt(meta: card.meta, px: 900) } else {
                    // (the poster whole, at the card's width and from its top, never cropped: the same picture as the
                    // poster it lands on, so the hand-over at the end has nothing to jump)
                    Color.clear.aspectRatio(2 / 3, contentMode: .fit)
                        .overlay { Art(url: card.meta.posterURL, px: 400) }
                        .clipped()
                        .frame(maxHeight: .infinity, alignment: .top)
                }
            }
                .frame(width: full.width, height: windowH, alignment: .top)
                .blur(radius: 30 * soft)
                .overlay(Color.black.opacity(0.4 * Double(soft)))
                .opacity(Double(posterUp))
                .allowsHitTesting(false)
        }
        .frame(width: full.width, height: windowH, alignment: .top)
        .clipShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
        .scaleEffect(scale, anchor: .topLeading)
        .offset(x: x, y: y)
        .frame(width: full.width, height: full.height, alignment: .topLeading)
        // under the finger: it follows, shrinking evenly the further it goes
        .scaleEffect(dragScale)
        .offset(card.drag)
        .opacity(card.gone ? 0 : (card.leaving && card.wideArt == true && card.source != nil ? Double(step(0, 0.28, gc)) : 1))
        .shadow(color: .black.opacity(card.lift > 0 ? 0.45 : 0), radius: 28)
        .allowsHitTesting(isTop && !card.leaving)
        .simultaneousGesture(lift, including: card.shown && card.path.isEmpty ? .all : .subviews)
        .onChange(of: touching) { _, now in if !now { settle() } }
        .onChange(of: phase) { _, p in if p != .active { settle() } }
        .onAppear {
            guard card.grown == 0 else { return }
            if UIAccessibility.isReduceMotionEnabled {
                card.grown = 1; card.shown = true
                return
            }
            withAnimation(TitleCard.ease(0.42)) { card.grown = 1 }
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(440))
                var t = Transaction(animation: nil)
                t.disablesAnimations = true
                withTransaction(t) { card.shown = true }
            }
        }
    }

    /// a drag that was cut off (app switch, a call): back in place
    private func settle() {
        engaged = nil
        guard !card.leaving, card.drag != .zero else { return }
        withAnimation(.spring(duration: 0.38, bounce: 0.2)) { card.drag = .zero }
    }

    /// grab the card: sideways from anywhere, or down from the top of the page; then it follows the finger
    private var lift: some Gesture {
        DragGesture(minimumDistance: 14, coordinateSpace: .global)
            .updating($touching) { _, s, _ in s = true }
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
