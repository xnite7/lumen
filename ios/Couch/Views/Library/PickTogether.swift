// Pick Together: you and your friends go through the same stack of films, each on your own
// phone or computer and whenever you like. What you all said yes to comes up. (`/v1/match`)

import SwiftUI

struct PickCard: Identifiable, Equatable {
    let id: String
    let meta: MetaPreview
    let about: String
    let facts: String

    init?(_ v: [String: Any]) {
        guard let i = v["id"] as? String, let n = v["name"] as? String else { return nil }
        id = i
        let kind = Kind(rawValue: v["type"] as? String ?? "movie") ?? .movie
        let year = (v["year"] as? String) ?? (v["year"] as? NSNumber)?.stringValue ?? ""
        let rating = (v["rating"] as? String) ?? (v["rating"] as? NSNumber).map { String(format: "%.1f", $0.doubleValue) } ?? ""
        let genres = v["genres"] as? [String] ?? []
        about = v["about"] as? String ?? ""
        meta = MetaPreview(id: i, type: kind, name: n, poster: v["poster"] as? String, background: v["background"] as? String, logo: v["logo"] as? String,
                           description: about, releaseInfo: year, imdbRating: rating, genres: genres)
        var bits: [String] = []
        if kind == .series { bits.append("Series") }
        if !year.isEmpty { bits.append(year) }
        if !rating.isEmpty { bits.append("★ " + rating) }
        if let r = v["runtime"] as? String, !r.isEmpty { bits.append(r) }
        if !genres.isEmpty { bits.append(genres.prefix(2).joined(separator: ", ")) }
        facts = bits.joined(separator: "  ·  ")
    }
    /// (the medium one is soft at this size)
    var bigPoster: URL? { meta.poster.map { $0.replacingOccurrences(of: "/poster/medium/", with: "/poster/big/") }.flatMap(URL.init(string:)) ?? meta.posterURL }
}

struct PickRound: Identifiable {
    struct Person: Identifiable {
        let id: String
        let name: String
        let avatar: String?
        let me: Bool
        let done: Int
    }
    let id: String
    let mine: Bool
    let total: Int
    let waiting: Int
    let left: [PickCard]
    let hits: [PickCard]
    let people: [Person]

    init?(_ v: [String: Any]) {
        guard let i = v["id"] as? String else { return nil }
        id = i
        mine = v["mine"] as? Bool ?? false
        total = max(1, (v["total"] as? NSNumber)?.intValue ?? 40)
        left = (v["left"] as? [[String: Any]] ?? []).compactMap(PickCard.init)
        waiting = (v["waiting"] as? NSNumber)?.intValue ?? left.count
        hits = (v["hits"] as? [[String: Any]] ?? []).compactMap(PickCard.init)
        people = (v["people"] as? [[String: Any]] ?? []).compactMap { p in
            (p["id"] as? String).map { Person(id: $0, name: p["name"] as? String ?? "someone", avatar: p["avatar"] as? String, me: p["me"] as? Bool ?? false, done: (p["done"] as? NSNumber)?.intValue ?? 0) }
        }
    }
    var others: [Person] { people.filter { !$0.me } }
    var names: String { others.map(\.name).joined(separator: ", ") }
}

/// A face, small: their picture, or their letter.
struct SmallFace: View {
    let name: String
    let avatar: String?
    var side: CGFloat = 32
    var body: some View {
        Pic(url: avatar.flatMap(URL.init(string:)), px: 200) { img, _ in
            ZStack {
                Circle().fill(Color(white: 0.22))
                if let img { Image(uiImage: img).resizable().scaledToFill() } else { Text(name.prefix(1).uppercased()).font(.system(size: side * 0.42, weight: .bold)) }
            }
        }
        .frame(width: side, height: side)
        .clipShape(Circle())
    }
}

// MARK: where you start one

struct PickStartView: View {
    /// a friend already chosen (from their page)
    var first: CrewPerson?
    @State private var with: Set<String> = []
    @State private var kind = "movie"
    @State private var genre: String?
    @State private var going: [PickRound] = []
    @State private var starting = false
    @State private var why: String?

