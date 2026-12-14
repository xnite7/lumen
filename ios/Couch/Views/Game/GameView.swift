// The scenes game page.
// The Play tab: today's five scenes (with your streak), an endless run, and
// the leaderboards.

import SwiftUI

struct GameHomeView: View {
    @State private var home: GameHome?
    @State private var error: String?
    @State private var round: GameRound?
    @State private var starting = false
    @State private var board = 0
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
                    boards(h).padding(.top, 8)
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
        .background(Color.black)
        .navigationTitle("")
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

    /// The top: a cinema marquee (bulbs chasing round), today's five as a strip of film, and the button.
    private func hero(_ h: GameHome?) -> some View {
        let me = account.discord?.id ?? account.personId
        let rival = h?.boards.daily.first { $0.id != me }
        let played = h?.daily.played == true
        let results = h?.daily.results ?? []
        let at = h?.daily.resume?.n ?? (played ? 5 : 0)
        var line: String {
            if played, let s = h?.daily.score {
                if let r = rival, r.score > s { return "\(r.name) is ahead by \((r.score - s).formatted())." }
                return h?.ranks.daily == 1 ? "\(s.formatted()) points. Top of the board." : "\(s.formatted()) points today."
            }
            if let r = rival { return "\(r.name) scored \(r.score.formatted()). Beat it." }
            return "Name the film from a blink of a scene."
        }
        return VStack(spacing: 18) {
            VStack(spacing: 10) {
                Bulbs()
                Text("SCENES").font(.system(size: 44, weight: .black)).kerning(6)
                    .foregroundStyle(LinearGradient(colors: [.white, GameTint.gold], startPoint: .top, endPoint: .bottom))
                    .shadow(color: GameTint.gold.opacity(0.45), radius: 18)
                Bulbs(reverse: true)
            }
            .padding(.vertical, 18).frame(maxWidth: .infinity)
            .background(RoundedRectangle(cornerRadius: 22, style: .continuous).fill(Color(red: 0.11, green: 0.07, blue: 0.05)))
            .overlay(RoundedRectangle(cornerRadius: 22, style: .continuous).strokeBorder(GameTint.gold.opacity(0.35), lineWidth: 1.5))

            Text(line).font(.system(size: 17, weight: .semibold)).multilineTextAlignment(.center).foregroundStyle(.white.opacity(0.9))
                .contentTransition(.opacity)

            // today's five, as five frames of film
            FilmStrip(results: results, at: at)

            if let h, h.paused != true, !played {
                Button { start(daily: true) } label: {
                    Label(h.daily.resume != nil ? "Carry on · scene \((h.daily.resume?.n ?? 0) + 1)" : "Play today's five", systemImage: "play.fill")
                }
                .buttonStyle(PillButton())
                .disabled(starting)
            } else if let h, played {
                HStack(spacing: 12) {
                    (Text("Next five in ") + Text(Date().addingTimeInterval(Double(h.nextIn)), style: .timer))
                        .font(.footnote.weight(.semibold)).monospacedDigit().foregroundStyle(Theme.dim)
                    Spacer()
                    ShareCardButton(d: GameCardData(daily: true, score: h.daily.score ?? 0, right: results.filter { $0 >= 0 }.count,
                                                   rounds: results.count, results: results, streak: h.streak,
                                                   rank: h.ranks.daily, name: account.discord?.name ?? "", day: GameCardData.day(h.day)))
                }
            }
        }
        .foregroundStyle(.white)
    }

