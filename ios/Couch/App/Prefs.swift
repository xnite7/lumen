// The things you can set (Settings): kept in preferences, read where they matter.

import SwiftUI

enum Prefs {
    private static let d = UserDefaults.standard
    /// roll on to the next episode when one ends
    static var autoplayNext: Bool { d.object(forKey: "pref.autoplayNext") as? Bool ?? true }
    /// seconds the skip buttons jump (10, 15 or 30)
    static var skip: Int { [10, 15, 30].contains(d.integer(forKey: "pref.skip")) ? d.integer(forKey: "pref.skip") : 10 }
    /// preferred audio / subtitle language (ISO 639-2, "" = the phone's languages)
    static var audio: String { d.string(forKey: "pref.audio") ?? "" }
    static var subs: String { d.string(forKey: "pref.subs") ?? "" }
    /// clearer voices: what people say comes forward
    static var voices: Bool {
        get { d.bool(forKey: "pref.voices") }
        set { d.set(newValue, forKey: "pref.voices") }
    }
    static var subsOn: Bool { d.object(forKey: "pref.subsOn") as? Bool ?? true }
    /// scene previews behind the artwork (Pro)
    static var previews: Bool { d.object(forKey: "pref.previews") as? Bool ?? true }
    /// "any", "1080" or "720": the most a stream may be
    static var maxQuality: String { d.string(forKey: "pref.maxQuality") ?? "any" }
    /// the player is ready to float (Picture in Picture) from the first frame, so leaving the app floats it
    static var autoPip: Bool { d.object(forKey: "pref.autoPip") as? Bool ?? true }
    /// the speed things start at
    static var speed: Double { let v = d.double(forKey: "pref.speed"); return v > 0 ? v : 1 }
    /// jump over marked intros / recaps without a button
    static var autoIntro: Bool { d.bool(forKey: "pref.autoIntro") }
    static var autoRecap: Bool { d.bool(forKey: "pref.autoRecap") }
    /// subtitles: "small" / "medium" / "large", and "outline" / "shadow" / "box"
    static var subSize: String { d.string(forKey: "pref.subSize") ?? "medium" }
    static var subStyle: String { d.string(forKey: "pref.subStyle") ?? "outline" }
    /// scenes are saved ahead only on Wi-Fi (on mobile data they stream)
    static var clipsWifi: Bool { d.bool(forKey: "pref.clipsWifi") }
    /// the sound as couch opens (the ring switch silences it too)
    static var introSound: Bool { d.object(forKey: "pref.introSound") as? Bool ?? true }
    /// films and episodes download on Wi-Fi only (on unless you say otherwise: they're big)
    static var downloadsWifi: Bool { d.object(forKey: "pref.downloadsWifi") as? Bool ?? true }
    /// finished a downloaded episode: it goes, and the next one comes down
    static var smartDownloads: Bool { d.bool(forKey: "pref.smartDownloads") }

    static let languages: [(String, String)] = [
        ("", "Phone's language"), ("eng", "English"), ("ara", "Arabic"), ("fre", "French"), ("spa", "Spanish"), ("ger", "German"),
        ("ita", "Italian"), ("por", "Portuguese"), ("rus", "Russian"), ("tur", "Turkish"), ("hin", "Hindi"), ("jpn", "Japanese"),
        ("kor", "Korean"), ("chi", "Chinese"),
    ]
}

/// The top of a screen with no bar behind it: content blurs and fades out
/// under the status bar and the title instead.
struct TopFade: ViewModifier {
    func body(content: Content) -> some View {
        content
            .toolbarBackground(.hidden, for: .navigationBar)
            .overlay(alignment: .top) { TopBlur() }
    }
}

struct TopBlur: View {
    var height: CGFloat = 56
    /// how far down it stays fully blurred before it fades out (nil: fading all the way, the light touch behind the clock)
    var hold: CGFloat? = nil
    var body: some View {
        // a blur that deepens toward the top, with no tint of its own: three clear blurs laid over each
        // other, each reaching less far down than the one under it
        ZStack {
            ForEach(0..<3, id: \.self) { k in
                ClearBlur(radius: 9, hold: (hold ?? 0.2) * (1 - CGFloat(k) * 0.25), reach: 1 - CGFloat(k) * 0.25)
            }
        }
            .frame(height: height)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// Behind the clock, the battery and the island on every screen: what
/// scrolls up there blurs and fades instead of running into them.
struct StatusBlur: View {
    var body: some View {
        GeometryReader { g in TopBlur(height: g.safeAreaInsets.top + 30) }
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

extension View {
    func topFade() -> some View { modifier(TopFade()) }
}








/// A blur of what's behind it with nothing added: no grey, no tint (a material
/// with everything but its blur taken out). Optionally fading out downward.
struct ClearBlur: UIViewRepresentable {
    var radius: CGFloat = 16
    /// how far down it stays whole, and where it has faded to nothing (shares of its height; nil: whole all the way)
    var hold: CGFloat? = nil
    var reach: CGFloat = 1
    /// colours behind it made richer by this much (1 leaves them as they are; nil: no change)
    var vivid: CGFloat? = nil

    func makeUIView(context: Context) -> ClearBlurView { ClearBlurView() }
    func updateUIView(_ v: ClearBlurView, context: Context) {
        v.vivid = vivid
        v.radius = radius
        v.hold = hold
        v.reach = reach
        v.setNeedsLayout()
    }
}

final class ClearBlurView: UIVisualEffectView {
    var radius: CGFloat = 16
    var hold: CGFloat?
    var reach: CGFloat = 1
    var vivid: CGFloat?
    private let fade = UIView()
    private let ramp = CAGradientLayer()

    init() {
        super.init(effect: UIBlurEffect(style: .systemUltraThinMaterialDark))
        isUserInteractionEnabled = false
        fade.layer.addSublayer(ramp)
    }
    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        strip()
        if let hold {
            ramp.frame = bounds
            ramp.colors = [UIColor.black.cgColor, UIColor.black.cgColor, UIColor.clear.cgColor]
            ramp.locations = [0, NSNumber(value: Double(max(0, min(hold, reach)))), NSNumber(value: Double(reach))]
            fade.frame = bounds
            if mask !== fade { mask = fade }
        } else if mask != nil {
            mask = nil
        }
    }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        strip()
    }

    /// Keep the blur, drop the rest (the grey wash and the saturation a material adds). If the
    /// blur can't be found, the material is left as it is: a tinted blur beats none.
    private func strip() {
        guard let back = subviews.first?.layer, let all = back.filters, !all.isEmpty else { return }
        let blurs = all.filter { ((($0 as? NSObject)?.value(forKey: "name")) as? String) == "gaussianBlur" }
        guard !blurs.isEmpty else { return }
        for b in blurs { (b as? NSObject)?.setValue(radius, forKey: "inputRadius") }
        // (asked for richer colours: the material's own saturation stays, set to that much)
        var keep = blurs
        if let vivid {
            let rich = all.filter { ((($0 as? NSObject)?.value(forKey: "name")) as? String) == "colorSaturate" }
            for r in rich { (r as? NSObject)?.setValue(vivid, forKey: "inputAmount") }
            keep += rich
        }
        back.filters = keep
        for v in subviews.dropFirst() { v.alpha = 0 }
    }
}

