// Moments: an emoji or a few words left at a second of a film. A friend who watches it
// later gets them when they reach that second, and you get theirs. Only people who've
// added each other ever see them (the server only opens your friends' drawers).

import SwiftUI
import UIKit

struct LeftMoment: Identifiable, Equatable {
    let id: String
    let at: Double
    let emoji: String
    let text: String
    let name: String
    let avatar: String?
    let mine: Bool

    init?(_ v: [String: Any], mine: Bool? = nil, name: String? = nil, avatar: String? = nil) {
        guard let n = v["n"] as? String, let t = (v["at"] as? NSNumber)?.doubleValue else { return nil }
        id = n
        at = t
        emoji = v["emoji"] as? String ?? ""
        text = v["text"] as? String ?? ""
        self.name = name ?? v["name"] as? String ?? "someone"
        self.avatar = avatar ?? v["avatar"] as? String
        self.mine = mine ?? (v["mine"] as? Bool ?? false)
    }
}

@MainActor
final class Moments {
    static let shared = Moments()
    static let emoji = ["😂", "😭", "😱", "🔥", "❤️", "👀", "💀", "🍿", "👏", "🤯"]

    /// what friends left comes up as you watch (Settings)
    static var on: Bool {
        get { UserDefaults.standard.object(forKey: "moments.on") as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: "moments.on") }
    }

    private(set) var video = ""
    private(set) var list: [LeftMoment] = []
    private var last = 0.0
    /// the faces over the bar changed
    var changed: () -> Void = {}
    /// one's been reached (or just left: `true`)
    var show: (LeftMoment, Bool) -> Void = { _, _ in }

    private func path(_ v: String) -> String {
        "/v1/moments/" + (v.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? v)
    }

    /// `again`: the player's just opened (the same film too: somebody may have left something since)
    func open(_ v: String, again: Bool = false) {
        guard again || v != video else { return }
        video = v
        list = []
        last = 0
        changed()
        guard v.hasPrefix("tt") || v.hasPrefix("kitsu") else { return }
        Task {
            let r = await Crew.shared.ask("GET", path(v)).v
            guard video == v else { return }
            list = (r?["moments"] as? [[String: Any]] ?? []).compactMap { LeftMoment($0) }
            changed()
        }
    }

    /// The film's moved on. A jump isn't watching: nothing it passes over comes up.
    func tick(_ pos: Double, speed: Double) {
        let from = last
        last = pos
        guard Self.on, pos > from, pos - from < 3 * max(1, speed) else { return }
        for m in list.filter({ !$0.mine && $0.at > from && $0.at <= pos }).prefix(4) { show(m, false) }
    }

    /// Leave one here. Returns what went wrong, if something did.
    func leave(at: Double, emoji: String = "", text: String = "") async -> String? {
        let v = video
        let r = await Crew.shared.ask("POST", path(v), ["at": at, "emoji": emoji, "text": text])
        guard let m = (r.v?["moment"] as? [String: Any]).flatMap({
            LeftMoment($0, mine: true, name: Account.shared.displayName ?? "You", avatar: Crew.shared.ownPicture ?? Account.shared.avatar)
        }) else { return r.why ?? "That didn't go through" }
        if video == v {
            list = (list.filter { $0.id != m.id } + [m]).sorted { $0.at < $1.at }
            changed()
            show(m, true)
        }
        return nil
    }

    func undo(_ m: LeftMoment) {
        list.removeAll { $0.id == m.id }
        changed()
        let p = path(video) + "/" + m.id
        Task { _ = await Crew.shared.ask("DELETE", p) }
    }

    /// "Alia left 3 moments in here for you", for a title's page (nil: nobody did)
    struct Waiting: Equatable {
        let faces: [CrewPerson]
        let words: String
    }
    static func waiting(_ id: String) async -> Waiting? {
        guard on, id.hasPrefix("tt"), let r = await Crew.shared.ask("GET", "/v1/moments/of/\(id)").v else { return nil }
        let people = (r["people"] as? [[String: Any]] ?? []).compactMap { p in
            (p["id"] as? String).map { CrewPerson(id: $0, name: p["name"] as? String ?? "someone", avatar: p["avatar"] as? String) }
        }
        let n = (r["total"] as? NSNumber)?.intValue ?? 0
        guard n > 0, let first = people.first else { return nil }
        let who = people.count == 1 ? first.name : people.count == 2 ? "\(first.name) and \(people[1].name)" : "\(first.name) and \(people.count - 1) others"
        return Waiting(faces: Array(people.prefix(4)), words: "\(who) left \(n == 1 ? "a moment" : "\(n) moments") in here for you")
    }
}

