// couch's look on iPhone and iPad: black, big artwork, white type, glass.
// Apple TV's calm with Netflix's rows. No neon.

import SwiftUI
import UIKit

enum Theme {
    static let bg = Color.black
    static let card = Color(white: 0.11)
    static let line = Color.white.opacity(0.1)
    static let dim = Color.white.opacity(0.6)
    static let faint = Color.white.opacity(0.38)
    static let posterRadius: CGFloat = 5
    static let pad: CGFloat = 20
    /// where a row of posters starts from the screen's edge (closer than the page's own margin)
    static let row: CGFloat = 10
}

/// The screen's own margins.
enum Screen {
    /// how far down the status bar (and the island) reach
    @MainActor static var top: CGFloat {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?.safeAreaInsets.top ?? 59
    }
    @MainActor static var window: UIWindow? {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
    }
    /// the app's own window (not the whole screen: on iPhone Duo or in Split View they differ)
    @MainActor static var bounds: CGRect { window?.bounds ?? UIScreen.main.bounds }
    /// room to turn freely: an iPad, or iPhone Duo's inner display (both regular-width)
    @MainActor static var roomy: Bool {
        UIDevice.current.userInterfaceIdiom == .pad || window?.traitCollection.horizontalSizeClass == .regular
    }
}

extension Font {
    static let billboardTitle = Font.system(size: 34, weight: .heavy, design: .default)
    // text styles, so everything follows the reader's text size (Dynamic Type)
    static let rowTitle = Font(UIFont.systemFont(ofSize: 18, weight: UIFont.Weight(0.36)))
    static let meta = Font.footnote.weight(.medium)
}

/// Primary (white) and secondary (glass) buttons, Apple TV style.
struct PillButton: ButtonStyle {
    var primary = true
    func makeBody(configuration c: Configuration) -> some View {
        c.label
            .font(.system(size: 18, weight: .semibold))
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .padding(.horizontal, 8)
            .frame(minHeight: 46)
            .frame(maxWidth: .infinity)
            .foregroundStyle(primary ? Color.black : Color.white)
            .background {
                if primary {
                    Capsule().fill(.white)
                } else {
                    Capsule().fill(.ultraThinMaterial)
                }
            }
            .opacity(c.isPressed ? 0.75 : 1)
            .scaleEffect(c.isPressed ? 0.98 : 1)
            .animation(.easeOut(duration: 0.15), value: c.isPressed)
    }
}

/// The billboard's two buttons: full capsules of Liquid Glass, bigger words, snug.
struct GlassPill: ButtonStyle {
    var primary = true
    func makeBody(configuration c: Configuration) -> some View {
        c.label
            .font(.system(size: 17, weight: .semibold))
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .padding(.horizontal, 8)
            .frame(height: 40)
            .frame(maxWidth: .infinity)
            .foregroundStyle(primary ? Color.black : Color.white)
            .glass(Capsule(), tint: primary ? .white.opacity(0.92) : nil)
            .frame(minHeight: 44)
            .contentShape(Capsule())
            .opacity(c.isPressed ? 0.8 : 1)
            .scaleEffect(c.isPressed ? 0.97 : 1)
            .animation(.easeOut(duration: 0.15), value: c.isPressed)
    }
}

/// Icon over a small label (My List, Trailer, Streams), Netflix style.
struct StackedAction: View {
    let symbol: String
    let title: String
    var body: some View {
        VStack(spacing: 5) {
            Image(systemName: symbol)
                .font(.system(size: 20, weight: .medium))
                .frame(height: 24)
                .contentTransition(.symbolEffect(.replace))
            Text(title).font(.caption2.weight(.medium)).foregroundStyle(.white.opacity(0.88)).lineLimit(1)
        }
        .frame(maxWidth: .infinity)
        .frame(height: 52)
        .contentShape(Rectangle())
    }
}

/// Little round icon button on glass (My List, share, close).
struct RoundIcon: View {
    let symbol: String
    var size: CGFloat = 46
    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.38, weight: .semibold))
            .frame(width: size, height: size)
            .background(.ultraThinMaterial, in: Circle())
            .foregroundStyle(.white)
            // never a smaller touch target than 44 pt
            .frame(minWidth: 44, minHeight: 44)
            .contentShape(Rectangle())
    }
}

/// Cards shrink a touch while pressed.
struct PressScale: ButtonStyle {
    func makeBody(configuration c: Configuration) -> some View {
        c.label
            .scaleEffect(c.isPressed ? 0.96 : 1)
            .animation(.spring(response: 0.25, dampingFraction: 0.7), value: c.isPressed)
    }
}

