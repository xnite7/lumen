// Clips: a famous scene from one title after another, swiped up like reels,
// to find something to watch. Each page is the scene (from ClipCafe, kept on
// couch's side), the title's logo, and Play / Save / the title's page.
// (couch Pro, like scene previews.) The scenes game is the button at the top.

import SwiftUI

struct ClipsFeedView: View {
    @State private var items: [MetaPreview] = []
    @State private var current: String?
    @State private var loading = true
    @State private var account = Account.shared
    @State private var router = Router.shared
    @State private var sound = ClipSound.shared
    @State private var filling = false

    private var nameText: some View {
        Text("Clips").font(.title2.weight(.bold)).foregroundStyle(.white)
            .shadow(color: .black.opacity(0.5), radius: 6)
            .fixedSize()
            .allowsHitTesting(false)
    }

    /// the page's name in the bar itself, so it sits on the buttons' line
    /// (without the glass capsule a bar item gets on iOS 26)
    @ToolbarContentBuilder private var pageName: some ToolbarContent {
        if #available(iOS 26.0, *) {
            ToolbarItem(placement: .topBarLeading) { nameText }.sharedBackgroundVisibility(.hidden)
        } else {
            ToolbarItem(placement: .topBarLeading) { nameText }
        }
    }

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if !account.pro {
                ContentUnavailableView {
                    Label("Clips", systemImage: "play.rectangle.on.rectangle.fill")
                } description: {
                    Text("Flick through famous scenes to find what to watch next. Part of couch Pro.")
                } actions: {
                    Button("See couch Pro") { router.paywall = true }.buttonStyle(.borderedProminent).tint(.white).foregroundStyle(.black)
                }
            } else if items.isEmpty {
                if loading { CouchLoader() } else {
                    ContentUnavailableView("No clips right now", systemImage: "film", description: Text("Try again in a little while."))
                }
            } else {
                ScrollView(.vertical, showsIndicators: false) {
                    LazyVStack(spacing: 0) {
                        let at = items.firstIndex { $0.id == current } ?? 0
                        ForEach(Array(items.enumerated()), id: \.element.id) { i, m in
                            ReelPage(meta: m, active: current == m.id && router.tab == .play && router.clips.isEmpty && !Playback.shared.isOpen && !router.searching,
                                     near: (i > at && i <= at + 3) || i == at - 1)
                                .containerRelativeFrame([.horizontal, .vertical])
                                .id(m.id)
                        }
                    }
                    .scrollTargetLayout()
                }
                .scrollTargetBehavior(.paging)
                .scrollPosition(id: $current)
                .ignoresSafeArea()
            }
        }
        // (no bar up here: the scene has the whole screen)
        .toolbar(.hidden, for: .navigationBar)
        .preferredColorScheme(.dark)
        .task(id: account.pro) { await load() }
        .onAppear {
            // (a link to the game lands on this tab: go on into it)
            if router.wantsPlay, router.clips.isEmpty { router.clips.append(Page.game) }
        }
        .onChange(of: router.wantsPlay) { _, w in if w, router.clips.isEmpty { router.clips.append(Page.game) } }
        // the next two scenes fetched onto the phone as soon as the list is in
        .onChange(of: items.first?.id) { _, _ in
            let first = Array(items.dropFirst().prefix(2))
            Task { for m in first { await ClipFiles.shared.prefetch(m) } }
        }
        .onChange(of: current) { _, id in
            if let id, !Kept.shown.contains(id) { Kept.shown.append(id) }
            // and always the next two after the one you're on
            if let id, let i = items.firstIndex(where: { $0.id == id }) {
                let ahead = Array(items.dropFirst(i + 1).prefix(2))
                Task { for m in ahead { await ClipFiles.shared.prefetch(m) } }
            }
            // near the end: more
            if let id, let i = items.firstIndex(where: { $0.id == id }), i >= items.count - 3 { Task { await load(more: true) } }
        }
    }

    /// what's been looked at for a scene already (with or without one)
    @State private var tried: Set<String> = []
    @State private var pool: [MetaPreview] = []

    /// Titles found to have a scene, kept between launches (so the tab opens on
    /// one at once), and what was shown lately (so it isn't the same few again).
    enum Kept {
        static var file: URL { FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("clips-good.json") }
        static func good() -> [MetaPreview] { (try? JSONDecoder().decode([MetaPreview].self, from: Data(contentsOf: file))) ?? [] }
        static func add(_ m: MetaPreview) {
            var l = good()
            guard !l.contains(where: { $0.id == m.id }) else { return }
            l.append(m)
            if let d = try? JSONEncoder().encode(Array(l.suffix(600))) { try? d.write(to: file, options: .atomic) }
        }
        static func drop(_ id: String) {
            let l = good().filter { $0.id != id }
            if let d = try? JSONEncoder().encode(l) { try? d.write(to: file, options: .atomic) }
        }
        /// The first few pages, picked ahead (and their pictures and scenes fetched) so the tab opens on a picture, not black.
        static var next: [String] {
            get { UserDefaults.standard.stringArray(forKey: "clips.next") ?? [] }
            set { UserDefaults.standard.set(newValue, forKey: "clips.next") }
        }
        static func order() -> [MetaPreview] {
            let lately = Set(shown)
            let good = Kept.good().shuffled()
            return good.filter { !lately.contains($0.id) } + good.filter { lately.contains($0.id) }
        }
        @MainActor static func warm() async {
            let first = Array(order().prefix(5))
            guard !first.isEmpty else { return }
            next = first.map(\.id)
            for m in first.prefix(3) {
                async let x: Void = { _ = await TitleExtras.shared.get(m) }()
                async let p: Void = { if let u = m.posterURL { _ = await Pictures.shared.image(u, px: 300) } }()
                // (the scene itself, kept on the phone: the tab opens on it playing)
                async let c: Void = { await ClipFiles.shared.prefetch(m) }()
                _ = await (x, p, c)
                let k = TitleExtras.shared.peek(m.id)
                if let tall = k?.tall.flatMap(URL.init(string:)) { _ = await Pictures.shared.image(tall, px: 1400) }
                else if let wide = k?.backdrop.flatMap(URL.init(string:)) ?? m.backdropURL { _ = await Pictures.shared.image(wide, px: 1400) }
            }
        }
        static var shown: [String] {
            get { UserDefaults.standard.stringArray(forKey: "clips.shown") ?? [] }
            set { UserDefaults.standard.set(Array(newValue.suffix(200)), forKey: "clips.shown") }
        }
    }

    /// The feed. It opens at once on titles already known to have a scene
    /// (ones you haven't been shown lately first), while more are looked for
    /// in the background: what's trending and the Top 10s where you are, the
    /// couch's own list of famous scenes, and the popular films and series
    /// well past the first page, all shuffled. Only titles that really have
    /// a scene get a page.
    private func load(more: Bool = false) async {
        guard account.pro, more || items.isEmpty, !filling else { return }
        filling = true
        loading = items.isEmpty
        defer { loading = false; filling = false }
        if items.isEmpty {
            // (the ones picked ahead and already fetched come first)
            let ahead = Kept.next
            var first = Kept.order()
            if !ahead.isEmpty {
                let pos = Dictionary(uniqueKeysWithValues: ahead.enumerated().map { ($1, $0) })
                first.sort { (pos[$0.id] ?? 99) < (pos[$1.id] ?? 99) }
                Kept.next = []
            }
            for m in first.prefix(5) where tried.insert(m.id).inserted {
                items.append(m)
                if current == nil { current = m.id }
            }
            if !items.isEmpty { loading = false }
        }
        if pool.isEmpty { pool = await gather() }
        // several at a time: most of the wait was asking about titles one by one
        var added = 0
        var rest = pool.filter { !tried.contains($0.id) }[...]
        while added < 6, !rest.isEmpty {
            let batch = Array(rest.prefix(5))
            rest = rest.dropFirst(5)
            batch.forEach { tried.insert($0.id) }
            let hits = await withTaskGroup(of: MetaPreview?.self) { g -> [MetaPreview] in
                for m in batch { g.addTask { await Clips.shared.url(for: m) != nil ? m : nil } }
                var l: [MetaPreview] = []
                for await h in g { if let h { l.append(h) } }
                return l
            }
            for m in batch where hits.contains(where: { $0.id == m.id }) {
                items.append(m)
                Kept.add(m)
                if current == nil { current = m.id }
                loading = false
                added += 1
            }
        }
    }

    /// Everything a scene might be found for, shuffled.
    private func gather() async -> [MetaPreview] {
        struct R: Decodable { let rows: [HomeView.ServerRow] }
        async let rowsA = Net.json(URL(string: crewURL + "/rows")!, as: R.self)
        // popular films and series: the first page and two more from further down, a different pair each visit
        let pages = [0] + Array([100, 200, 300, 400, 500, 600].shuffled().prefix(2))
        var cats: [MetaPreview] = []
        await withTaskGroup(of: [MetaPreview].self) { g in
            for skip in pages {
                g.addTask { (try? await Cinemeta.shared.catalog(.movie, skip: skip)) ?? [] }
                g.addTask { (try? await Cinemeta.shared.catalog(.series, skip: skip)) ?? [] }
            }
            for await l in g { cats += l }
        }
        let hot = ((try? await rowsA)?.rows ?? []).filter { $0.kind == "row" || $0.kind == "top10" }.flatMap(\.items)
        // the couch's own list of famous scenes (ids only: named from the catalogue, a few at a time)
        var famous: [MetaPreview] = []
        if let tok = await Account.shared.token() {
            var r = URLRequest(url: URL(string: crewURL + "/v1/game/feed")!)
            r.setValue("Bearer \(tok)", forHTTPHeaderField: "authorization")
            struct F: Decodable { let ids: [String] }
            if let (d, _) = try? await Net.session.data(for: r), let f = try? JSONDecoder().decode(F.self, from: d) {
                let have = Set(cats.map(\.id))
                let ids = f.ids.filter { !have.contains($0) }.prefix(24)
                await withTaskGroup(of: MetaPreview?.self) { g in
                    for id in ids { g.addTask { (try? await Cinemeta.shared.meta(.movie, id))?.preview } }
                    for await m in g { if let m { famous.append(m) } }
                }
            }
        }
        var seen = Set<String>()
        let lately = Set(Kept.shown)
        let all = (hot.shuffled().prefix(12) + (famous + cats + hot).shuffled()).filter { $0.id.hasPrefix("tt") && seen.insert($0.id).inserted }
        // (what you were shown lately goes to the back)
        return all.filter { !lately.contains($0.id) } + all.filter { lately.contains($0.id) }
    }
}

