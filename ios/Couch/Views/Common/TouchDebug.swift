import SwiftUI
import UIKit

// Settings ▸ Debug ▸ "Show touches": every tap, hold and swipe drawn on top of
// the app (for screen recordings). A dot where a finger lands, a trail as it
// moves, and a word when it lifts: tap, hold, swipe ←/→/↑/↓, or the drag's distance.

enum TouchDebug {
    static var on: Bool {
        get { UserDefaults.standard.bool(forKey: "debug.touches") }
        set { UserDefaults.standard.set(newValue, forKey: "debug.touches"); apply() }
    }

    @MainActor private static var watchers: [ObjectIdentifier: Watcher] = [:]

    /// put the watcher on every window (or take it off)
    @MainActor static func apply() {
        for scene in UIApplication.shared.connectedScenes {
            guard let ws = scene as? UIWindowScene else { continue }
            for w in ws.windows where !(w is TouchWindow) {
                let key = ObjectIdentifier(w)
                if on, watchers[key] == nil {
                    let watcher = Watcher(host: w)
                    w.addGestureRecognizer(watcher.recognizer)
                    watchers[key] = watcher
                } else if !on, let watcher = watchers.removeValue(forKey: key) {
                    w.removeGestureRecognizer(watcher.recognizer)
                    watcher.overlay?.isHidden = true
                }
            }
        }
    }
}

extension View {
    /// shows this only once it's been on screen a while (a quick load never flashes it)
    func appearsAfter(_ seconds: Double) -> some View { modifier(AppearsAfter(delay: seconds)) }
}

private struct AppearsAfter: ViewModifier {
    let delay: Double
    @State private var show = false
    func body(content: Content) -> some View {
        content
            .opacity(show ? 1 : 0)
            .task {
                try? await Task.sleep(for: .seconds(delay))
                withAnimation(.easeOut(duration: 0.25)) { show = true }
            }
    }
}

/// a window of its own, above everything, that never takes a touch
private final class TouchWindow: UIWindow {
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
}

@MainActor
private final class Watcher: NSObject, UIGestureRecognizerDelegate {
    let recognizer = Spy()
    weak var host: UIWindow?
    var overlay: TouchWindow?
    private var live: [ObjectIdentifier: Track] = [:]

    struct Track {
        let start: CGPoint
        let at: Date
        var points: [CGPoint]
        let dot: CAShapeLayer
        let trail: CAShapeLayer
    }

    init(host: UIWindow) {
        self.host = host
        super.init()
        recognizer.delegate = self
        recognizer.watcher = self
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool { true }

    private func layer() -> CALayer? {
        guard let host, let scene = host.windowScene else { return nil }
        if overlay == nil {
            let w = TouchWindow(windowScene: scene)
            w.windowLevel = .alert + 50
            w.backgroundColor = .clear
            w.isUserInteractionEnabled = false
            w.rootViewController = UIViewController()
            w.rootViewController?.view.backgroundColor = .clear
            overlay = w
        }
        overlay?.frame = host.frame
        overlay?.isHidden = false
        return overlay?.rootViewController?.view.layer
    }

    func began(_ t: UITouch) {
        guard let root = layer(), let host else { return }
        let p = t.location(in: host)
        let dot = CAShapeLayer()
        dot.path = UIBezierPath(ovalIn: CGRect(x: -22, y: -22, width: 44, height: 44)).cgPath
        dot.fillColor = UIColor.white.withAlphaComponent(0.35).cgColor
        dot.strokeColor = UIColor.white.withAlphaComponent(0.9).cgColor
        dot.lineWidth = 2
        dot.position = p
        let trail = CAShapeLayer()
        trail.fillColor = nil
        trail.strokeColor = UIColor.systemYellow.withAlphaComponent(0.8).cgColor
        trail.lineWidth = 4
        trail.lineCap = .round
        trail.lineJoin = .round
        root.addSublayer(trail)
        root.addSublayer(dot)
        live[ObjectIdentifier(t)] = Track(start: p, at: Date(), points: [p], dot: dot, trail: trail)
    }

    func moved(_ t: UITouch) {
        guard let host, var tr = live[ObjectIdentifier(t)] else { return }
        let p = t.location(in: host)
        tr.points.append(p)
        CATransaction.begin(); CATransaction.setDisableActions(true)
        tr.dot.position = p
        let path = UIBezierPath()
        path.move(to: tr.points[0])
        for q in tr.points.dropFirst() { path.addLine(to: q) }
        tr.trail.path = path.cgPath
        CATransaction.commit()
        live[ObjectIdentifier(t)] = tr
    }

    func ended(_ t: UITouch, cancelled: Bool) {
        guard let host, let tr = live.removeValue(forKey: ObjectIdentifier(t)) else { return }
        let p = t.location(in: host)
        let dx = p.x - tr.start.x, dy = p.y - tr.start.y
        let dist = hypot(dx, dy)
        let held = Date().timeIntervalSince(tr.at)
        let word: String
        if cancelled { word = "cancelled" }
        else if dist < 10 { word = held > 0.45 ? String(format: "hold %.1fs", held) : "tap" }
        else if held < 0.35 && dist > 40 { word = "swipe " + (abs(dx) > abs(dy) ? (dx > 0 ? "→" : "←") : (dy > 0 ? "↓" : "↑")) }
        else { word = "drag \(Int(dist))pt" }
        label(word, at: p)
        for l in [tr.dot, tr.trail] {
            let fade = CABasicAnimation(keyPath: "opacity")
            fade.fromValue = 1; fade.toValue = 0; fade.duration = 0.6
            l.opacity = 0
            l.add(fade, forKey: "fade")
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.65) { tr.dot.removeFromSuperlayer(); tr.trail.removeFromSuperlayer() }
    }

    private func label(_ s: String, at p: CGPoint) {
        guard let root = overlay?.rootViewController?.view else { return }
        let l = UILabel()
        l.text = " \(s) "
        l.font = .systemFont(ofSize: 13, weight: .bold)
        l.textColor = .black
        l.backgroundColor = UIColor.systemYellow
        l.layer.cornerRadius = 8
        l.layer.masksToBounds = true
        l.sizeToFit()
        l.center = CGPoint(x: min(max(p.x, 50), root.bounds.width - 50), y: max(p.y - 44, 70))
        root.addSubview(l)
        UIView.animate(withDuration: 0.4, delay: 0.7, options: []) { l.alpha = 0; l.transform = .init(translationX: 0, y: -12) } completion: { _ in l.removeFromSuperview() }
    }
}

/// sees every touch in its window and never gets in the way of one
private final class Spy: UIGestureRecognizer {
    weak var watcher: Watcher?
    override init(target: Any?, action: Selector?) {
        super.init(target: target, action: action)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
    }
    convenience init() { self.init(target: nil, action: nil) }
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        MainActor.assumeIsolated { for t in touches { watcher?.began(t) } }
    }
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        MainActor.assumeIsolated { for t in touches { watcher?.moved(t) } }
    }
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        MainActor.assumeIsolated { for t in touches { watcher?.ended(t, cancelled: false) } }
        if numberOfTouches == touches.count { state = .failed }
    }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        MainActor.assumeIsolated { for t in touches { watcher?.ended(t, cancelled: true) } }
        if numberOfTouches == touches.count { state = .failed }
    }
    override func reset() { super.reset() }
}
