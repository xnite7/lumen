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
            VStack(alignment: .leading, spacing: 24) {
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

    // MARK: the page

    /// The top: the name, one line on where you stand, today's five as five squares, and the button.
    private func hero(_ h: GameHome?) -> some View {
        let me = account.discord?.id ?? account.personId
        let rival = h?.boards.daily.first { $0.id != me }
        let played = h?.daily.played == true
        let results = h?.daily.results ?? []
        let at = h?.daily.resume?.n ?? (played ? 5 : 0)
        var line: String {
            if played, let s = h?.daily.score {
                if let r = rival, r.score > s { return "\(r.name) is ahead by \((r.score - s).formatted())." }
                return h?.ranks.daily == 1 ? "Top of the board today." : "Done for today."
            }
            if let r = rival { return "\(r.name) scored \(r.score.formatted()). Beat it." }
            return "Name the film from a few seconds of a scene."
        }
        return VStack(alignment: .leading, spacing: 0) {
            Text("Scenes").font(.system(size: 34, weight: .bold))
            Text(line).font(.subheadline).foregroundStyle(Theme.dim)
                .contentTransition(.opacity)
                .padding(.top, 4)

            HStack(alignment: .firstTextBaseline) {
                Text("Today's five").font(.rowTitle)
                Spacer()
                if played, let s = h?.daily.score {
                    Text("\(s.formatted()) pts").font(.subheadline.weight(.semibold)).monospacedDigit()
                }
            }
            .padding(.top, 26)

            FiveSquares(results: results, at: played ? -1 : at)
                .padding(.top, 12)

            if let h, h.paused != true, !played {
                Button { start(daily: true) } label: {
                    Label(h.daily.resume != nil ? "Carry on · scene \((h.daily.resume?.n ?? 0) + 1)" : "Play", systemImage: "play.fill")
                }
                .buttonStyle(PillButton())
                .disabled(starting)
                .padding(.top, 16)
            } else if let h, played {
                HStack(spacing: 12) {
                    (Text("Next five in ") + Text(Date().addingTimeInterval(Double(h.nextIn)), style: .timer))
                        .font(.footnote).monospacedDigit().foregroundStyle(Theme.dim)
                    Spacer()
                    ShareCardButton(d: GameCardData(daily: true, score: h.daily.score ?? 0, right: results.filter { $0 >= 0 }.count,
                                                   rounds: results.count, results: results, streak: h.streak,
                                                   rank: h.ranks.daily, name: account.discord?.name ?? "", day: GameCardData.day(h.day)))
                }
                .padding(.top, 14)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .foregroundStyle(.white)
    }

    /// streak, best run, today's place: three numbers in a row, thin lines between
    private func daily(_ h: GameHome) -> some View {
        HStack(spacing: 0) {
            stat("\(h.streak)", h.streak == 1 ? "day streak" : "day streak")
            Divider().frame(height: 32).overlay(Color.white.opacity(0.12))
            stat("\(h.bestRun)", "best run")
            Divider().frame(height: 32).overlay(Color.white.opacity(0.12))
            stat(h.ranks.daily.map { "#\($0)" } ?? "–", "today")
        }
        .padding(.vertical, 4)
    }
    private func stat(_ value: String, _ label: String) -> some View {
        VStack(spacing: 2) {
            Text(value).font(.system(size: 22, weight: .semibold)).monospacedDigit()
            Text(label).font(.caption).foregroundStyle(Theme.dim)
        }
        .frame(maxWidth: .infinity)
    }

    /// Endless: one plain row
    private func endless(_ h: GameHome) -> some View {
        // (Pro from either side: the game's own answer or your account)
        let open = h.pro == true || account.pro
        return Button {
            if open { start(daily: false) } else { router.paywall = true }
        } label: {
            HStack(spacing: 14) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("Endless").font(.headline)
                    Text("Easy first, then deep cuts. Three misses and it's over.").font(.footnote).foregroundStyle(Theme.dim)
                        .multilineTextAlignment(.leading)
                    if open, h.bestRun > 0 {
                        Text("Your best: \(h.bestRun)").font(.footnote.weight(.medium)).monospacedDigit().padding(.top, 2)
                    }
                }
                Spacer(minLength: 0)
                Label(open ? "Play" : "Pro", systemImage: open ? "play.fill" : "lock.fill")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(open ? .black : .white)
                    .padding(.horizontal, 14).frame(height: 34)
                    .background(open ? Color.white : Color.white.opacity(0.14), in: Capsule())
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Theme.card, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressScale())
        .foregroundStyle(.white)
        .disabled(starting)
    }

    private func boards(_ h: GameHome) -> some View {
        let me = account.discord?.id
        return VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("Leaderboard").font(.rowTitle)
                Spacer()
                Picker("", selection: $board) {
                    Text("Today").tag(0)
                    Text("Best runs").tag(1)
                }
                .pickerStyle(.segmented)
                .frame(width: 180)
            }
            let rows = board == 0 ? h.boards.daily : h.boards.runs
            if rows.isEmpty {
                Text(board == 0 ? "Nobody has played today yet." : "No runs yet.").font(.subheadline).foregroundStyle(Theme.dim).padding(.vertical, 8)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(rows.enumerated()), id: \.element.id) { i, r in
                        HStack(spacing: 12) {
                            Text("\(i + 1)").font(.subheadline.weight(.semibold)).monospacedDigit()
                                .foregroundStyle(i == 0 ? GameTint.gold : Theme.dim)
                                .frame(width: 24, alignment: .leading)
                            AsyncImage(url: r.avatar.flatMap(URL.init(string:))) { $0.resizable() } placeholder: { Color(white: 0.2) }
                                .frame(width: 30, height: 30).clipShape(Circle())
                            Text(r.name).font(.subheadline.weight(r.id == me ? .semibold : .regular)).lineLimit(1)
                            if r.id == me { Text("you").font(.caption).foregroundStyle(Theme.dim) }
                            Spacer()
                            Text(r.score.formatted()).font(.subheadline.weight(.medium)).monospacedDigit()
                        }
                        .frame(height: 48)
                        if i < rows.count - 1 { Divider().overlay(Color.white.opacity(0.08)).padding(.leading, 66) }
                    }
                }
            }
            if !h.ranked {
                Button { router.settings = true } label: {
                    Text("Sign in to get on the leaderboard").font(.footnote.weight(.semibold))
                }
                .padding(.top, 4)
            }
        }
        .padding(.top, 6)
    }
}

/// Today's five as five squares: a check (coloured by how soon you got it) or a cross; the one you're on outlined.
struct FiveSquares: View {
    let results: [Int]
    let at: Int
    var body: some View {
        HStack(spacing: 8) {
            ForEach(0..<5, id: \.self) { i in
                let r = i < results.count ? results[i] : nil
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(r.map { $0 < 0 ? Color.white.opacity(0.06) : GameTint.result($0) } ?? Color.white.opacity(0.06))
                    .overlay {
                        if let r { Image(systemName: r < 0 ? "xmark" : "checkmark").font(.system(size: 15, weight: .semibold)).foregroundStyle(r < 0 ? Theme.faint : .black) }
                        else { Text("\(i + 1)").font(.system(size: 15, weight: .medium)).foregroundStyle(Theme.faint) }
                    }
                    .overlay { if r == nil && i == at { RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.white.opacity(0.7), lineWidth: 1.5) } }
                    .aspectRatio(1, contentMode: .fit)
            }
        }
        .frame(maxWidth: 360)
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