/// One clip: the scene filling the screen, the title's logo and what to do with it.
struct ReelPage: View {
    let meta: MetaPreview
    let active: Bool
    /// one of the next two: its scene loads ahead
    var near = false
    @State private var url: URL?
    @State private var playing = false
    @State private var retry = 0
    @State private var lib = Library.shared
    @State private var sound = ClipSound.shared
    /// how far through the scene (0…1) and how long is left of it
    @State private var done: Double = 0
    @State private var left: Double?
    @State private var about: String?
    @State private var moods: [String] = []
    @State private var age: String?
    /// held still by a tap (another tap carries on)
    @State private var paused = false
    /// the summary is open (all of it), not just its first line
    @State private var open = false
    /// the summary has had its moment open (or you've taken charge of it)
    @State private var folded = false
    /// the age rating shows as the scene starts, then gets out of the way
    @State private var ageOn = true
    @State private var flash = 0

    /// one of the round buttons down the right side
    private func side(_ symbol: String, _ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol).font(.system(size: 19, weight: .semibold))
                .frame(width: 46, height: 46)
                .background(.ultraThinMaterial, in: Circle())
                .environment(\.colorScheme, .dark)
                .contentTransition(.symbolEffect(.replace))
        }
        .buttonStyle(PressScale())
        .accessibilityLabel(label)
    }

    @State private var choosing = false
    @State private var lines: [ClipLine] = []

    /// the kept file when there is one (plays at once), else the link (and it's kept for next time)
    private func sceneURL() async -> URL? { await ClipFiles.shared.best(meta) }
    var body: some View {
        ZStack {
            // the scene fills the whole screen (cropped at the sides), its art until it starts
            Color.black.overlay {
                ZStack {
                    // (held to the screen's size and centred, so a wide picture is cut evenly from both sides)
                    GeometryReader { g in
                        ReelArt(meta: meta)
                            .frame(width: g.size.width, height: g.size.height)
                            .position(x: g.size.width / 2, y: g.size.height / 2)
                    }
                    if let url {
                        LoopingVideo(url: url, active: active && !paused, playing: $playing, muted: !sound.on, left: { l, d in
                            guard active else { return }
                            left = l
                            withAnimation(.linear(duration: 0.5)) { done = d > 0 ? 1 - l / d : 0 }
                        }, lines: lines, lift: 290, failed: { bad in
                            guard bad == self.url, retry == 0 else { return }
                            Task {
                                await ClipFiles.shared.discard(meta.id, ifMatching: bad)
                                guard bad == self.url else { return }
                                self.url = nil
                                retry += 1
                            }
                        })
                        .opacity(playing || paused ? 1 : 0)
                        .animation(.easeInOut(duration: 0.4), value: playing)
                    }
                    // held still: a little darker
                    Color.black.opacity(paused ? 0.28 : 0)
                        .animation(.easeOut(duration: 0.2), value: paused)
                }
            }
            .clipped()
            .contentShape(Rectangle())
            // a tap holds the scene still; another carries on
            .onTapGesture {
                paused.toggle()
                flash += 1
            }
            // a little dark at the very top; at the foot, black from the middle of the title's picture down,
            // clearing by the bottom of the buttons
            VStack(spacing: 0) {
                LinearGradient(stops: [.init(color: .black.opacity(0.62), location: 0), .init(color: .black.opacity(0.28), location: 0.45), .init(color: .clear, location: 1)], startPoint: .top, endPoint: .bottom).frame(height: 210)
                Spacer(minLength: 0)
                LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom).frame(height: 56)
                Color.black.frame(height: 158)
            }
            .ignoresSafeArea()
            .allowsHitTesting(false)
            // paused: says so in the middle
            Image(systemName: "play.fill").font(.system(size: 46, weight: .regular))
                .shadow(color: .black.opacity(0.35), radius: 10)
                .opacity(paused ? 1 : 0).scaleEffect(paused ? 1 : 0.7)
                .animation(.spring(duration: 0.3, bounce: 0.3), value: paused)
                .allowsHitTesting(false)

            VStack(spacing: 0) {
                Spacer()
                // on the left: what it is, in words, sitting right on the line that shows how far through the scene it is.
                // on the right: what you can do, and under that the title itself (its picture in a ring over its logo)
                HStack(alignment: .bottom, spacing: 14) {
                    VStack(alignment: .leading, spacing: 9) {
                    // what it is, in words
                    VStack(alignment: .leading, spacing: 6) {
                        Button { Router.shared.present(meta, slide: true) } label: {
                            Text(meta.name).font(.system(size: 21, weight: .bold)).lineLimit(2).multilineTextAlignment(.leading)
                        }
                        .buttonStyle(.plain)
                        if !moods.isEmpty {
                            Text(moods.prefix(3).map { $0.capitalized }.joined(separator: " \u{2022} "))
                                .font(.system(size: 12, weight: .bold)).lineLimit(1)
                        }
                        if let about {
                            // one line, with "more"; tap for all of it, tap again to fold it back
                            Group {
                                if open {
                                    Text(about).font(.system(size: 15)).lineSpacing(2).lineLimit(folded ? 9 : 4)
                                } else {
                                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                                        Text(about).font(.system(size: 15)).lineLimit(1)
                                        Text("more").font(.system(size: 15, weight: .bold)).fixedSize()
                                    }
                                }
                            }
                            .multilineTextAlignment(.leading)
                            .foregroundStyle(.white.opacity(0.94))
                            .contentShape(Rectangle())
                            .onTapGesture { folded = true; withAnimation(.snappy(duration: 0.25)) { open.toggle() } }
                            .accessibilityAddTraits(.isButton)
                            .accessibilityHint(open ? "Shows less" : "Shows more")
                        }
                    }
                    .shadow(color: .black.opacity(0.75), radius: 6)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: 10) {
                        GeometryReader { g in
                            ZStack(alignment: .leading) {
                                Capsule().fill(.white.opacity(0.25)).frame(height: 2)
                                Capsule().fill(.white).frame(width: max(0, g.size.width * done), height: 2)
                                Circle().fill(.white).frame(width: 7, height: 7).offset(x: max(0, g.size.width * done - 3.5))
                            }
                            .frame(maxHeight: .infinity)
                        }
                        .frame(height: 10)
                        Text(left.map { "\(Int($0) / 60):\(String(format: "%02d", Int($0) % 60))" } ?? "0:00")
                            .font(.caption.weight(.medium)).monospacedDigit().foregroundStyle(.white.opacity(0.7))
                            .frame(width: 34, alignment: .trailing)
                    }
                    .opacity(playing || paused ? 1 : 0.25)
                    }
                    .padding(.bottom, 14)
                    VStack(spacing: 18) {
                        side(sound.on ? "speaker.wave.2" : "speaker.slash", sound.on ? "Mute" : "Unmute") { sound.on.toggle() }
                        side(lib.inList(meta.id) ? "checkmark" : "plus", "My List") {
                            // saved to My List, and the sheet comes up for your other lists
                            if !lib.inList(meta.id) {
                                withAnimation(.snappy) { lib.toggleList(meta) }
                                HUD.show("bookmark.fill", "Saved to My List")
                            }
                            choosing = true
                        }
                        if let u = URL(string: "\(crewURL)/t/\(meta.type.rawValue)/\(meta.id)") {
                            ShareLink(item: u) {
                                Image(systemName: "paperplane").font(.system(size: 19, weight: .semibold)).frame(width: 46, height: 46)
                                    .background(.ultraThinMaterial, in: Circle()).environment(\.colorScheme, .dark)
                            }
                            .accessibilityLabel("Share")
                        }
                    Button { Router.shared.present(meta, slide: true) } label: {
                        VStack(spacing: -8) {
                            Art(url: meta.posterURL, px: 300).frame(width: 60, height: 60).clipShape(Circle())
                                .overlay(Circle().strokeBorder(.white, lineWidth: 1.5))
                            // (the logo centred under the ring, whatever its shape)
                            SmallLogo(meta: meta, maxWidth: 72, maxHeight: 22).frame(width: 78, height: 26, alignment: .center)
                        }
                        .frame(width: 78)
                        .padding(.bottom, 12)
                    }
                    .buttonStyle(PressScale())
                    .accessibilityLabel("Go to \(meta.name)")
                    }
                    .frame(width: 78)
                    .offset(x: 4)
                }
            }
            .padding(.horizontal, 16)
            .padding(.bottom, 100)
        }
        .foregroundStyle(.white)
        .sheet(isPresented: $choosing) { SaveSheet(meta: meta) }
        // how old you should be, in the corner as the scene starts
        .overlay(alignment: .topTrailing) {
            if let age, ageOn {
                Text(age).font(.system(size: 12, weight: .bold)).padding(.horizontal, 5).frame(height: 18)
                    .background(.ultraThinMaterial, in: RoundedRectangle(cornerRadius: 3)).environment(\.colorScheme, .dark)
                    .padding(.trailing, 14).padding(.top, 58)
                    .transition(.opacity)
            }
        }
        .sensoryFeedback(.impact(weight: .light), trigger: flash)
        .onChange(of: active) { _, a in if !a { paused = false; open = false; ageOn = true; folded = false } }
        .task(id: playing) {
            // (a few seconds into the scene, the rating has been read: and so has what the title is about,
            // which starts open and folds to its first line, unless you've opened or closed it yourself)
            guard playing else { return }
            if !folded { withAnimation(.snappy(duration: 0.25)) { open = true } }
            try? await Task.sleep(for: .seconds(4))
            withAnimation(.easeOut(duration: 0.5)) { ageOn = false }
            if !folded { folded = true; withAnimation(.snappy(duration: 0.3)) { open = false } }
        }
        // A cancelled prefetch must never overwrite the visible page.
        .task(id: active ? 2 : (near ? 1 : 0)) {
            guard active || near, url == nil else { return }
            let got = await sceneURL()
            guard !Task.isCancelled else { return }
            url = got
            if got == nil && active && retry == 0 {
                try? await Task.sleep(for: .milliseconds(450))
                if !Task.isCancelled { retry += 1 }
            }
        }
        .task(id: retry) {
            guard retry > 0 else { return }
            let got = await sceneURL()
            guard !Task.isCancelled else { return }
            url = got
        }
        .task(id: active && url != nil) {
            guard active, url != nil, UserDefaults.standard.object(forKey: "pref.previewSubs") as? Bool ?? true else { return }
            lines = await Clips.shared.subs(for: meta)
        }
        .task(id: active) {
            guard active else { return }
            let x = await TitleExtras.shared.get(meta)
            if age == nil { age = x?.age }
            if about == nil {
                let d = try? await Cinemeta.shared.meta(meta.type, meta.id)
                about = d?.description ?? meta.description
                // its mood in a few words (the genres when nobody has described it)
                moods = (x?.mood ?? []).isEmpty ? Array((d?.genres ?? meta.genres ?? []).prefix(3)) : Array((x?.mood ?? []).prefix(3))
            }
        }
        .accessibilityElement(children: .contain)
    }
}

/// A clip page's picture behind the scene: the title's art standing up (a textless poster) when there is one,
/// so a tall screen isn't a wide picture cut down the middle; else its wide art, centred.
struct ReelArt: View {
    let meta: MetaPreview
    @State private var tall: URL?
    var body: some View {
        ZStack {
            if let tall {
                Art(url: tall, fallback: meta.posterURL, px: 1400).transition(.opacity)
            } else {
                CleanArt(meta: meta, px: 1400, under: true)
            }
        }
        .clipped()
        .animation(.easeOut(duration: 0.25), value: tall)
        .task(id: meta.id) {
            if let t = TitleExtras.shared.peek(meta.id)?.tall { tall = URL(string: t); return }
            tall = (await TitleExtras.shared.get(meta))?.tall.flatMap(URL.init(string:))
        }
    }
}
