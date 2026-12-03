// The Play tab: today's five scenes (with your streak), an endless run, and
// the leaderboards.

import SwiftUI

struct GameHomeView: View {
    @State private var home: GameHome?
    @State private var error: String?
    @State private var round: GameRound?
    @State private var starting = false
    @State private var board = 0
    @State private var heroOn = false
    @State private var account = Account.shared
    @State private var router = Router.shared

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                hero(home)
                if let h = home, h.paused == true {
                    Label("Scenes is taking a break while we sort out where the clips come from. Back soon.", systemImage: "pause.circle")
                        .font(.subheadline).card()
                    boards(h)
                } else if let h = home {
                    daily(h)
                    endless(h)
                    boards(h)
                } else if let error {
                    ContentUnavailableView {
                        Label("couldn't load", systemImage: "wifi.slash")
                    } description: { Text(error) } actions: {
                        Button("Try again") { Task { await load() } }.buttonStyle(.bordered)
                    }
                } else {
                    CouchLoader().frame(maxWidth: .infinity).padding(.top, 60)
                }
            }
            .padding(Theme.pad)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
        }
        .background(Theme.bg)
        .navigationTitle("Games")
        .navigationBarTitleDisplayMode(.inline)
        .topFade()
        .toolbar { ToolbarItem(placement: .topBarTrailing) { SearchButton() } }
        .task {
            await load()
            // opened by a link (couch://play/daily): straight into the game
            if let m = router.autoStart, home?.paused != true {
                router.autoStart = nil
                if m == "daily", home?.daily.played == true { return }
                start(daily: m == "daily")
            }
        }
        .refreshable { await load() }
        .task(id: account.pro) { await load() }
        .fullScreenCover(item: $round, onDismiss: { Task { await load() } }) { r in
            GameRoundView(first: r)
        }
        .alert("Games", isPresented: Binding(get: { error != nil && home != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }

    private func load() async {
        do { home = try await GameAPI.home(); error = nil } catch { self.error = error.localizedDescription }
    }

    private func start(daily: Bool) {
        guard !starting else { return }
        starting = true
        Task {
            do { round = try await GameAPI.start(daily: daily) } catch { self.error = error.localizedDescription }
            starting = false
        }
    }

    // MARK: cards

    /// The top of the page: the scene playing, and someone to beat.
    private func hero(_ h: GameHome?) -> some View {
        let me = account.discord?.id ?? account.personId
        let rival = h?.boards.daily.first { $0.id != me }
        let played = h?.daily.played == true
        var line: String {
            if played, let s = h?.daily.score {
                if let r = rival, r.score > s { return "\(r.name) is ahead\nby \((r.score - s).formatted())." }
                return h?.ranks.daily == 1 ? "\(s.formatted()) points.\nTop of the board." : "\(s.formatted()) points\ntoday."
            }
            if let r = rival { return "\(r.name) scored\n\(r.score.formatted()). Beat it." }
            return "Name the film\nin five seconds."
        }
        return ZStack(alignment: .bottomLeading) {
            Color(white: 0.06)
            if let u = Bundle.main.url(forResource: "promo-game", withExtension: "mp4") {
                LoopingVideo(url: u, active: round == nil, playing: $heroOn, muted: true, fill: true)
                    .opacity(heroOn ? 1 : 0).animation(.easeInOut(duration: 0.4), value: heroOn)
                    .allowsHitTesting(false)
            }
            LinearGradient(stops: [.init(color: .black.opacity(0.15), location: 0), .init(color: .black.opacity(0.55), location: 0.5), .init(color: .black.opacity(0.92), location: 1)], startPoint: .top, endPoint: .bottom)
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 8) {
                    Text("TODAY'S FIVE").font(.caption2.weight(.heavy)).kerning(1.2).foregroundStyle(.white.opacity(0.7))
                    if let s = h?.streak, s > 0 {
                        Label("\(s)", systemImage: "flame.fill").font(.caption.weight(.heavy)).foregroundStyle(GameTint.flame)
                    }
                }
                Text(line).font(.system(size: 30, weight: .heavy)).lineSpacing(1)
                    .foregroundStyle(LinearGradient(colors: [.white, Color(red: 1, green: 0.86, blue: 0.62)], startPoint: .leading, endPoint: .trailing))
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, 8)
                    .contentTransition(.opacity)
                if let h, h.paused != true, !played {
                    Button { start(daily: true) } label: {
                        Label(h.daily.resume != nil ? "Carry On" : "Play Now", systemImage: "play.fill").font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(.black).padding(.horizontal, 20).frame(height: 42).background(.white, in: Capsule())
                    }
                    .buttonStyle(PressScale())
                    .disabled(starting)
                    .padding(.top, 16)
                } else if let h, played {
                    (Text("Next five in ") + Text(Date().addingTimeInterval(Double(h.nextIn)), style: .timer))
                        .font(.footnote.weight(.medium)).monospacedDigit().foregroundStyle(.white.opacity(0.75)).padding(.top, 12)
                }
            }
            .padding(20)
        }
        .frame(height: 300)
        .clipShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
        .foregroundStyle(.white)
    }

    private func daily(_ h: GameHome) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label { Text("Daily 5") } icon: { Image(systemName: "calendar").foregroundStyle(GameTint.gold) }.font(.headline)
                Spacer()
                Label("\(h.streak)", systemImage: "flame.fill")
                    .font(.headline)
                    .foregroundStyle(h.streak > 0 ? GameTint.flame : Theme.faint)
                    .accessibilityLabel("\(h.streak) day streak")
            }
            if h.daily.played {
                HStack(alignment: .firstTextBaseline) {
                    Text("\(h.daily.score ?? 0)").font(.system(size: 40, weight: .heavy)).monospacedDigit().foregroundStyle(GameTint.gold)
                    Text("points").foregroundStyle(Theme.dim)
                    Spacer()
                    if let r = h.ranks.daily { Text("#\(r) today").font(.subheadline.weight(.semibold)) }
                }
                ResultDots(results: h.daily.results ?? [])
                (Text("Next five in ") + Text(Date().addingTimeInterval(Double(h.nextIn)), style: .timer))
                    .font(.footnote).foregroundStyle(Theme.dim).monospacedDigit()
                ShareCardButton(d: GameCardData(daily: true, score: h.daily.score ?? 0, right: (h.daily.results ?? []).filter { $0 >= 0 }.count,
                                               rounds: (h.daily.results ?? []).count, results: h.daily.results ?? [], streak: h.streak,
                                               rank: h.ranks.daily, name: account.discord?.name ?? "", day: GameCardData.day(h.day)))
            } else if let r = h.daily.resume {
                Text("You're on scene \(r.n) of \(r.total) with \(r.score) points. Carry on here, or on any of your devices.")
                    .font(.subheadline).foregroundStyle(Theme.dim)
                Button { start(daily: true) } label: { Label("Continue today's five", systemImage: "play.fill") }
                    .buttonStyle(PillButton())
                    .disabled(starting)
            } else {
                Text("Five scenes, the same for everyone. Easy first, then nicher. One go a day.")
                    .font(.subheadline).foregroundStyle(Theme.dim)
                Button { start(daily: true) } label: { Label("Play today's five", systemImage: "play.fill") }
                    .buttonStyle(PillButton())
                    .disabled(starting)
            }
        }
        .card(GameTint.gold)
    }

    private func endless(_ h: GameHome) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label { Text("Endless") } icon: { Image(systemName: "infinity").foregroundStyle(GameTint.violet) }.font(.headline)
                Spacer()
                if h.bestRun > 0 { Text("best \(h.bestRun)").font(.subheadline).foregroundStyle(Theme.dim).monospacedDigit() }
            }
            Text("Play whenever. It starts easy and gets nicher. Three misses and the run is over.")
                .font(.subheadline).foregroundStyle(Theme.dim)
            if h.pro ?? account.pro {
                Button { start(daily: false) } label: { Label("Start a run", systemImage: "play.fill") }
                    .buttonStyle(PillButton(primary: false))
                    .disabled(starting)
            } else {
                Button { router.paywall = true } label: { Label("Unlock with couch Pro", systemImage: "lock.fill") }
                    .buttonStyle(PillButton(primary: false))
            }
        }
        .card(GameTint.violet)
    }

    private func boards(_ h: GameHome) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Leaderboard").font(.rowTitle)
            Picker("", selection: $board) {
                Text("Today").tag(0)
                Text("Best runs").tag(1)
            }
            .pickerStyle(.segmented)
            let rows = board == 0 ? h.boards.daily : h.boards.runs
            if rows.isEmpty {
                Text(board == 0 ? "Nobody has played today yet. Be first." : "No runs yet.").font(.subheadline).foregroundStyle(Theme.dim).padding(.vertical, 8)
            }
            ForEach(Array(rows.enumerated()), id: \.element.id) { i, r in
                HStack(spacing: 12) {
                    Text("\(i + 1)").font(.subheadline.weight(.bold)).monospacedDigit().frame(width: 26, alignment: .trailing)
                        .foregroundStyle(i == 0 ? GameTint.gold : i < 3 ? .white : Theme.dim)
                    AsyncImage(url: r.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Color(white: 0.2) }
                        .frame(width: 30, height: 30).clipShape(Circle())
                        .overlay(alignment: .top) {
                            if i == 0 { Image(systemName: "crown.fill").font(.system(size: 11)).foregroundStyle(GameTint.gold).offset(y: -9) }
                        }
                    Text(r.name).font(.subheadline.weight(r.id == account.discord?.id ? .bold : .regular)).lineLimit(1)
                    Spacer()
                    Text("\(r.score)").font(.subheadline.weight(.semibold)).monospacedDigit()
                }
                .padding(.vertical, 2)
            }
            if !h.ranked {
                Button { router.settings = true } label: {
                    Label("Sign in to get on the leaderboard", systemImage: "person.crop.circle.badge.plus")
                        .font(.footnote.weight(.semibold))
                }
                .padding(.top, 4)
            }
        }
        .padding(.top, 6)
    }
}