/// A face for the player's own (UIKit) controls: their picture, or their letter on a quiet colour.
final class FaceView: UIView {
    private let letter = UILabel()
    private let picture = UIImageView()

    init(name: String, avatar: String?, side: CGFloat) {
        super.init(frame: CGRect(x: 0, y: 0, width: side, height: side))
        let colours: [UInt32] = [0x5b4a8a, 0x8a4a3f, 0x2f6d86, 0x86486a, 0x2f7a5a, 0x5d6470, 0x7a6330]
        let c = colours[name.utf8.reduce(7) { ($0 &* 31 &+ Int($1)) & 0xffff } % colours.count]
        backgroundColor = UIColor(red: CGFloat(c >> 16 & 255) / 255, green: CGFloat(c >> 8 & 255) / 255, blue: CGFloat(c & 255) / 255, alpha: 1)
        layer.cornerRadius = side / 2
        clipsToBounds = true
        letter.text = String(name.prefix(1)).uppercased()
        letter.font = .systemFont(ofSize: side * 0.45, weight: .bold)
        letter.textColor = .white
        letter.textAlignment = .center
        letter.frame = bounds
        letter.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(letter)
        picture.contentMode = .scaleAspectFill
        picture.frame = bounds
        picture.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        addSubview(picture)
        if let u = avatar.flatMap(URL.init(string:)) {
            Task { @MainActor [weak self] in
                let i = await Pictures.shared.image(u, px: 120)
                self?.picture.image = i
            }
        }
    }
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }
}

/// The faces over the seek bar, each at its second. (Just to look at: the bar underneath keeps its touches.)
final class MomentMarks: UIView {
    private var spots: [(at: Double, view: UIView)] = []
    var duration = 0.0 { didSet { if duration != oldValue { setNeedsLayout() } } }
    static let side: CGFloat = 18

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
    }
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    func set(_ list: [LeftMoment]) {
        spots.forEach { $0.view.removeFromSuperview() }
        spots = list.map { m in
            let v = FaceView(name: m.name, avatar: m.avatar, side: Self.side)
            addSubview(v)
            return (m.at, v)
        }
        setNeedsLayout()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        var lastX = -CGFloat.infinity
        for s in spots {
            let x = duration > 0 ? CGFloat(s.at / duration) * bounds.width : -1
            // (ones too close together share a spot; past the end isn't shown)
            let ok = x >= 0 && x <= bounds.width && x - lastX >= Self.side * 0.9
            s.view.isHidden = !ok
            guard ok else { continue }
            s.view.center = CGPoint(x: x, y: bounds.midY)
            lastX = x
        }
    }
}

