// One game: scene after scene. A blink first; reveal more for fewer points;
// one guess from four titles.

import SwiftUI

struct GameRoundView: View {
    let first: GameRound
    @State private var round: GameRound?
    @State private var stage = 0
    @State private var picked: Int?
    @State private var result: GameAnswer?
    @State private var done: GameDone?
    @State private var busy = false
    @State private var error: String?
    @State private var snippet = Snippet()
    @State private var haptic = 0
    @State private var party = 0
    @State private var row = 0   // right answers in a row, this sitting
    @Environment(\.dismiss) private var dismiss
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            // the room's light: warm while you guess, green or red once you have
            RadialGradient(colors: [glow.opacity(0.26), .clear], center: .init(x: 0.5, y: 0), startRadius: 0, endRadius: 520)
                .ignoresSafeArea()
                .animation(.easeInOut(duration: 0.45), value: result?.correct)
            if let d = done {
                summary(d)
            } else if let r = round {
                play(r)
            }
            Confetti(trigger: party).ignoresSafeArea()
        }
        .task {
            if round == nil { await show(first) }
            // `-revealAll` at launch (CI screenshots): show the whole scene
            if ProcessInfo.processInfo.arguments.contains("-revealAll"), let r = round {
                for _ in 0..<(r.stages.count - 1) { if let s = try? await GameAPI.reveal(r.game) { stage = s } }
                replay(r)
            }
        }
        .onDisappear { snippet.close() }
        // a scene that won't load: quietly swap it for another (once you've guessed, it just says so)
        .onChange(of: snippet.failed) { _, bad in
            guard bad, result == nil, let r = round else { return }
            Task { await skip(r) }
        }
        .sensoryFeedback(.impact, trigger: stage)
        .sensoryFeedback(trigger: haptic) { _, _ in result?.correct == true ? .success : .error }
        .alert("Games", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }

    private var glow: Color {
        if done != nil { return GameTint.gold }
        guard let res = result else { return round.map { GameTint.level($0.level) } ?? GameTint.gold }
        return res.correct ? GameTint.green : GameTint.red
    }

    // MARK: a round

    private func play(_ r: GameRound) -> some View {
        VStack(spacing: 14) {
            // top: leave, which scene, the score
            HStack(spacing: 10) {
                Button {
                    Task {
                        // today's five is only paused; an endless run ends here
                        if let d = await GameAPI.quit(r.game) { withAnimation { done = d } } else { dismiss() }
                    }
                } label: { RoundIcon(symbol: "xmark", size: 36) }
                    .accessibilityLabel("Quit")
                Spacer()
                VStack(spacing: 3) {
                    Text(r.total > 0 ? "SCENE \(r.n) / \(r.total)" : "SCENE \(r.n)").font(.system(size: 13, weight: .heavy)).kerning(1.6)
                    Text(["", "easy", "film fan", "deep cut"][min(3, r.level)].uppercased())
                        .font(.system(size: 9, weight: .heavy)).kerning(1.2)
                        .padding(.horizontal, 7).padding(.vertical, 2)
                        .background(GameTint.level(r.level).opacity(0.18), in: Capsule())
                        .foregroundStyle(GameTint.level(r.level))
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 4) {
                    HStack(spacing: 4) {
                        Image(systemName: "star.fill").font(.system(size: 10, weight: .bold))
                        CountUp(value: result?.score ?? r.score).font(.system(size: 15, weight: .heavy))
                    }
                    .padding(.horizontal, 10).frame(height: 28)
                    .background(GameTint.gold, in: Capsule())
                    .foregroundStyle(.black)
                    if let l = result?.lives ?? r.lives {
                        HStack(spacing: 2) {
                            ForEach(0..<3, id: \.self) { i in
                                Image(systemName: i < l ? "heart.fill" : "heart").font(.system(size: 10))
                                    .foregroundStyle(i < l ? GameTint.red : Theme.faint)
                            }
                        }
                        .accessibilityLabel("\(l) lives")
                    }
                }
            }

            screen(r)

            // how much you've seen: frames of film, lit up as you reveal
            if result == nil {
                HStack(spacing: 5) {
                    ForEach(r.stages.indices, id: \.self) { i in
                        let on = i <= stage
                        VStack(spacing: 3) {
                            Text(short(r.stages[i])).font(.system(size: 11, weight: .heavy)).monospacedDigit()
                            Text("\(r.points[i])").font(.system(size: 9, weight: .semibold)).monospacedDigit().opacity(0.7)
                        }
                        .frame(maxWidth: .infinity).frame(height: 40)
                        .background(on ? AnyShapeStyle(GameTint.gold) : AnyShapeStyle(Color.white.opacity(0.06)), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                        .foregroundStyle(on ? .black : Theme.dim)
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(i == stage ? Color.white.opacity(0.7) : .clear, lineWidth: 1.5))
                    }
                }
                .animation(.spring(duration: 0.3, bounce: 0.35), value: stage)
            }

            // four guesses, two by two
            LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)], spacing: 8) {
                ForEach(Array(r.options.enumerated()), id: \.offset) { i, o in
                    Button { answer(r, i) } label: { option(o, i) }
                        .buttonStyle(PressScale())
                        .disabled(result != nil || busy || skipping)
                }
            }

            Spacer(minLength: 0)

            if let res = result {
                Button {
                    Task {
                        if let d = res.done { withAnimation { done = d } } else if let n = res.next { await show(n) }
                    }
                } label: { Text(res.done != nil ? "See how you did" : "Next scene") }
                    .buttonStyle(PillButton())
            } else if stage < r.stages.count - 1 {
                Button { reveal(r) } label: {
                    Label("Show more  (−\(r.points[stage] - r.points[stage + 1]))", systemImage: "eye")
                }
                .buttonStyle(PillButton(primary: false))
                .disabled(busy || skipping || !snippet.ready)
            }
        }
        .padding(.horizontal, Theme.pad)
        .padding(.vertical, 12)
        .frame(maxWidth: 620)
        .animation(.snappy, value: stage)
        .animation(.snappy, value: result?.answer.index)
    }

    private func short(_ s: Double) -> String { s == 0 ? "ALL" : s < 1 ? "0.1s" : "\(Int(s))s" }

    /// the scene: black until you play your bit of it; tap it (anywhere) to play your bit again
    private func screen(_ r: GameRound) -> some View {
        Color.black
            .aspectRatio(16 / 9, contentMode: .fit)
            .overlay {
                SnippetView(player: snippet.player).opacity(snippet.showing ? 1 : 0)
                if !snippet.showing {
                    if snippet.failed && skipping {
                        VStack(spacing: 10) {
                            ProgressView()
                            Text("that scene wouldn't load, getting another…").font(.footnote).foregroundStyle(Theme.dim)
                        }
                    } else if snippet.failed {
                        VStack(spacing: 10) {
                            Label("couldn't load this scene", systemImage: "exclamationmark.triangle").font(.footnote).foregroundStyle(Theme.dim)
                            Button("Try again") { Task { await reload(r) } }.buttonStyle(.bordered)
                        }
                    } else if !snippet.ready {
                        ProgressView()
                    } else {
                        Text(result != nil ? "tap to watch the scene" : "tap to see it again")
                            .font(.caption.weight(.semibold)).foregroundStyle(.white.opacity(0.4))
                    }
                }
            }
            .contentShape(Rectangle())
            .onTapGesture { if snippet.ready && !snippet.showing { replay(r) } }
            // got it: the title's logo drops in from the top, and a save button
            .overlay(alignment: .top) {
                if let res = result, res.correct {
                    TitleLogo(meta: answerMeta(res), maxHeight: 56, maxWidth: 220)
                        .shadow(color: .black.opacity(0.8), radius: 10)
                        .padding(.top, 14)
                        .transition(.move(edge: .top).combined(with: .opacity))
                        .allowsHitTesting(false)
                }
            }
            .overlay(alignment: .topTrailing) {
                if let res = result, res.correct {
                    let m = answerMeta(res)
                    Button {
                        let was = Library.shared.inList(m.id)
                        withAnimation(.snappy) { Library.shared.toggleList(m) }
                        HUD.show(was ? "bookmark.slash" : "bookmark.fill", was ? "Removed from My List" : "Saved to My List")
                    } label: {
                        Image(systemName: Library.shared.inList(m.id) ? "bookmark.fill" : "plus")
                            .font(.system(size: 14, weight: .bold))
                            .frame(width: 34, height: 34).glass(Circle())
                            .contentTransition(.symbolEffect(.replace))
                    }
                    .foregroundStyle(.white)
                    .padding(10)
                    .transition(.scale.combined(with: .opacity))
                    .accessibilityLabel("Add to My List")
                }
            }
            .overlay(alignment: .bottom) {
                if let res = result { verdict(res).padding(10).transition(.scale(scale: 0.6).combined(with: .opacity)) }
            }
            .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous)
                .strokeBorder(result.map { $0.correct ? GameTint.green : GameTint.red } ?? Color.white.opacity(0.08), lineWidth: result == nil ? 1 : 2))
            .shadow(color: (result.map { $0.correct ? GameTint.green : GameTint.red } ?? GameTint.gold).opacity(0.25), radius: 24, y: 6)
            .animation(.spring(duration: 0.5, bounce: 0.3), value: result?.correct)
    }

    private func answerMeta(_ res: GameAnswer) -> MetaPreview {
        MetaPreview(id: res.answer.id, type: .movie, name: res.answer.title, poster: res.answer.poster)
    }

    /// what just happened, said loudly
    private func verdict(_ res: GameAnswer) -> some View {
        let praise = ["In a blink!", "One second!", "Three seconds", "Five seconds", "Got it"][min(4, stage)]
        return HStack(spacing: 8) {
            Image(systemName: res.correct ? "checkmark.seal.fill" : "xmark.seal.fill")
            if res.correct {
                Text(praise)
                if res.gained > 0 { Text("+\(res.gained)").monospacedDigit() }
                if row >= 2 {
                    Label("\(row)", systemImage: "flame.fill").labelStyle(.titleAndIcon).foregroundStyle(.black.opacity(0.7))
                }
            } else {
                Text("Not this time")
            }
        }
        .font(.subheadline.weight(.heavy))
        .foregroundStyle(.black)
        .padding(.horizontal, 14).padding(.vertical, 8)
        .background(res.correct ? GameTint.green : GameTint.red, in: Capsule())
        .shadow(color: .black.opacity(0.4), radius: 8, y: 3)
        .accessibilityElement(children: .combine)
    }

    private func option(_ o: GameRound.Option, _ i: Int) -> some View {
        let right = result?.answer.index == i
        let wrong = result != nil && picked == i && !right
        return VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(["A", "B", "C", "D"][min(3, i)])
                    .font(.system(size: 11, weight: .heavy))
                    .frame(width: 22, height: 22)
                    .background(right ? Color.black.opacity(0.15) : Color.white.opacity(0.1), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                Spacer()
                if right { Image(systemName: "checkmark.circle.fill") }
                if wrong { Image(systemName: "xmark.circle.fill") }
            }
            Spacer(minLength: 0)
            Text(o.title).font(.system(size: 15, weight: .bold)).lineLimit(3).multilineTextAlignment(.leading).lineSpacing(-1)
            if !o.year.isEmpty { Text(o.year).font(.caption.weight(.medium)).opacity(0.6) }
        }
        .padding(12)
        .frame(maxWidth: .infinity, minHeight: 104, alignment: .leading)
        .foregroundStyle(right ? Color.black : wrong ? GameTint.red : Color.white)
        .background(right ? AnyShapeStyle(GameTint.green) : wrong ? AnyShapeStyle(GameTint.red.opacity(0.14)) : AnyShapeStyle(Color.white.opacity(0.06)),
                    in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(wrong ? GameTint.red.opacity(0.8) : Color.white.opacity(right ? 0 : 0.08), lineWidth: wrong ? 1.5 : 1))
        .opacity(result != nil && !right && !wrong ? 0.35 : 1)
        .scaleEffect(right ? 1.03 : 1)
        .animation(.spring(duration: 0.35, bounce: 0.5), value: right)
    }

    private func label(_ s: Double) -> String {
        s == 0 ? "the whole scene" : s < 1 ? "a blink" : "the first \(Int(s)) second\(s == 1 ? "" : "s")"
    }

    // MARK: moves

    private func show(_ r: GameRound) async {
        result = nil
        picked = nil
        stage = r.stage
        round = r
        guard let u = await GameAPI.clip(r) else { error = "couldn't reach the couch server"; return }
        snippet.load(u)
        snippet.play(r.stages[r.stage] == 0 ? nil : r.stages[r.stage])
    }

    @State private var skipping = false
    private func skip(_ r: GameRound) async {
        guard !skipping else { return }
        skipping = true
        defer { skipping = false }
        do { await show(try await GameAPI.skip(r.game)) }
        catch { self.error = error.localizedDescription }
    }

    /// the scene again from the server (a fresh link), at the stage you're on
    private func reload(_ r: GameRound) async {
        guard let u = await GameAPI.clip(r) else { return }
        snippet.load(u)
        replay(r)
    }

    private func replay(_ r: GameRound) {
        let s = result != nil ? 0 : r.stages[stage]
        snippet.play(s == 0 ? nil : s)
    }

    private func reveal(_ r: GameRound) {
        busy = true
        Task {
            do {
                let next = try await GameAPI.reveal(r.game)
                guard round?.clip == r.clip, r.stages.indices.contains(next) else { busy = false; return }
                stage = next
                let duration = r.stages[next]
                snippet.play(duration == 0 ? nil : duration)
            } catch { self.error = error.localizedDescription }
            busy = false
        }
    }

    private func answer(_ r: GameRound, _ i: Int) {
        busy = true
        picked = i
        Task {
            do {
                let a = try await GameAPI.answer(r.game, pick: i)
                row = a.correct ? row + 1 : 0
                withAnimation(.spring(duration: 0.4, bounce: 0.45)) { result = a }
                haptic += 1
                if a.correct { party += 1 }
                snippet.play(nil) // now the whole scene
            } catch {
                picked = nil
                self.error = error.localizedDescription
            }
            busy = false
        }
    }

    // MARK: the end

    private func summary(_ d: GameDone) -> some View {
        let best = d.mode != "daily" && d.score >= d.bestRun && d.score > 0
        return VStack(spacing: 18) {
            Spacer()
            Text(d.mode == "daily" ? "Today's five" : "Run over").font(.headline).foregroundStyle(Theme.dim)
            CountUp(value: d.score)
                .font(.system(size: 76, weight: .black))
                .foregroundStyle(LinearGradient(colors: [.white, GameTint.gold], startPoint: .top, endPoint: .bottom))
                .minimumScaleFactor(0.5).lineLimit(1)
            Text("points · \(d.right) of \(d.rounds) right").font(.subheadline.weight(.medium)).foregroundStyle(Theme.dim)
            ResultDots(results: d.results)
            HStack(spacing: 10) {
                if d.mode == "daily", d.streak > 0 {
                    Label("\(d.streak) day streak", systemImage: "flame.fill").chip(GameTint.flame)
                }
                if let r = d.rank {
                    Label("#\(r) \(d.mode == "daily" ? "today" : "all time")", systemImage: "trophy.fill").chip(GameTint.gold)
                }
                if best { Label("Your best run", systemImage: "star.fill").chip(GameTint.violet) }
            }
            Spacer()
            ShareCardButton(d: GameCardData(daily: d.mode == "daily", score: d.score, right: d.right, rounds: d.rounds, results: d.results,
                                            streak: d.streak, rank: d.rank, name: Account.shared.discord?.name ?? "", day: GameCardData.day()))
            if d.mode != "daily" {
                Button {
                    Task {
                        do {
                            let r = try await GameAPI.start(daily: false)
                            done = nil
                            row = 0
                            await show(r)
                        } catch { self.error = error.localizedDescription }
                    }
                } label: { Label("Go again", systemImage: "arrow.clockwise") }
                    .buttonStyle(PillButton(primary: false))
            }
            Button("Done") { dismiss() }.buttonStyle(PillButton())
        }
        .padding(Theme.pad)
        .frame(maxWidth: 560)
        .onAppear {
            snippet.close()
            if best || d.right * 5 >= d.rounds * 3, d.right > 0 { party += 1 }
        }
    }
}

extension View {
    /// a small tinted tag
    func chip(_ tint: Color) -> some View {
        font(.footnote.weight(.bold)).foregroundStyle(tint)
            .padding(.horizontal, 10).padding(.vertical, 6)
            .background(tint.opacity(0.15), in: Capsule())
    }
}
