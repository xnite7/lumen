// The player's panels: Audio & Subtitles (two columns over the whole
// screen), Speed (a slider across the foot), and the clip editor (the film
// in a frame, its start and end either side, a strip to set them on).
// The player itself is UIKit; these are laid over it while one is open.

import SwiftUI
import UIKit

@MainActor @Observable
final class PlayerPanels {
    enum Open { case none, tracks, speed, clip, moment }
    struct Item: Identifiable, Hashable {
        let id: Int
        let title: String
        var on: Bool
        /// showing with the first one, at the top of the picture (a second language)
        var second = false
    }

    var open: Open = .none
    // audio & subtitles
    var audio: [Item] = []
    var subs: [Item] = []
    /// more subtitles are on their way
    var looking = false
    /// clearer voices
    var voices = false
    var setVoices: (Bool) -> Void = { _ in }
    // speed
    var speed: Double = 1
    static let speeds: [Double] = [0.5, 0.75, 1, 1.25, 1.5, 2]
    // the clip being cut: the stretch of film it can come from, where it starts and ends, where the film is now
    var span: ClosedRange<Double> = 0...1
    var start: Double = 0
    var end: Double = 0
    var at: Double = 0
    var paused = false
    static let longest: Double = 45
    static let shortest: Double = 3
    /// how much of the screen is kept clear around the film while cutting (left, top, right, bottom)
    static func margins(landscape: Bool) -> (CGFloat, CGFloat, CGFloat, CGFloat) {
        landscape ? (0.27, 0.2, 0.27, 0.28) : (0.06, 0.2, 0.06, 0.46)
    }

    // what the player does for them
    var pickAudio: (Int) -> Void = { _ in }
    var pickSub: (Int?) -> Void = { _ in }
    /// a second language at the same time (nil: just the one)
    var pickSecond: (Int?) -> Void = { _ in }
    /// where a moment you leave goes, and leaving it: an emoji, or words
    var momentAt: Double = 0
    var leaveMoment: (String, String) -> Void = { _, _ in }
    var nudgeSubs: (Double) -> Void = { _ in }
    /// your own subtitle file (from Files)
    var addSubFile: () -> Void = {}
    /// another copy of the same film or episode (this one's in the wrong language, or looks bad)
    var another: () -> Void = {}
    var setSpeed: (Double) -> Void = { _ in }
    var seek: (Double) -> Void = { _ in }
    var togglePause: () -> Void = {}
    /// "save" | "share" | "cancel"
    var clipDone: (String) -> Void = { _ in }
    var close: () -> Void = {}

    static func clock(_ s: Double) -> String {
        let t = max(0, Int(s.isFinite ? s : 0))
        return t >= 3600 ? String(format: "%d:%02d:%02d", t / 3600, (t % 3600) / 60, t % 60) : String(format: "%d:%02d", t / 60, t % 60)
    }
}

struct PlayerPanelsView: View {
    let model: PlayerPanels