    static let genres = ["Action", "Adventure", "Animation", "Comedy", "Crime", "Drama", "Fantasy", "Horror", "Mystery", "Romance", "Sci-Fi", "Thriller", "Family"]

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 28) {
                VStack(alignment: .leading, spacing: 8) {
                    Text("Can't agree on something?").font(.system(size: 30, weight: .bold))
                    Text("You both go through the same stack and say yes or no, whenever you like. What you both want comes up. Nothing either of you has seen is in it.")
                        .font(.subheadline).lineSpacing(2).foregroundStyle(Theme.dim)
                }
                .padding(.horizontal, Theme.pad)
                if !going.isEmpty { goingRow }
                who
                what
            }
            .padding(.vertical, 12)
        }
        // (always there, over the tab bar: you don't scroll to find it)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            go.padding(.top, 22).padding(.bottom, 10)
                .background(LinearGradient(colors: [.clear, Theme.bg.opacity(0.9), Theme.bg], startPoint: .top, endPoint: .bottom).ignoresSafeArea())
        }
        .background(Theme.bg)
        .navigationTitle("Pick Together")
        .navigationBarTitleDisplayMode(.inline)
        .sensoryFeedback(.selection, trigger: with)
        .task {
            if let first { with = [first.id] }
            await Friends.shared.refresh()
            let r = await Crew.shared.ask("GET", "/v1/match").v
            withAnimation(.easeOut(duration: 0.25)) { going = (r?["matches"] as? [[String: Any]] ?? []).compactMap(PickRound.init) }
        }
    }

    private var goingRow: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Going on").font(.rowTitle).padding(.horizontal, Theme.pad)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 12) {
                    ForEach(going) { m in
                        NavigationLink(value: Page.pick(m.id)) { GoingCard(round: m) }.buttonStyle(PressScale()).foregroundStyle(.white)
                    }
                }
                .padding(.horizontal, Theme.pad)
            }
            .scrollClipDisabled()
        }
    }

    private var who: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("With").font(.rowTitle).padding(.horizontal, Theme.pad)
            if Friends.shared.friends.isEmpty {
                HStack {
                    Text("You haven't added anyone yet.").font(.subheadline).foregroundStyle(Theme.dim)
                    Spacer()
                    NavigationLink("Add a Friend", value: Page.friends).font(.subheadline.weight(.semibold))
                }
                .padding(.horizontal, Theme.pad)
            } else {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(alignment: .top, spacing: 14) {
                        ForEach(Friends.shared.friends) { f in friend(f) }
                    }
                    .padding(.horizontal, Theme.pad)
                    .padding(.vertical, 4)
                }
                .scrollClipDisabled()
            }
        }
    }

    private func friend(_ f: Friend) -> some View {
        let on = with.contains(f.id)
        return Button {
            if on { with.remove(f.id) } else if with.count >= 5 { HUD.show("person.2.fill", "Six of you is the most") } else { with.insert(f.id) }
        } label: {
            VStack(spacing: 8) {
                SmallFace(name: f.name, avatar: f.avatar, side: 64)
                    .overlay(alignment: .bottomTrailing) {
                        Image(systemName: "checkmark.circle.fill").font(.system(size: 22)).foregroundStyle(.black, .white)
                            .scaleEffect(on ? 1 : 0.4).opacity(on ? 1 : 0)
                    }
                    .opacity(on || with.isEmpty ? 1 : 0.55)
                Text(f.name).font(.caption.weight(on ? .semibold : .regular)).lineLimit(1).frame(width: 72)
            }
            .animation(.spring(response: 0.3, dampingFraction: 0.75), value: on)
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .accessibilityLabel(f.name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private var what: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("What").font(.rowTitle)
            Picker("What", selection: $kind) {
                Text("Films").tag("movie")
                Text("Shows").tag("series")
                Text("Both").tag("any")
            }
            .pickerStyle(.segmented)
            HStack {
                Text("Kind").foregroundStyle(Theme.dim)
                Spacer()
                Menu {
                    Picker("Kind", selection: $genre) {
                        Text("Anything").tag(String?.none)
                        ForEach(Self.genres, id: \.self) { g in Text(g).tag(String?.some(g)) }
                    }
                } label: {
                    HStack(spacing: 6) {
                        Text(genre ?? "Anything").fontWeight(.semibold)
                        Image(systemName: "chevron.up.chevron.down").font(.caption.weight(.bold)).foregroundStyle(Theme.faint)
                    }
                    .frame(height: 44)
                }
                .foregroundStyle(.white)
            }
            .font(.subheadline)
            .padding(.horizontal, 16)
            .frame(height: 52)
            .background(Theme.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .padding(.horizontal, Theme.pad)
    }

    private var go: some View {
        VStack(spacing: 10) {
            Button {
                start()
            } label: {
                Text(starting ? "Getting the stack…" : "Start").font(.headline).foregroundStyle(.black).frame(maxWidth: .infinity).frame(height: 50)
                    .background(.white, in: Capsule())
            }
            .buttonStyle(PressScale())
            .disabled(with.isEmpty || starting)
            .foregroundStyle(.white)
            .opacity(with.isEmpty ? 0.35 : 1)
            if let why { Text(why).font(.footnote).foregroundStyle(Theme.dim) }
        }
        .padding(.horizontal, Theme.pad)
    }

    private func start() {
        starting = true
        why = nil
        Task {
            var body: [String: Any] = ["with": Array(with), "kind": kind]
            if let genre { body["genre"] = genre }
            let r = await Crew.shared.ask("POST", "/v1/match", body)
            starting = false
            if let m = (r.v?["match"] as? [String: Any]).flatMap(PickRound.init) { Router.shared.push(Page.pick(m.id)) } else { why = r.why ?? "That didn't go through. Try again." }
        }
    }
}

/// One you've already got going: who with, and where it's at, over a picture from it.
private struct GoingCard: View {
    let round: PickRound
    private var line: String {
        switch (round.hits.count, round.waiting) {
        case (0, 0): "Waiting for them"
        case (0, let n): "\(n) left for you"
        case (1, _): "1 match"
        case (let n, _): "\(n) matches"
        }
    }
    var body: some View {
        Art(url: (round.hits.first ?? round.left.first)?.meta.backdropURL)
            .frame(width: 250, height: 140)
            .overlay(LinearGradient(colors: [.black.opacity(0.1), .black.opacity(0.85)], startPoint: .top, endPoint: .bottom))
            .overlay(alignment: .bottomLeading) {
                HStack(spacing: 10) {
                    HStack(spacing: -10) { ForEach(round.others.prefix(3)) { SmallFace(name: $0.name, avatar: $0.avatar, side: 32) } }
                    VStack(alignment: .leading, spacing: 1) {
                        Text(round.names).font(.subheadline.weight(.semibold)).lineLimit(1)
                        Text(line).font(.caption).foregroundStyle(.white.opacity(0.8))
                    }
                }
                .padding(12)
            }
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}

// MARK: the stack

@MainActor @Observable
final class PickStack {
    let id: String
    var round: PickRound?
    var left: [PickCard] = []
    var last: (card: PickCard, yes: Bool)?
    var hit: PickCard?
    var over = false
    private var said: [String: Bool] = [:]
    private var sending = false

    init(_ id: String) { self.id = id }

    func load() async {
        let r = await Crew.shared.ask("GET", "/v1/match/\(id)")
        if let m = (r.v?["match"] as? [String: Any]).flatMap(PickRound.init) { heard(m) } else if round == nil { over = true }
    }
    private func heard(_ m: PickRound) {
        round = m
        // (what you've just said and hasn't gone over yet stays said)
        let fresh = m.left.filter { said[$0.id] == nil }
        if left.map(\.id) != fresh.map(\.id) { left = fresh }
    }
    func answer(_ yes: Bool) {
        guard hit == nil, !left.isEmpty else { return }
        let c = left.removeFirst()
        last = (c, yes)
        said[c.id] = yes
        send()
    }
    func undo() {
        guard let l = last else { return }
        last = nil
        said[l.card.id] = nil
        left.insert(l.card, at: 0)
    }
    /// what you've said goes over in one go, a moment after (a quick run of answers is one message)
    private func send() {
        guard !sending else { return }
        sending = true
        Task {
            defer { sending = false }
            var misses = 0
            while !over, misses < 5 {
                try? await Task.sleep(for: .milliseconds(650 * (misses + 1)))
                let now = said
                if now.isEmpty { return }
                let r = await Crew.shared.ask("POST", "/v1/match/\(id)", ["answers": now])
                guard let v = r.v else {
                    if r.why?.contains("over") == true { over = true }
                    misses += 1
                    continue
                }
                misses = 0
                for (k, y) in now where said[k] == y { said[k] = nil }
                if let h = (v["hit"] as? [[String: Any]])?.first.flatMap(PickCard.init) { hit = h }
                if let m = (v["match"] as? [String: Any]).flatMap(PickRound.init) { heard(m) }
            }
        }
    }
    func end() async { _ = await Crew.shared.ask("DELETE", "/v1/match/\(id)") }
}

struct PickView: View {
    @State private var stack: PickStack
    @State private var drag: CGSize = .zero
    /// the one that's just been thrown, on its way out
    @State private var thrown: (card: PickCard, x: CGFloat)?
    @State private var showHits = false
    @State private var party: MetaPreview?
    @State private var ending = false
    @State private var buzz = 0
    @Environment(\.dismiss) private var dismiss

    init(id: String) { _stack = State(initialValue: PickStack(id)) }

    var body: some View {
        GeometryReader { g in
            Group {
                if stack.over { gone } else if let r = stack.round { page(r, g.size) } else { CouchLoader().frame(maxWidth: .infinity, maxHeight: .infinity) }
            }
        }
        .background(Theme.bg)
        .overlay { if let h = stack.hit { hitPage(h) } }
        .animation(.easeOut(duration: 0.3), value: stack.hit)
        .navigationTitle(stack.round.map { $0.names.isEmpty ? "Pick Together" : "With \($0.names)" } ?? "Pick Together")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { tools }
        .toolbar(stack.hit == nil ? .visible : .hidden, for: .navigationBar)
        .sensoryFeedback(.impact(weight: .light), trigger: buzz)
        .sensoryFeedback(.success, trigger: stack.hit) { _, n in n != nil }
        .sheet(isPresented: $showHits) { PickHits(cards: stack.round?.hits ?? [], many: (stack.round?.people.count ?? 2) > 2) }
        .sheet(item: $party) { PartySheet(meta: $0) }
        .confirmationDialog("End this one?", isPresented: $ending, titleVisibility: .visible) {
            Button("End It", role: .destructive) { Task { await stack.end(); dismiss() } }
        } message: {
            Text(stack.round?.mine == true ? "It ends for everyone in it." : "You leave it. The others can carry on.")
        }
        .task {
            // (what they've said since comes in while you're here)
            while !Task.isCancelled, !stack.over {
                await stack.load()
                try? await Task.sleep(for: .seconds(8))
            }
        }
    }

    @ToolbarContentBuilder private var tools: some ToolbarContent {
        if let n = stack.round?.hits.count, n > 0 {
            ToolbarItem(placement: .topBarTrailing) {
                Button { showHits = true } label: { Label("\(n)", systemImage: "heart.fill").labelStyle(.titleAndIcon).monospacedDigit() }
                    .accessibilityLabel(n == 1 ? "1 match" : "\(n) matches")
            }
        }
        ToolbarItem(placement: .topBarTrailing) {
            Menu {
                Button("End This One", systemImage: "xmark", role: .destructive) { ending = true }
            } label: { Image(systemName: "ellipsis") }
            .accessibilityLabel("More")
        }
    }

    private var gone: some View {
        ContentUnavailableView {
            Label("This one's over", systemImage: "rectangle.stack")
        } actions: {
            Button("Start Another") { dismiss() }.buttonStyle(.bordered).tint(.white)
        }
    }

    // MARK: the cards

    private func page(_ r: PickRound, _ size: CGSize) -> some View {
        let h = max(200, min(size.height - 290, (size.width - 64) * 1.5))
        return VStack(spacing: 0) {
            progress(r).padding(.top, 6)
            Spacer(minLength: 10)
            if stack.left.isEmpty {
                done(r)
            } else {
                cards(CGSize(width: h / 1.5, height: h))
                words.padding(.top, 16)
            }
            Spacer(minLength: 10)
            if !stack.left.isEmpty || stack.last != nil { buttons.padding(.bottom, 10) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    /// everybody, with how far they are as a ring round their face
    private func progress(_ r: PickRound) -> some View {
        HStack(spacing: 18) {
            ForEach(r.people) { p in
                let n = p.me ? r.total - stack.left.count : p.done
                HStack(spacing: 8) {
                    SmallFace(name: p.name, avatar: p.avatar, side: 28)
                        .padding(4)
                        .overlay {
                            Circle().stroke(.white.opacity(0.16), lineWidth: 2)
                            Circle().trim(from: 0, to: CGFloat(n) / CGFloat(r.total)).stroke(.white, style: StrokeStyle(lineWidth: 2, lineCap: .round)).rotationEffect(.degrees(-90))
                                .animation(.spring(response: 0.5, dampingFraction: 1), value: n)
                        }
                    if r.people.count < 4 {
                        Text(n >= r.total ? "done" : "\(n) of \(r.total)").font(.caption).monospacedDigit().foregroundStyle(Theme.dim)
                    }
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("\(p.me ? "You" : p.name): \(n) of \(r.total)")
            }
        }
    }

    private func cards(_ s: CGSize) -> some View {
        ZStack {
            // the next two, waiting behind
            ForEach(Array(stack.left.prefix(3).enumerated()).reversed(), id: \.element.id) { i, c in
                let near = min(1, abs(drag.width) / 160)
                let deep = max(0, CGFloat(i) - (i > 0 ? near : 0))
                poster(c, s)
                    .overlay { if i == 0 { verdict } }
                    .scaleEffect(1 - deep * 0.05)
                    .offset(y: deep * 13)
                    .brightness(-0.16 * Double(deep))
                    .offset(i == 0 ? CGSize(width: drag.width, height: drag.height * 0.25) : .zero)
                    .rotationEffect(.degrees(i == 0 ? Double(drag.width) / 22 : 0), anchor: .bottom)
                    .opacity(i == 2 ? Double(near) : 1)
                    .allowsHitTesting(i == 0)
                    .onTapGesture { Router.shared.open(c.meta) }
                    .gesture(swipe(s))
                    .accessibilityLabel(c.meta.name)
            }
            if let t = thrown { poster(t.card, s).modifier(Thrown(x: t.x)).id(t.card.id + "gone").allowsHitTesting(false) }
        }
        .frame(width: s.width, height: s.height)
    }

    private func poster(_ c: PickCard, _ s: CGSize) -> some View {
        Art(url: c.bigPoster, fallback: c.meta.posterURL, px: 1400)
            .frame(width: s.width, height: s.height)
            .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
            .shadow(color: .black.opacity(0.5), radius: 18, y: 10)
    }

    /// which way it's going, as you pull it
    private var verdict: some View {
        let d = drag.width
        return Image(systemName: d > 0 ? "heart.fill" : "xmark")
            .font(.system(size: 54, weight: .bold))
            .foregroundStyle(.white)
            .shadow(color: .black.opacity(0.5), radius: 12)
            .opacity(min(1, max(0, (abs(d) - 24) / 90)))
    }

    private func swipe(_ s: CGSize) -> some Gesture {
        DragGesture(minimumDistance: 8)
            .onChanged { drag = $0.translation }
            .onEnded { e in
                let x = e.translation.width, to = e.predictedEndTranslation.width
                if abs(x) > 96 || abs(to) > 260, x * to >= 0 { say(x > 0) } else { withAnimation(.spring(response: 0.38, dampingFraction: 0.72)) { drag = .zero } }
            }
    }

    private func say(_ yes: Bool) {
        guard let c = stack.left.first else { return }
        thrown = (c, drag.width == 0 ? (yes ? 1 : -1) : drag.width)
        drag = .zero
        withAnimation(.spring(response: 0.36, dampingFraction: 0.82)) { stack.answer(yes) }
        buzz += 1
        let id = c.id
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { if thrown?.card.id == id { thrown = nil } }
    }

    private var words: some View {
        VStack(spacing: 5) {
            if let c = stack.left.first {
                Text(c.meta.name).font(.title3.weight(.bold)).lineLimit(1).minimumScaleFactor(0.7)
                Text(c.facts).font(.footnote).foregroundStyle(Theme.dim).lineLimit(1)
                Text(c.about).font(.footnote).foregroundStyle(.white.opacity(0.8)).lineLimit(2).multilineTextAlignment(.center).padding(.top, 2)
            }
        }
        .padding(.horizontal, 28)
        .frame(height: 88, alignment: .top)
    }

    private var buttons: some View {
        HStack(spacing: 26) {
            round("xmark", 62, "No") { say(false) }.disabled(stack.left.isEmpty).opacity(stack.left.isEmpty ? 0.3 : 1)
            round("arrow.uturn.backward", 46, "Take that back") { withAnimation(.spring(response: 0.36, dampingFraction: 0.8)) { stack.undo() } }
                .disabled(stack.last == nil).opacity(stack.last == nil ? 0.3 : 1)
            round("heart.fill", 62, "Yes") { say(true) }.disabled(stack.left.isEmpty).opacity(stack.left.isEmpty ? 0.3 : 1)
        }
    }
    private func round(_ symbol: String, _ side: CGFloat, _ says: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Image(systemName: symbol).font(.system(size: side * 0.36, weight: .bold)).frame(width: side, height: side)
                .background(Theme.card, in: Circle())
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .accessibilityLabel(says)
    }

    /// through the whole stack
    private func done(_ r: PickRound) -> some View {
        let waiting = r.others.contains { $0.done < r.total }
        return VStack(spacing: 14) {
            Text(r.hits.isEmpty && !waiting ? "Nothing you both want" : "That's the lot").font(.title2.weight(.bold))
            Text(waiting ? "You'll hear when they've picked something you want too." : r.hits.isEmpty ? "Tough crowd. Another stack might do it." : "Now one of these, and you're set.")
                .font(.subheadline).foregroundStyle(Theme.dim).multilineTextAlignment(.center)
            if !r.hits.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 12) { ForEach(r.hits) { PosterCard(meta: $0.meta) } }.padding(.horizontal, Theme.pad)
                }
                .padding(.top, 8)
            }
        }
        .padding(.horizontal, r.hits.isEmpty ? 40 : 0)
    }

    // MARK: you both want this

    private func hitPage(_ c: PickCard) -> some View {
        let people = stack.round?.people ?? []
        return ZStack {
            Art(url: c.meta.backdropURL, fallback: c.meta.posterURL, px: 900).blur(radius: 40).overlay(Color.black.opacity(0.62)).ignoresSafeArea()
            VStack(spacing: 0) {
                Spacer()
                HitPoster(card: c)
                HStack(spacing: -12) { ForEach(people.prefix(6)) { SmallFace(name: $0.name, avatar: $0.avatar, side: 48).overlay(Circle().stroke(.black, lineWidth: 3)) } }
                    .padding(.top, -24)
                Text(people.count > 2 ? "You all want this one" : "You both want this one").font(.title2.weight(.bold)).padding(.top, 14)
                Text(c.meta.name).font(.subheadline).foregroundStyle(.white.opacity(0.75)).padding(.top, 3)
                Spacer()
                VStack(spacing: 10) {
                    Button { party = c.meta } label: { Text("Plan It Together").font(.headline).foregroundStyle(.black).frame(maxWidth: .infinity).frame(height: 50).background(.white, in: Capsule()) }
                    HStack(spacing: 10) {
                        second("Open") { stack.hit = nil; Router.shared.open(c.meta) }
                        second("Keep Going") { stack.hit = nil }
                    }
                }
                .buttonStyle(PressScale())
                .foregroundStyle(.white)
                .padding(.horizontal, 28)
                .padding(.bottom, 80)
            }
        }
        .transition(.opacity)
    }
    private func second(_ t: String, _ act: @escaping () -> Void) -> some View {
        Button(action: act) { Text(t).font(.headline).frame(maxWidth: .infinity).frame(height: 50).background(.white.opacity(0.14), in: Capsule()) }
    }
}

/// The card you've said something about, flying off the way it was going.
private struct Thrown: ViewModifier {
    let x: CGFloat
    @State private var out = false
    func body(content: Content) -> some View {
        let side: CGFloat = x > 0 ? 1 : -1
        content
            .offset(x: out ? side * 620 : (abs(x) > 1 ? x : 0), y: out ? 40 : 0)
            .rotationEffect(.degrees(out ? Double(side) * 24 : (abs(x) > 1 ? Double(x) / 22 : 0)), anchor: .bottom)
            .onAppear { withAnimation(.easeOut(duration: 0.42)) { out = true } }
    }
}

private struct HitPoster: View {
    let card: PickCard
    @State private var up = false
    var body: some View {
        Art(url: card.bigPoster, fallback: card.meta.posterURL, px: 1400)
            .frame(width: 220, height: 330)
            .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
            .shadow(color: .black.opacity(0.6), radius: 26, y: 14)
            .offset(y: up ? 0 : 60)
            .opacity(up ? 1 : 0)
            .onAppear { withAnimation(.spring(response: 0.6, dampingFraction: 0.78)) { up = true } }
    }
}

/// What you've all said yes to so far.
private struct PickHits: View {
    let cards: [PickCard]
    let many: Bool
    @Environment(\.dismiss) private var dismiss
    var body: some View {
        NavigationStack {
            ScrollView {
                LazyVStack(spacing: 10) {
                    ForEach(cards) { c in
                        Button {
                            dismiss()
                            Router.shared.open(c.meta)
                        } label: {
                            HStack(spacing: 14) {
                                Art(url: c.meta.posterURL).frame(width: 60, height: 90).clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                                VStack(alignment: .leading, spacing: 4) {
                                    Text(c.meta.name).font(.headline).multilineTextAlignment(.leading)
                                    Text(c.facts).font(.footnote).foregroundStyle(Theme.dim).lineLimit(2).multilineTextAlignment(.leading)
                                }
                                Spacer(minLength: 0)
                            }
                            .padding(10)
                            .background(Theme.card, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                        }
                        .buttonStyle(PressScale())
                        .foregroundStyle(.white)
                    }
                }
                .padding(Theme.pad)
            }
            .navigationTitle(many ? "You all want" : "You both want")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .presentationDetents([.medium, .large])
        .preferredColorScheme(.dark)
    }
}

/// My couch's way in.
struct PickTile: View {
    var body: some View {
        NavigationLink(value: Page.pick(nil)) {
            HStack(spacing: 12) {
                Image(systemName: "rectangle.stack.fill").font(.system(size: 18, weight: .semibold)).frame(width: 30)
                VStack(alignment: .leading, spacing: 1) {
                    Text("Pick Together").font(.headline)
                    Text("Find something you both want to watch").font(.footnote).foregroundStyle(Theme.dim)
                }
                Spacer()
                Image(systemName: "chevron.right").font(.footnote.weight(.bold)).foregroundStyle(Theme.faint)
            }
            .padding(14)
            .background(Theme.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
    }
}
