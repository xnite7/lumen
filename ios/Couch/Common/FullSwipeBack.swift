import SwiftUI
import UIKit

/// Swipe right anywhere on a page (not just the left edge) to go back, with the page following your finger.
/// It reuses the system's own back-swipe animation, so it feels exactly like the edge swipe.
/// Rows that scroll sideways (cast, episodes, similar) keep scrolling; once they're back at their start, a swipe right goes back.
final class FullSwipeBack: NSObject, UIGestureRecognizerDelegate {
    private static var key: UInt8 = 0
    private weak var nav: UINavigationController?

    static func install(on nav: UINavigationController) {
        if objc_getAssociatedObject(nav, &key) != nil { return }
        guard let pop = nav.interactivePopGestureRecognizer,
              let targets = pop.value(forKey: "targets") else { return }
        let me = FullSwipeBack()
        me.nav = nav
        let pan = UIPanGestureRecognizer()
        pan.setValue(targets, forKey: "targets")
        pan.delegate = me
        nav.view.addGestureRecognizer(pan)
        objc_setAssociatedObject(nav, &key, me, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    }

    // Only a mostly-sideways swipe to the right, and only when there's a page to go back to.
    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard let nav, nav.viewControllers.count > 1, nav.transitionCoordinator == nil,
              let pan = g as? UIPanGestureRecognizer else { return false }
        let v = pan.velocity(in: pan.view)
        return v.x > 0 && v.x > abs(v.y) * 1.3
    }

    // Leave sliders alone, and sideways rows that can still scroll back.
    func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        var v = touch.view
        while let x = v {
            if x is UISlider || x is UISwitch { return false }
            if let s = x as? UIScrollView, scrollsSideways(s), s.contentOffset.x > -s.adjustedContentInset.left + 1 { return false }
            v = x.superview
        }
        return true
    }

    // Up/down scrolling (and sideways rows at their start) wait a moment for this swipe to decide first.
    func gestureRecognizer(_ g: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool {
        guard let s = other.view as? UIScrollView, other == s.panGestureRecognizer else { return false }
        return !scrollsSideways(s) || s.contentOffset.x <= -s.adjustedContentInset.left + 1
    }

    private func scrollsSideways(_ s: UIScrollView) -> Bool {
        s.contentSize.width > s.bounds.width + 1
    }
}

/// Drop-in: finds the navigation stack it's in and turns the full-page swipe on (once per stack).
struct FullSwipeBackInstaller: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Probe { Probe() }
    func updateUIViewController(_ vc: Probe, context: Context) {}

    final class Probe: UIViewController {
        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            if let nav = navigationController { FullSwipeBack.install(on: nav) }
        }
        override func didMove(toParent parent: UIViewController?) {
            super.didMove(toParent: parent)
            DispatchQueue.main.async { [weak self] in
                if let nav = self?.navigationController { FullSwipeBack.install(on: nav) }
            }
        }
    }
}
