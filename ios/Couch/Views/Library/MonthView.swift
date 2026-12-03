// "Your month" (couch Pro): what you watched this month, and a card of it
// to share. From your Simkl history when it's linked, else this device.

import SwiftUI

struct MonthView: View {
    @State private var month = Date()
    @State private var history = History.shared
    @State private var card: Image?
    @State private var making = false
    /// how far the month's page has been pulled sideways (it follows your thumb)
    @State private var pull: CGFloat = 0
    @State private var swiping = false

    private var items: [WatchedTitle] { history.month(month) }
    private var films: Int { items.filter { $0.type == .movie }.count }
    private var shows: Int { items.filter { $0.type == .series }.count }
    /// a rough count: a film's length, or an episode's length for a show
    private var hours: Int {
        let mins = items.reduce(0) { $0 + ($1.minutes ?? ($1.type == .movie ? 110 : 45)) }
        return Int((Double(mins) / 60).rounded())
    }
    private var title: String { month.formatted(.dateTime.month(.wide).year()) }
    private let cols = [GridItem(.adaptive(minimum: 96, maximum: 150), spacing: 10)]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    Button { withAnimation(.snappy) { step(-1) } } label: { Image(systemName: "chevron.left") }
                    Spacer()
                    Text(title).font(.title2.weight(.heavy)).contentTransition(.numericText())
                    Spacer()
                    Button { withAnimation(.snappy) { step(1) } } label: { Image(systemName: "chevron.right") }
                        .disabled(Calendar.current.isDate(month, equalTo: .now, toGranularity: .month))
                }
                .font(.headline)
                HStack(spacing: 10) {
                    stat("\(items.count)", "titles", GameTint.gold)
                    stat("\(films)", films == 1 ? "film" : "films", GameTint.green)
                    stat("\(shows)", shows == 1 ? "show" : "shows", GameTint.violet)
                    stat("~\(hours)", "hours", GameTint.flame)
                }
                Group {
                if items.isEmpty {
                    ContentUnavailableView("Nothing watched yet", systemImage: "calendar",
                                           description: Text(Simkl.shared.connected ? "What you watch shows up here." : "Link Simkl in Settings to bring in your whole history."))
                        .padding(.top, 30)
                } else {
                    LazyVGrid(columns: cols, spacing: 10) {
                        ForEach(items) { w in
                            NavigationLink(value: MetaPreview(id: w.id, type: w.type, name: w.name)) {
                                Art(url: MetaPreview(id: w.id, type: w.type, name: w.name).posterURL)
                                    .aspectRatio(2 / 3, contentMode: .fill)
                                    .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                            }
                            .buttonStyle(PressScale())
                        }
                    }
                    if let card {
                        ShareLink(item: card, preview: SharePreview("My \(title) on couch", image: card)) {
                            Label("Share your month", systemImage: "square.and.arrow.up")
                        }
                        .buttonStyle(PillButton())
                    } else {
                        Button { Task { await makeCard() } } label: {
                            HStack { if making { ProgressView().tint(.black) }; Text(making ? "Making your card" : "Make a card to share") }
                        }
                        .buttonStyle(PillButton())
                        .disabled(making)
                    }
                }
                }
                // the month's page rides your thumb, and a swipe never opens what was under it
                .offset(x: pull)
                .opacity(1 - min(0.6, Double(abs(pull)) / 500))
                .allowsHitTesting(!swiping)
            }
            .padding(Theme.pad)
            .frame(maxWidth: 760)
            .frame(maxWidth: .infinity)
        }
        .background(Theme.bg)
        .simultaneousGesture(DragGesture(minimumDistance: 16)
            .onChanged { v in
                // (from the very edge it's the way back, not a month; and an up-down drag is a scroll)
                guard v.startLocation.x > 28, swiping || abs(v.translation.width) > abs(v.translation.height) * 1.4 else { return }
                swiping = true
                let last = Calendar.current.isDate(month, equalTo: .now, toGranularity: .month)
                // (nothing after this month: it gives a little and no more)
                pull = v.translation.width < 0 && last ? v.translation.width / 4 : v.translation.width
            }
            .onEnded { v in
                guard swiping else { return }
                let w = UIScreen.main.bounds.width
                let far = abs(pull) > 90 || abs(v.predictedEndTranslation.width) > 260
                let d = pull < 0 ? 1 : -1
                let can = !(d > 0 && Calendar.current.isDate(month, equalTo: .now, toGranularity: .month))
                if far && can {
                    // off one side, the next month in from the other
                    withAnimation(.easeIn(duration: 0.16)) { pull = d > 0 ? -w : w }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.16) {
                        withAnimation(.snappy) { step(d) }
                        pull = d > 0 ? w : -w
                        withAnimation(.spring(duration: 0.38, bounce: 0.12)) { pull = 0 }
                    }
                } else {
                    withAnimation(.spring(duration: 0.35, bounce: 0.2)) { pull = 0 }
                }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) { swiping = false }
            })
        .background(EdgeBackOnly())
        .sensoryFeedback(.selection, trigger: month)
        .navigationTitle("Your month")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func stat(_ n: String, _ label: String, _ tint: Color) -> some View {
        VStack(spacing: 2) {
            Text(n).font(.title2.weight(.heavy)).monospacedDigit().foregroundStyle(tint).lineLimit(1).minimumScaleFactor(0.6)
                .contentTransition(.numericText())
            Text(label).font(.caption).foregroundStyle(Theme.dim)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 12)
        .background(tint.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private func step(_ by: Int) {
        if let m = Calendar.current.date(byAdding: .month, value: by, to: month), m <= .now { month = m }
        card = nil
    }

    /// the card needs the posters in hand (a picture can't wait for the network)
    private func makeCard() async {
        making = true
        defer { making = false }
        var posters: [UIImage] = []
        for w in items.prefix(10) {
            guard let u = MetaPreview(id: w.id, type: w.type, name: w.name).posterURL,
                  let (d, _) = try? await Net.session.data(from: u), let img = UIImage(data: d) else { continue }
            posters.append(img)
        }
        let r = ImageRenderer(content: MonthCard(title: title, titles: items.count, films: films, shows: shows, hours: hours,
                                                 posters: posters, name: Account.shared.discord?.name ?? Account.shared.couch?.name ?? ""))
        r.scale = 1
        card = r.uiImage.map { Image(uiImage: $0) }
    }
}

/// The picture: 1200 × 630, like the game's card.
struct MonthCard: View {
    let title: String
    let titles: Int, films: Int, shows: Int, hours: Int
    let posters: [UIImage]
    let name: String

    var body: some View {
        ZStack {
            Color.black
            RoundedRectangle(cornerRadius: 44, style: .continuous)
                .fill(RadialGradient(colors: [Color(red: 0.24, green: 0.17, blue: 0.08), Color(white: 0.05), .black], center: .init(x: 0.2, y: 0.1), startRadius: 0, endRadius: 1100))
                .padding(24)
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 18) {
                    Image("Mark").resizable().scaledToFit().frame(width: 78)
                    Text("my month").font(.system(size: 34, weight: .black))
                    Text(title).font(.system(size: 26, weight: .medium)).opacity(0.5)
                }
                Spacer()
                HStack(alignment: .bottom, spacing: 44) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text("\(titles)").font(.system(size: 170, weight: .black)).tracking(-5).foregroundStyle(GameTint.gold)
                        Text("titles · ~\(hours) hours").font(.system(size: 34, weight: .medium)).opacity(0.6)
                        Text("\(films) film\(films == 1 ? "" : "s") · \(shows) show\(shows == 1 ? "" : "s")").font(.system(size: 28, weight: .medium)).opacity(0.45).padding(.top, 6)
                    }
                    HStack(spacing: -34) {
                        ForEach(Array(posters.prefix(6).enumerated()), id: \.offset) { i, p in
                            Image(uiImage: p).resizable().aspectRatio(2 / 3, contentMode: .fill)
                                .frame(width: 150, height: 225)
                                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                                .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(.black.opacity(0.6), lineWidth: 3))
                                .rotationEffect(.degrees(Double(i - 2) * 3))
                                .zIndex(Double(6 - i))
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .trailing)
                }
                Spacer()
                HStack {
                    Text(name).font(.system(size: 30, weight: .bold))
                    Spacer()
                    Text("midnite couch").font(.system(size: 26, weight: .medium)).opacity(0.45)
                }
            }
            .padding(.horizontal, 72)
            .padding(.vertical, 62)
        }
        .foregroundStyle(.white)
        .frame(width: 1200, height: 630)
        .environment(\.colorScheme, .dark)
    }
}

/// On this page a sideways swipe means something of its own, so going back
/// is from the screen's left edge only (iOS 26 would otherwise take a swipe
/// from anywhere as "back"). Put right again when the page leaves.
private struct EdgeBackOnly: UIViewControllerRepresentable {
    final class Holder: UIViewController {
        private var was: Bool?
        private var swipe: UIGestureRecognizer? {
            guard let nav = navigationController, nav.responds(to: Selector(("interactiveContentPopGestureRecognizer"))) else { return nil }
            return nav.value(forKey: "interactiveContentPopGestureRecognizer") as? UIGestureRecognizer
        }
        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            guard let s = swipe else { return }
            was = s.isEnabled
            s.isEnabled = false
        }
        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            if let was { swipe?.isEnabled = was }
        }
    }
    func makeUIViewController(context: Context) -> Holder { Holder() }
    func updateUIViewController(_ vc: Holder, context: Context) {}
}