/// Artwork that fades in, with a quiet placeholder while it loads.
struct Art: View {
    let url: URL?
    var mode: ContentMode = .fill
    /// shown instead when the picture isn't there (a title with no wide art: its poster)
    var fallback: URL? = nil
    /// the longest side it's kept at, in pixels (posters and cards; a full-screen backdrop asks for more)
    var px: Int = 900
    @State private var failed = false

    var body: some View {
        // the image is an overlay so a filled picture never widens its parent
        Theme.card.overlay {
            Pic(url: (failed || url == nil) ? (fallback ?? url) : url, px: px) { img, bad in
                if let img {
                    Image(uiImage: img).resizable().aspectRatio(contentMode: mode)
                } else if bad, !failed, fallback != nil {
                    Color.clear.onAppear { failed = true }
                }
            }
        }
        .clipped()
        .onChange(of: url) { _, _ in failed = false }
    }
}

/// A title's logo (falls back to the name in bold type).
struct TitleLogo: View {
    let meta: MetaPreview
    var maxHeight: CGFloat = 90
    var maxWidth: CGFloat = 260
    var billboard = false

    var body: some View {
        Pic(url: meta.logoURL, px: 800) { img, bad in
            if let img {
                if billboard {
                    let mark = LogoTrim.cut(img)
                    let ratio = mark.size.width / max(mark.size.height, 1)
                    let tint = LogoTone.needsLightInk(mark)
                    Image(uiImage: mark)
                        .renderingMode(tint ? .template : .original)
                        .resizable()
                        .aspectRatio(ratio, contentMode: .fit)
                        .frame(maxWidth: maxWidth, maxHeight: maxHeight, alignment: .bottom)
                        .foregroundStyle(Color(red: 0.9, green: 0.94, blue: 1))
                        .shadow(color: .black.opacity(0.65), radius: 8)
                } else {
                    Image.logo(img).scaledToFit().frame(maxWidth: maxWidth, maxHeight: maxHeight)
                        .shadow(color: .black.opacity(0.5), radius: 12)
                }
            } else if bad || meta.logoURL == nil {
                Text(meta.name).font(.billboardTitle).multilineTextAlignment(.center).lineLimit(3)
                    .frame(maxWidth: maxWidth).shadow(color: .black.opacity(0.6), radius: 10)
            } else {
                Color.clear.frame(width: maxWidth * 0.6, height: maxHeight * 0.6)
            }
        }
    }
}

extension View {
    /// Fades the bottom part of an image into the black page.
    func bottomFade(_ part: CGFloat = 0.45) -> some View {
        overlay {
            LinearGradient(stops: [
                .init(color: .clear, location: 1 - part),
                .init(color: Theme.bg.opacity(0.75), location: 1 - part / 3),
                .init(color: Theme.bg, location: 1),
            ], startPoint: .top, endPoint: .bottom)
        }
    }
}

// MARK: glass

extension View {
    /// Liquid Glass on iOS 26 (it bends what's behind it and reacts to touch);
    /// a frosted fill before that.
    @ViewBuilder func glass<S: Shape>(_ shape: S, tint: Color? = nil) -> some View {
        if #available(iOS 26.0, *) {
            self.glassEffect(.regular.tint(tint).interactive(), in: shape)
        } else {
            self.background { if let tint { shape.fill(tint) } else { shape.fill(.ultraThinMaterial) } }
        }
    }
}

/// Lays its children out in lines, wrapping like words, each line centred.
struct Flow: Layout {
    var spacing: CGFloat = 8
    /// lines centred (chips) or from the left (names)
    var centered = true
    /// at most this many lines; the rest aren't shown
    var maxLines: Int? = nil

    private func lines(_ subviews: Subviews, width: CGFloat) -> [[(Int, CGSize)]] {
        var out: [[(Int, CGSize)]] = [[]]
        var x: CGFloat = 0
        for (i, v) in subviews.enumerated() {
            let z = v.sizeThatFits(.unspecified)
            if x + z.width > width, !(out.last?.isEmpty ?? true) { out.append([]); x = 0 }
            out[out.count - 1].append((i, z))
            x += z.width + spacing
        }
        if let m = maxLines, out.count > m { out = Array(out.prefix(m)) }
        return out
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? 320
        let ls = lines(subviews, width: w)
        let h = ls.reduce(CGFloat(0)) { $0 + ($1.map { $0.1.height }.max() ?? 0) } + spacing * CGFloat(max(0, ls.count - 1))
        return CGSize(width: w, height: h)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        var placed = Set<Int>()
        for line in lines(subviews, width: bounds.width) {
            let w = line.reduce(CGFloat(0)) { $0 + $1.1.width } + spacing * CGFloat(max(0, line.count - 1))
            let h = line.map { $0.1.height }.max() ?? 0
            var x = bounds.minX + (centered ? (bounds.width - w) / 2 : 0)
            for (i, z) in line {
                subviews[i].place(at: CGPoint(x: x, y: y + (h - z.height) / 2), proposal: ProposedViewSize(z))
                placed.insert(i)
                x += z.width + spacing
            }
            y += h + spacing
        }
        // (past the last line: out of sight)
        for i in subviews.indices where !placed.contains(i) {
            subviews[i].place(at: CGPoint(x: -10_000, y: -10_000), proposal: .zero)
        }
    }
}