    var body: some View {
        ZStack {
            switch model.open {
            case .none: EmptyView()
            case .tracks: TracksPanel(model: model).transition(.opacity)
            case .speed: SpeedPanel(model: model).transition(.move(edge: .bottom).combined(with: .opacity))
            case .clip: ClipEditor(model: model).transition(.opacity)
            case .moment: MomentPanel(model: model).transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .foregroundStyle(.white)
        .environment(\.colorScheme, .dark)
        .animation(.easeOut(duration: 0.22), value: model.open)
    }
}

// MARK: Audio & Subtitles

private struct TracksPanel: View {
    let model: PlayerPanels

    /// A second language, on or off (it sits at the top of the picture, the first one at the foot).
    private func second(_ t: PlayerPanels.Item) {
        let on = !t.second
        model.pickSecond(on ? t.id : nil)
        for i in model.subs.indices { model.subs[i].second = on && model.subs[i].id == t.id }
    }

    /// `both`: this one can show with the first one (and whether it does)
    private func row(_ title: String, on: Bool, both: Bool? = nil, second: @escaping () -> Void = {}, action: @escaping () -> Void) -> some View {
        HStack(spacing: 0) {
            choice(title, on: on, action: action)
            if let both {
                Button(action: second) {
                    Text(both ? "Both" : "+ Both").font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(both ? .black : .white.opacity(0.75))
                        .padding(.horizontal, 11).frame(height: 28)
                        .background(both ? Color.white : Color.white.opacity(0.12), in: Capsule())
                        .frame(height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(both ? "Showing with the other subtitles" : "Show with the other subtitles")
            }
        }
    }

    private func choice(_ title: String, on: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: "checkmark").font(.system(size: 17, weight: .semibold)).opacity(on ? 1 : 0).frame(width: 24)
                Text(title).font(.system(size: 17, weight: on ? .bold : .regular)).foregroundStyle(on ? .white : .white.opacity(0.7))
                    .lineLimit(1)
                Spacer(minLength: 0)
            }
            .frame(height: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func column<C: View>(_ title: String, @ViewBuilder rows: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.system(size: 22, weight: .bold)).padding(.leading, 6)
            ScrollView(showsIndicators: false) {
                VStack(alignment: .leading, spacing: 0) { rows() }.padding(.bottom, 30)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    var body: some View {
        ZStack(alignment: .topTrailing) {
            Color(white: 0.07).opacity(0.97).ignoresSafeArea()
            HStack(alignment: .top, spacing: 26) {
                column("Audio") {
                    if model.audio.isEmpty { Text("Only one").foregroundStyle(.white.opacity(0.5)).padding(.leading, 36).frame(height: 44) }
                    ForEach(model.audio) { t in
                        row(t.title, on: t.on) {
                            model.pickAudio(t.id)
                            for i in model.audio.indices { model.audio[i].on = model.audio[i].id == t.id }
                        }
                    }
                    // what people say comes forward, over the music and the noise
                    Button { model.voices.toggle(); model.setVoices(model.voices) } label: {
                        HStack(spacing: 12) {
                            Image(systemName: "waveform").font(.system(size: 16, weight: .semibold)).frame(width: 24)
                            Text("Clearer voices").font(.system(size: 17)).lineLimit(1).minimumScaleFactor(0.75)
                            Spacer(minLength: 0)
                            Text(model.voices ? "On" : "Off").font(.system(size: 15, weight: .semibold)).foregroundStyle(model.voices ? .white : .white.opacity(0.5))
                        }
                        .foregroundStyle(.white.opacity(model.voices ? 1 : 0.7))
                        .frame(height: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(model.voices ? .isSelected : [])
                    // nothing here you can follow, or it just looks bad: there's nearly always another one
                    Button { model.another() } label: {
                        HStack(spacing: 12) {
                            Image(systemName: "arrow.triangle.2.circlepath").font(.system(size: 16, weight: .semibold)).frame(width: 24)
                            Text("Try another copy").font(.system(size: 17)).lineLimit(1).minimumScaleFactor(0.75)
                            Spacer(minLength: 0)
                        }
                        .foregroundStyle(.white.opacity(0.7))
                        .frame(height: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
                column("Subtitles") {
                    let none = !model.subs.contains { $0.on }
                    row("Off", on: none) {
                        model.pickSub(nil)
                        for i in model.subs.indices { model.subs[i].on = false }
                    }
                    ForEach(model.subs) { t in
                        row(t.title, on: t.on, both: none || t.on ? nil : t.second, second: { second(t) }) {
                            model.pickSub(t.id)
                            for i in model.subs.indices { model.subs[i].on = model.subs[i].id == t.id }
                        }
                    }
                    if model.looking {
                        HStack(spacing: 12) {
                            ProgressView().controlSize(.small).tint(.white).frame(width: 24)
                            Text("Looking for more…").font(.system(size: 17)).lineLimit(1)
                        }
                        .foregroundStyle(.white.opacity(0.5))
                        .frame(height: 44)
                    }
                    // your own file: .srt, .vtt, .ass, from Files (iCloud Drive, Downloads, AirDrop)
                    Button { model.addSubFile() } label: {
                        HStack(spacing: 12) {
                            Image(systemName: "plus").font(.system(size: 17, weight: .semibold)).frame(width: 24)
                            Text("Add your own…").font(.system(size: 17))
                            Spacer(minLength: 0)
                        }
                        .foregroundStyle(.white.opacity(0.7))
                        .frame(height: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if !none {
                        // words out of step with the picture: bring them earlier or later
                        Divider().overlay(.white.opacity(0.2)).padding(.vertical, 10)
                        HStack(spacing: 10) {
                            Text("Timing").font(.subheadline).foregroundStyle(.white.opacity(0.7)).padding(.leading, 36)
                            Spacer(minLength: 0)
                            Button { model.nudgeSubs(-0.1) } label: { Label("Earlier", systemImage: "minus").font(.subheadline.weight(.semibold)) }
                                .buttonStyle(.bordered)
                            Button { model.nudgeSubs(0.1) } label: { Label("Later", systemImage: "plus").font(.subheadline.weight(.semibold)) }
                                .buttonStyle(.bordered)
                        }
                        .tint(.white)
                    }
                }
            }
            .padding(.horizontal, 28)
            .padding(.top, 26)
            .padding(.trailing, 44)
            Button { model.close() } label: {
                Image(systemName: "xmark").font(.system(size: 20, weight: .regular)).frame(width: 48, height: 48).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .padding(.trailing, 14).padding(.top, 12)
            .accessibilityLabel("Close")
        }
    }
}

// MARK: Speed

private struct SpeedPanel: View {
    let model: PlayerPanels
    @State private var drag: Double?

    private var index: Double {
        drag ?? Double(PlayerPanels.speeds.firstIndex { abs($0 - model.speed) < 0.01 } ?? 2)
    }
    private func name(_ s: Double) -> String { s == 1 ? "1x" : String(format: "%gx", s) }

    var body: some View {
        VStack(spacing: 0) {
            // (a tap anywhere above closes it)
            Color.black.opacity(0.001).contentShape(Rectangle()).onTapGesture { model.close() }
            HStack(alignment: .top, spacing: 14) {
                VStack(spacing: 14) {
                    GeometryReader { g in
                        let n = Double(PlayerPanels.speeds.count - 1)
                        let x = g.size.width * index / n
                        ZStack(alignment: .leading) {
                            Capsule().fill(.white.opacity(0.18)).frame(height: 6)
                            Capsule().fill(.white).frame(width: max(0, x), height: 6)
                            RoundedRectangle(cornerRadius: 12, style: .continuous).fill(.white).frame(width: 40, height: 26).offset(x: x - 20)
                        }
                        .frame(height: 30)
                        .contentShape(Rectangle())
                        .gesture(DragGesture(minimumDistance: 0)
                            .onChanged { v in drag = min(n, max(0, Double(v.location.x / g.size.width) * n)) }
                            .onEnded { _ in
                                let i = Int((drag ?? 2).rounded())
                                withAnimation(.snappy(duration: 0.2)) { drag = nil; model.speed = PlayerPanels.speeds[i] }
                                model.setSpeed(PlayerPanels.speeds[i])
                            })
                    }
                    .frame(height: 30)
                    HStack(spacing: 0) {
                        ForEach(Array(PlayerPanels.speeds.enumerated()), id: \.offset) { i, s in
                            let on = Int(index.rounded()) == i
                            VStack(spacing: 4) {
                                Text(name(s)).font(.system(size: 15, weight: on ? .bold : .regular)).foregroundStyle(on ? .white : .white.opacity(0.55))
                                Text(s == 1 ? "Normal" : " ").font(.caption).opacity(on ? 1 : 0)
                            }
                            .frame(maxWidth: i == 0 || i == PlayerPanels.speeds.count - 1 ? 40 : .infinity)
                            .contentShape(Rectangle())
                            .onTapGesture {
                                withAnimation(.snappy(duration: 0.2)) { model.speed = s }
                                model.setSpeed(s)
                            }
                        }
                    }
                }
                .frame(maxWidth: 520)
                .padding(.leading, 30)
                Button { model.close() } label: {
                    Image(systemName: "xmark").font(.system(size: 18)).frame(width: 44, height: 30).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Close")
            }
            .frame(maxWidth: .infinity)
            .padding(.top, 24).padding(.bottom, 18)
            .background(Color(white: 0.12), in: UnevenRoundedRectangle(topLeadingRadius: 18, topTrailingRadius: 18))
            .sensoryFeedback(.selection, trigger: Int(index.rounded()))
        }
        .ignoresSafeArea(edges: .bottom)
    }
}

// MARK: Clip a Moment

private struct ClipEditor: View {
    let model: PlayerPanels
    @State private var grab = 0 // 1: the start handle, 2: the end handle

    private let green = Color(red: 0.16, green: 0.72, blue: 0.42)
    private let red = Color(red: 0.9, green: 0.22, blue: 0.24)

    private func stamp(_ label: String, _ t: Double, _ tint: Color) -> some View {
        VStack(spacing: 4) {
            Text(label).font(.system(size: 17, weight: .bold)).foregroundStyle(tint)
            Text(PlayerPanels.clock(t)).font(.system(size: 34, weight: .regular)).monospacedDigit().contentTransition(.numericText())
        }
    }

    private func handle(_ tint: Color) -> some View {
        RoundedRectangle(cornerRadius: 8, style: .continuous).fill(tint)
            .overlay(Image(systemName: "arrowtriangle.left.and.line.vertical.and.arrowtriangle.right.fill").font(.system(size: 11)).foregroundStyle(.black.opacity(0.45)))
    }

    /// the strip: the stretch of film the clip can come from, with what's picked framed on it
    private var strip: some View {
        GeometryReader { g in
            let w = g.size.width, len = max(1, model.span.upperBound - model.span.lowerBound)
            let x = { (t: Double) -> CGFloat in CGFloat((t - model.span.lowerBound) / len) * w }
            let time = { (px: CGFloat) -> Double in model.span.lowerBound + Double(min(1, max(0, px / w))) * len }
            let a = x(model.start), b = x(model.end)
            ZStack(alignment: .leading) {
                // the film, as marks along the strip (one every five seconds)
                HStack(spacing: 0) {
                    ForEach(0..<max(1, Int(len / 5)), id: \.self) { i in
                        Rectangle().fill(.white.opacity(i.isMultiple(of: 2) ? 0.16 : 0.1))
                    }
                }
                .frame(height: 40)
                .clipShape(RoundedRectangle(cornerRadius: 4))
                // what's picked
                RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.white.opacity(0.85), lineWidth: 2.5)
                    .frame(width: max(64, b - a + 8), height: 60).offset(x: a - 4)
                handle(green).frame(width: 30, height: 48).offset(x: a)
                handle(red).frame(width: 30, height: 48).offset(x: b - 30)
                // where the film is now
                if model.at >= model.start, model.at <= model.end {
                    Capsule().fill(.white).frame(width: 3, height: 52).offset(x: min(b - 32, max(a + 31, x(model.at))))
                }
            }
            .frame(height: 60)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0)
                .onChanged { v in
                    if grab == 0 { grab = abs(v.startLocation.x - a) <= abs(v.startLocation.x - b) ? 1 : 2 }
                    let t = time(v.location.x)
                    if grab == 1 {
                        model.start = min(max(model.span.lowerBound, t), model.end - PlayerPanels.shortest)
                        if model.end - model.start > PlayerPanels.longest { model.end = model.start + PlayerPanels.longest }
                        model.seek(model.start)
                    } else {
                        model.end = max(min(model.span.upperBound, t), model.start + PlayerPanels.shortest)
                        if model.end - model.start > PlayerPanels.longest { model.start = model.end - PlayerPanels.longest }
                        model.seek(max(model.start, model.end - 2))
                    }
                }
                .onEnded { _ in
                    grab = 0
                    // (let go: it plays from the start of what's picked)
                    model.seek(model.start)
                })
        }
        .frame(height: 60)
        .sensoryFeedback(.selection, trigger: Int(model.start) + Int(model.end))
    }

    var body: some View {
        GeometryReader { g in
            let wide = g.size.width > g.size.height
            let m = PlayerPanels.margins(landscape: wide)
            let box = CGRect(x: g.size.width * m.0, y: g.size.height * m.1, width: g.size.width * (1 - m.0 - m.2), height: g.size.height * (1 - m.1 - m.3))
            ZStack(alignment: .topLeading) {
                // the film shows through the frame; everything else is the editor's own dark
                Color.black.mask {
                    Rectangle().overlay { RoundedRectangle(cornerRadius: 10, style: .continuous).frame(width: box.width, height: box.height).position(x: box.midX, y: box.midY).blendMode(.destinationOut) }
                        .compositingGroup()
                }
                .ignoresSafeArea()
                LinearGradient(colors: [.clear, Color(white: 0.1)], startPoint: .center, endPoint: .bottom).ignoresSafeArea().allowsHitTesting(false)
                    .mask {
                        Rectangle().overlay { Rectangle().frame(width: box.width, height: box.height).position(x: box.midX, y: box.midY).blendMode(.destinationOut) }.compositingGroup()
                    }
                // the frame, with pause and "from the start" in its corners
                RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.white.opacity(0.4), lineWidth: 1.5)
                    .frame(width: box.width, height: box.height).position(x: box.midX, y: box.midY)
                    .allowsHitTesting(false)
                HStack {
                    Button { model.togglePause() } label: {
                        Image(systemName: model.paused ? "play.fill" : "pause.fill").font(.system(size: 22)).frame(width: 48, height: 48).contentShape(Rectangle())
                            .contentTransition(.symbolEffect(.replace))
                    }
                    .accessibilityLabel(model.paused ? "Play" : "Pause")
                    Spacer()
                    Button { model.seek(model.start) } label: {
                        Image(systemName: "arrow.counterclockwise.circle").font(.system(size: 26)).frame(width: 48, height: 48).contentShape(Rectangle())
                    }
                    .accessibilityLabel("From the start")
                }
                .buttonStyle(.plain)
                .shadow(color: .black.opacity(0.6), radius: 4)
                .padding(.horizontal, 6)
                .frame(width: box.width)
                .position(x: box.midX, y: box.maxY - 30)

                // the bar across the top
                HStack {
                    Button { model.clipDone("cancel") } label: {
                        Image(systemName: "chevron.left").font(.system(size: 20, weight: .medium)).frame(width: 48, height: 44).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Back")
                    Spacer()
                    Button { model.clipDone("share") } label: {
                        Image(systemName: "paperplane").font(.system(size: 19)).frame(width: 46, height: 44).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Save and share")
                    Button { model.clipDone("save") } label: {
                        Text("Save").font(.system(size: 17, weight: .semibold)).foregroundStyle(.black)
                            .padding(.horizontal, 20).frame(height: 42).background(.white, in: RoundedRectangle(cornerRadius: 5))
                    }
                    .buttonStyle(.plain)
                }
                .overlay { Text("Clip a Moment").font(.system(size: 17, weight: .semibold)) }
                .padding(.horizontal, 14)
                .frame(height: g.size.height * m.1, alignment: .center)

                // where it starts, where it ends
                if wide {
                    stamp("Start", model.start, green).frame(width: box.minX).position(x: box.minX / 2, y: box.midY)
                    stamp("End", model.end, red).frame(width: g.size.width - box.maxX).position(x: (g.size.width + box.maxX) / 2, y: box.midY)
                } else {
                    HStack {
                        stamp("Start", model.start, green)
                        Spacer()
                        stamp("End", model.end, red)
                    }
                    .padding(.horizontal, 44)
                    .frame(width: g.size.width)
                    .position(x: g.size.width / 2, y: box.maxY + 64)
                }

                // how long it is, over the strip
                VStack(spacing: 8) {
                    Text(PlayerPanels.clock(model.end - model.start)).font(.system(size: 15, weight: .semibold)).monospacedDigit()
                        .contentTransition(.numericText())
                    strip
                }
                .padding(.horizontal, 20)
                .frame(width: g.size.width)
                .position(x: g.size.width / 2, y: g.size.height - (wide ? 56 : 90))
            }
        }
        .animation(.snappy(duration: 0.2), value: Int(model.start))
        .animation(.snappy(duration: 0.2), value: Int(model.end))
    }
}

/// Hands back the subtitle file you chose in Files.
final class SubPicker: NSObject, UIDocumentPickerDelegate {
    var picked: (URL) -> Void = { _ in }
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let u = urls.first else { return }
        let open = u.startAccessingSecurityScopedResource()
        defer { if open { u.stopAccessingSecurityScopedResource() } }
        picked(u)
    }
}