/// What somebody left, coming up at the bottom left as you reach it.
final class MomentBubble: UIView {
    init(_ m: LeftMoment, left: Bool, undo: @escaping () -> Void) {
        super.init(frame: .zero)
        backgroundColor = UIColor(white: 0.08, alpha: 0.86)
        layer.cornerRadius = 23
        layer.cornerCurve = .continuous
        let face = FaceView(name: m.name, avatar: m.avatar, side: 30)
        face.widthAnchor.constraint(equalToConstant: 30).isActive = true
        face.heightAnchor.constraint(equalToConstant: 30).isActive = true
        let who = UILabel()
        who.text = left ? "Your friends get this at \(PlayerPanels.clock(m.at))" : m.name
        who.font = .systemFont(ofSize: 12, weight: .medium)
        who.textColor = UIColor.white.withAlphaComponent(0.62)
        let words = UIStackView(arrangedSubviews: [who])
        words.axis = .vertical
        words.spacing = 1
        if !m.text.isEmpty {
            let t = UILabel()
            t.text = m.text
            t.font = .systemFont(ofSize: 16, weight: .medium)
            t.textColor = .white
            t.numberOfLines = 2
            words.addArrangedSubview(t)
        }
        let row = UIStackView(arrangedSubviews: [face, words])
        row.alignment = .center
        row.spacing = 10
        if !m.emoji.isEmpty {
            let e = UILabel()
            e.text = m.emoji
            e.font = .systemFont(ofSize: 26)
            e.setContentCompressionResistancePriority(.required, for: .horizontal)
            row.addArrangedSubview(e)
        }
        if left {
            let b = UIButton(type: .system, primaryAction: UIAction(title: "Undo") { _ in undo() })
            b.titleLabel?.font = .systemFont(ofSize: 14, weight: .semibold)
            b.tintColor = UIColor.white.withAlphaComponent(0.7)
            b.setContentCompressionResistancePriority(.required, for: .horizontal)
            row.addArrangedSubview(b)
        } else {
            isUserInteractionEnabled = false
        }
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 8),
            row.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -16),
            row.topAnchor.constraint(equalTo: topAnchor, constant: 8),
            row.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -8),
            widthAnchor.constraint(lessThanOrEqualToConstant: 380),
        ])
        isAccessibilityElement = !left
        accessibilityLabel = "\(m.name) left \(m.text.isEmpty ? m.emoji : m.text)"
    }
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }
}

/// The panel you leave one from: a row of emoji, or a few words.
struct MomentPanel: View {
    let model: PlayerPanels
    @State private var words = ""
    @FocusState private var typing: Bool

    private func send() {
        let t = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return }
        typing = false
        model.leaveMoment("", String(t.prefix(120)))
    }

    private var emojis: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(Moments.emoji, id: \.self) { e in
                    Button { model.leaveMoment(e, "") } label: {
                        Text(e).font(.system(size: 34)).frame(width: 54, height: 54)
                    }
                    .buttonStyle(PressScale())
                    .accessibilityLabel("Leave \(e)")
                }
            }
            .padding(.horizontal, 20)
        }
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
    }

    private var field: some View {
        HStack(spacing: 10) {
            TextField("Or a few words…", text: $words)
                .focused($typing)
                .submitLabel(.send)
                .onSubmit(send)
                .font(.system(size: 17))
                .padding(.horizontal, 16)
                .frame(height: 46)
                .background(.white.opacity(0.1), in: Capsule())
            Button(action: send) {
                Image(systemName: "arrow.up").font(.system(size: 17, weight: .bold)).foregroundStyle(.black)
                    .frame(width: 46, height: 46).background(.white, in: Circle())
            }
            .buttonStyle(PressScale())
            .opacity(words.isEmpty ? 0.35 : 1)
            .accessibilityLabel("Leave it")
        }
        .padding(.horizontal, 20)
    }

    var body: some View {
        VStack(spacing: 0) {
            Color.clear.contentShape(Rectangle()).onTapGesture { model.close() }
            VStack(spacing: 14) {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Leave a moment").font(.system(size: 20, weight: .bold))
                        Text("Your friends get it when they reach \(PlayerPanels.clock(model.momentAt))").font(.system(size: 14)).foregroundStyle(.white.opacity(0.6))
                    }
                    Spacer(minLength: 0)
                    Button { model.close() } label: {
                        Image(systemName: "xmark").font(.system(size: 15, weight: .semibold)).frame(width: 40, height: 40).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Close")
                }
                .padding(.horizontal, 20)
                emojis
                field
            }
            .frame(maxWidth: 640)
            .padding(.vertical, 18)
            .frame(maxWidth: .infinity)
            .background(Color(white: 0.07).opacity(0.97).ignoresSafeArea())
        }
    }
}