/// One square per scene: brighter = got it sooner, hollow = missed.
struct ResultDots: View {
    let results: [Int]
    var body: some View {
        HStack(spacing: 6) {
            ForEach(Array(results.enumerated()), id: \.offset) { _, r in
                RoundedRectangle(cornerRadius: 5, style: .continuous)
                    .fill(GameTint.result(r))
                    .overlay { if r < 0 { RoundedRectangle(cornerRadius: 5, style: .continuous).strokeBorder(Theme.faint, lineWidth: 1.5) } }
                    .frame(width: 26, height: 26)
            }
        }
    }
}

func shareText(day: String, score: Int, results: [Int], streak: Int) -> String {
    let marks = results.map { $0 < 0 ? "⬛" : ["🟩", "🟩", "🟨", "🟧", "🟥"][min(4, $0)] }.joined()
    return "couch scenes \(day)\n\(marks)  \(score) pts" + (streak > 1 ? "  🔥\(streak)" : "") + "\n\(crewURL)"
}

extension View {
    func card(_ tint: Color? = nil) -> some View {
        padding(18).frame(maxWidth: .infinity, alignment: .leading)
            .background {
                RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Theme.card)
                if let tint {
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .fill(LinearGradient(colors: [tint.opacity(0.2), .clear], startPoint: .topLeading, endPoint: .bottomTrailing))
                    RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(tint.opacity(0.22), lineWidth: 1)
                }
            }
    }
}