extension View {
    /// Apple Music's look for the foot of a big artwork: the picture blurs
    /// more and more toward the bottom (and darkens into the page), so the
    /// buttons sit on a soft wash of the artwork's own colours.
    func footBlur(_ part: CGFloat = 0.5, darken: Double = 1) -> some View {
        overlay {
            Rectangle().fill(.ultraThinMaterial)
                .environment(\.colorScheme, .dark)
                .mask(LinearGradient(stops: [
                    .init(color: .clear, location: 1 - part),
                    .init(color: .black.opacity(0.9), location: 1 - part * 0.55),
                    .init(color: .black, location: 1),
                ], startPoint: .top, endPoint: .bottom))
        }
        .overlay {
            LinearGradient(stops: [
                .init(color: .clear, location: 1 - part * 0.6),
                .init(color: Theme.bg.opacity(0.55 * darken), location: 1 - part * 0.22),
                .init(color: Theme.bg.opacity(darken), location: 1),
            ], startPoint: .top, endPoint: .bottom)
        }
        .allowsHitTesting(false)
    }
}

/// couch Pro, by someone's name or picture: a gold seal.
/// couch Pro: a small gold four-point star with a soft glow behind it.
struct ProBadge: View {
    var size: CGFloat = 16
    var body: some View {
        Text("\u{2726}")
            .font(.system(size: size, weight: .bold))
            .foregroundStyle(LinearGradient(colors: [Color(red: 1, green: 0.93, blue: 0.7), GameTint.gold], startPoint: .top, endPoint: .bottom))
            .shadow(color: GameTint.gold.opacity(0.9), radius: size * 0.35)
            .shadow(color: GameTint.gold.opacity(0.5), radius: size * 0.8)
            .frame(width: size * 1.1, height: size * 1.1)
            .accessibilityLabel("couch Pro")
    }
}

/// The endless champion: a small purple crown with a soft glow (it sits on a picture like the Pro star).
struct ChampBadge: View {
    var size: CGFloat = 16
    var body: some View {
        Image(systemName: "crown.fill")
            .font(.system(size: size * 0.85, weight: .bold))
            .foregroundStyle(LinearGradient(colors: [Color(red: 0.85, green: 0.78, blue: 1), GameTint.violet], startPoint: .top, endPoint: .bottom))
            .shadow(color: GameTint.violet.opacity(0.9), radius: size * 0.35)
            .shadow(color: GameTint.violet.opacity(0.5), radius: size * 0.8)
            .frame(width: size * 1.2, height: size * 1.2)
            .accessibilityLabel("Endless champion")
    }
}

/// A title's first mood word ("Tense", "Feel-good"), from the couch server; asked once per title.
@MainActor
enum Moods {
    private static var known: [String: String] = [:]
    private static var asked: Set<String> = []
    static func top(_ m: MetaPreview) async -> String? {
        if let k = known[m.id] { return k.isEmpty ? nil : k }
        guard m.id.hasPrefix("tt"), asked.insert(m.id).inserted, let u = URL(string: "\(crewURL)/extras?id=\(m.id)&type=\(m.type.rawValue)") else { return nil }
        struct E: Decodable { let mood: [String]? }
        let word = (try? await Net.json(u, as: E.self))?.mood?.first ?? ""
        known[m.id] = word
        return word.isEmpty ? nil : word
    }
}

/// The app's switches. (With the app tinted white, the system's switch went white on white when on:
/// a white pill with nothing in it.) On: a white track with a black knob. Off: a grey track, white knob.
struct CouchSwitch: ToggleStyle {
    func makeBody(configuration c: Configuration) -> some View {
        Button {
            withAnimation(.snappy(duration: 0.22)) { c.isOn.toggle() }
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
        } label: {
            HStack(spacing: 12) {
                c.label.frame(maxWidth: .infinity, alignment: .leading)
                ZStack(alignment: c.isOn ? .trailing : .leading) {
                    Capsule().fill(c.isOn ? Color.white : Color.white.opacity(0.18))
                    Circle().fill(c.isOn ? Color.black : Color.white)
                        .padding(2.5)
                        .shadow(color: .black.opacity(0.25), radius: 2, y: 1)
                }
                .frame(width: 51, height: 31)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(c.isOn ? "On" : "Off")
        .accessibilityAddTraits(.isToggle)
    }
}