    /// streak, best run, where you are today: three tiles
    private func daily(_ h: GameHome) -> some View {
        HStack(spacing: 10) {
            tile("flame.fill", "\(h.streak)", "day streak", h.streak > 0 ? GameTint.flame : Theme.faint)
            tile("infinity", "\(h.bestRun)", "best run", GameTint.violet)
            tile("trophy.fill", h.ranks.daily.map { "#\($0)" } ?? "–", "today", GameTint.gold)
        }
    }
    private func tile(_ symbol: String, _ value: String, _ label: String, _ tint: Color) -> some View {
        VStack(spacing: 4) {
            Image(systemName: symbol).font(.system(size: 15, weight: .bold)).foregroundStyle(tint)
            Text(value).font(.system(size: 22, weight: .heavy)).monospacedDigit()
            Text(label).font(.caption2.weight(.semibold)).foregroundStyle(Theme.dim)
        }
        .frame(maxWidth: .infinity).padding(.vertical, 14)
        .background(Color.white.opacity(0.05), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    /// Endless, as a cinema ticket (a perforated stub on the right)
    private func endless(_ h: GameHome) -> some View {
        let open = h.pro ?? account.pro
        return Button {
            if open { start(daily: false) } else { router.paywall = true }
        } label: {
            HStack(spacing: 0) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("ADMIT ONE").font(.system(size: 10, weight: .heavy)).kerning(2).foregroundStyle(.black.opacity(0.55))
                    Text("Endless").font(.system(size: 26, weight: .black)).foregroundStyle(.black)
                    Text("Easy first, then deep cuts. Three misses and it's over.").font(.caption.weight(.medium)).foregroundStyle(.black.opacity(0.65))
                        .multilineTextAlignment(.leading)
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
                // the tear line
                Path { p in p.move(to: .zero); p.addLine(to: CGPoint(x: 0, y: 110)) }
                    .stroke(style: StrokeStyle(lineWidth: 1.5, dash: [4, 4])).foregroundStyle(.black.opacity(0.3))
                    .frame(width: 1.5, height: 110)
                VStack(spacing: 6) {
                    Image(systemName: open ? "play.fill" : "lock.fill").font(.system(size: 20, weight: .bold))
                    Text(open ? (h.bestRun > 0 ? "best \(h.bestRun)" : "play") : "Pro").font(.caption.weight(.heavy)).monospacedDigit()
                }
                .foregroundStyle(.black)
                .frame(width: 84)
            }
            .frame(height: 110)
            .background(LinearGradient(colors: [GameTint.violet, Color(red: 0.86, green: 0.72, blue: 1)], startPoint: .topLeading, endPoint: .bottomTrailing),
                        in: TicketShape())
        }
        .buttonStyle(PressScale())
        .disabled(starting)
    }

    private func boards(_ h: GameHome) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                Text("Leaderboard").font(.rowTitle)
                Spacer()
                Picker("", selection: $board) {
                    Text("Today").tag(0)
                    Text("Best runs").tag(1)
                }
                .pickerStyle(.segmented)
                .frame(width: 190)
            }
            let rows = board == 0 ? h.boards.daily : h.boards.runs
            if rows.isEmpty {
                Text(board == 0 ? "Nobody has played today yet. Be first." : "No runs yet.").font(.subheadline).foregroundStyle(Theme.dim).padding(.vertical, 8)
            } else {
                // the top three on a podium
                HStack(alignment: .bottom, spacing: 10) {
                    ForEach([1, 0, 2], id: \.self) { i in
                        if i < rows.count { podium(rows[i], place: i) } else { Color.clear.frame(maxWidth: .infinity) }
                    }
                }
                ForEach(Array(rows.enumerated()).dropFirst(3), id: \.element.id) { i, r in
                    HStack(spacing: 12) {
                        Text("\(i + 1)").font(.subheadline.weight(.bold)).monospacedDigit().frame(width: 26, alignment: .trailing).foregroundStyle(Theme.dim)
                        AsyncImage(url: r.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Color(white: 0.2) }
                            .frame(width: 30, height: 30).clipShape(Circle())
                        Text(r.name).font(.subheadline.weight(r.id == account.discord?.id ? .bold : .regular)).lineLimit(1)
                        Spacer()
                        Text("\(r.score)").font(.subheadline.weight(.semibold)).monospacedDigit()
                    }
                    .padding(.vertical, 2)
                }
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

    private func podium(_ r: GameRow, place: Int) -> some View {
        let tint = [GameTint.gold, Color(white: 0.8), GameTint.flame][place]
        let height: CGFloat = [96, 70, 56][place]
        return VStack(spacing: 6) {
            AsyncImage(url: r.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Color(white: 0.2) }
                .frame(width: place == 0 ? 56 : 46, height: place == 0 ? 56 : 46).clipShape(Circle())
                .overlay(Circle().strokeBorder(tint, lineWidth: 2))
                .overlay(alignment: .top) { if place == 0 { Image(systemName: "crown.fill").font(.system(size: 14)).foregroundStyle(GameTint.gold).offset(y: -14) } }
            Text(r.name).font(.caption.weight(.bold)).lineLimit(1)
            Text("\(r.score)").font(.caption2.weight(.semibold)).monospacedDigit().foregroundStyle(Theme.dim)
            ZStack(alignment: .top) {
                UnevenRoundedRectangle(topLeadingRadius: 10, topTrailingRadius: 10).fill(tint.opacity(0.2))
                Text("\(place + 1)").font(.system(size: 22, weight: .black)).foregroundStyle(tint).padding(.top, 6)
            }
            .frame(height: height)
        }
        .frame(maxWidth: .infinity)
    }
}

/// Marquee bulbs, chasing.
struct Bulbs: View {
    var reverse = false
    var body: some View {
        TimelineView(.animation(minimumInterval: 0.18)) { t in
            let step = Int(t.date.timeIntervalSinceReferenceDate / 0.18)
            HStack(spacing: 9) {
                ForEach(0..<14, id: \.self) { i in
                    let on = (i + (reverse ? -step : step)) % 3 == 0
                    Circle().fill(on ? GameTint.gold : GameTint.gold.opacity(0.25))
                        .frame(width: 6, height: 6)
                        .shadow(color: on ? GameTint.gold : .clear, radius: 4)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// Today's five as frames of film: lit by how soon you got each, the one you're on outlined.
struct FilmStrip: View {
    let results: [Int]
    let at: Int
    var body: some View {
        VStack(spacing: 0) {
            holes
            HStack(spacing: 6) {
                ForEach(0..<5, id: \.self) { i in
                    let r = i < results.count ? results[i] : nil
                    RoundedRectangle(cornerRadius: 4, style: .continuous)
                        .fill(r.map { $0 < 0 ? Color.white.opacity(0.06) : GameTint.result($0) } ?? Color.white.opacity(0.06))
                        .overlay {
                            if let r { Image(systemName: r < 0 ? "xmark" : "checkmark").font(.system(size: 14, weight: .heavy)).foregroundStyle(r < 0 ? Theme.faint : .black) }
                            else { Text("\(i + 1)").font(.system(size: 14, weight: .heavy)).foregroundStyle(Theme.faint) }
                        }
                        .overlay { if r == nil && i == at { RoundedRectangle(cornerRadius: 4, style: .continuous).strokeBorder(GameTint.gold, lineWidth: 1.5) } }
                        .aspectRatio(1.25, contentMode: .fit)
                }
            }
            .padding(.horizontal, 8)
            holes
        }
        .background(Color(white: 0.09), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }
    private var holes: some View {
        HStack(spacing: 0) {
            ForEach(0..<16, id: \.self) { _ in
                RoundedRectangle(cornerRadius: 1.5).fill(Color.black).frame(width: 8, height: 5).frame(maxWidth: .infinity)
            }
        }
        .padding(.vertical, 5)
    }
}

/// A ticket: rounded, with a notch either side where it tears.
struct TicketShape: Shape {
    func path(in r: CGRect) -> Path {
        let body = Path(roundedRect: r, cornerRadius: 16, style: .continuous)
        let x = r.maxX - 84
        var notches = Path()
        notches.addEllipse(in: CGRect(x: x - 8, y: r.minY - 8, width: 16, height: 16))
        notches.addEllipse(in: CGRect(x: x - 8, y: r.maxY - 8, width: 16, height: 16))
        return body.subtracting(notches)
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
