// The "now playing" Live Activity: Dynamic Island and Lock Screen. The clock
// runs on its own from the last sample; the app only updates on pause, play
// and seek. (Free for everyone.)

import ActivityKit
import AppIntents
import SwiftUI
import WidgetKit

extension Color {
    init(hex: String) {
        let s = hex.trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        var v: UInt64 = 0
        Scanner(string: s).scanHexInt64(&v)
        let r, g, b: Double
        if s.count == 3 {
            r = Double((v >> 8) & 0xF) / 15
            g = Double((v >> 4) & 0xF) / 15
            b = Double(v & 0xF) / 15
        } else {
            r = Double((v >> 16) & 0xFF) / 255
            g = Double((v >> 8) & 0xFF) / 255
            b = Double(v & 0xFF) / 255
        }
        self.init(red: r, green: g, blue: b)
    }
}

extension CouchActivityAttributes.ContentState {
    /// when the video "started", given the sampled position
    var startDate: Date { sampledAt.addingTimeInterval(-position) }
    var endDate: Date { startDate.addingTimeInterval(max(duration, position + 1)) }
    var hasLength: Bool { duration > 1 }
}

struct ProgressLine: View {
    let state: CouchActivityAttributes.ContentState
    let tint: Color

    var body: some View {
        if state.hasLength {
            if state.paused {
                ProgressView(value: min(state.position, state.duration), total: state.duration)
                    .tint(tint)
            } else {
                ProgressView(timerInterval: state.startDate ... state.endDate, countsDown: false) {
                    EmptyView()
                } currentValueLabel: {
                    EmptyView()
                }
                .tint(tint)
            }
        }
    }
}

struct TimeLeft: View {
    let state: CouchActivityAttributes.ContentState

    var body: some View {
        if !state.hasLength {
            Image(systemName: "waveform")
        } else if state.paused {
            Text(Self.format(state.duration - state.position)).monospacedDigit()
        } else {
            Text(timerInterval: Date() ... state.endDate, countsDown: true)
                .monospacedDigit()
                .multilineTextAlignment(.trailing)
        }
    }

    static func format(_ s: Double) -> String {
        let t = max(0, Int(s))
        return t >= 3600 ? String(format: "%d:%02d:%02d", t / 3600, (t % 3600) / 60, t % 60) : String(format: "%d:%02d", t / 60, t % 60)
    }
}

/// The title's artwork (saved by the app), or the couch mark.
struct ActivityArt: View {
    let file: String?
    var radius: CGFloat = 8

    static func image(_ file: String?) -> UIImage? {
        file.flatMap { UIImage(contentsOfFile: Shared.folder.appendingPathComponent($0).path) }
    }

    var body: some View {
        ZStack {
            if let ui = Self.image(file) {
                Image(uiImage: ui).resizable().scaledToFill()
            } else {
                LinearGradient(colors: [Color(white: 0.32), Color(white: 0.16)], startPoint: .topLeading, endPoint: .bottomTrailing)
                Image(systemName: "sofa.fill").font(.caption).foregroundStyle(.white.opacity(0.85))
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: radius, style: .continuous))
    }
}

/// Back, play or pause, forward, and the next episode when there is one.
struct ActivityControls: View {
    let paused: Bool
    let hasNext: Bool
    var size: CGFloat = 17
    /// the other device this card is a remote for (nil: this phone's own player)
    var device: String? = nil

    private func key(_ symbol: String, _ label: String, _ intent: PlayerControlIntent, big: Bool = false) -> some View {
        Button(intent: intent) {
            Image(systemName: symbol)
                .font(.system(size: big ? size + 5 : size, weight: .semibold))
                .frame(width: big ? 44 : 38, height: 34)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }

    var body: some View {
        HStack(spacing: 6) {
            key("gobackward.10", "Back 10 seconds", PlayerControlIntent("skip", seconds: -10, device: device))
            key(paused ? "play.fill" : "pause.fill", paused ? "Play" : "Pause", PlayerControlIntent("pause", device: device), big: true)
            key("goforward.10", "Forward 10 seconds", PlayerControlIntent("skip", seconds: 10, device: device))
            if device == nil, hasNext { key("forward.end.fill", "Next episode", PlayerControlIntent("next")) }
            if let device {
                // carry it over to this phone
                Button(intent: PlayHereIntent(device: device)) {
                    Label("Play here", systemImage: "iphone")
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 10).frame(height: 28)
                        .background(.white, in: Capsule())
                        .foregroundStyle(.black)
                }
                .buttonStyle(.plain)
                .padding(.leading, 6)
            }
        }
        .foregroundStyle(.white)
    }
}

/// "Playing on Sultan's PC": the other device this card is a remote for.
struct OnDevice: View {
    let name: String
    let kind: String?
    var body: some View {
        Label("Playing on \(name)", systemImage: kind == "mac" ? "macbook" : kind == "ipad" ? "ipad" : kind == "iphone" ? "iphone" : kind == "tv" ? "tv" : "desktopcomputer")
            .font(.caption2.weight(.semibold))
            .lineLimit(1)
    }
}

/// How far in, as a ring (the Island's smallest form).
struct ActivityRing: View {
    let state: CouchActivityAttributes.ContentState
    let tint: Color

    var body: some View {
        ZStack {
            if state.hasLength, !state.paused {
                ProgressView(timerInterval: state.startDate ... state.endDate, countsDown: false) { EmptyView() } currentValueLabel: { EmptyView() }
                    .progressViewStyle(.circular)
                    .tint(tint)
            } else {
                ProgressView(value: state.hasLength ? min(state.position, state.duration) : 0, total: max(1, state.duration))
                    .progressViewStyle(.circular)
                    .tint(tint)
            }
            Image(systemName: state.paused ? "pause.fill" : "sofa.fill").font(.system(size: 8, weight: .bold)).foregroundStyle(.white)
        }
    }
}

struct NowPlayingActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: CouchActivityAttributes.self) { context in
            let tint = Color(hex: context.attributes.tint)
            let art = ActivityArt.image(context.attributes.image)
            // (the clock ran out with the app shut, or it sat paused: stopped, not a full bar)
            let over = context.isStale
            let paused = context.state.paused || over
            VStack(spacing: 10) {
                HStack(spacing: 12) {
                    ActivityArt(file: context.attributes.image, radius: 10)
                        .frame(width: 84, height: 50)
                        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.white.opacity(0.14), lineWidth: 0.5))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(context.attributes.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                        if !context.attributes.subtitle.isEmpty {
                            Text(context.attributes.subtitle).font(.caption).foregroundStyle(.white.opacity(0.7)).lineLimit(1)
                        }
                        if let d = context.attributes.device { OnDevice(name: d, kind: context.attributes.deviceKind).foregroundStyle(tint) }
                    }
                    Spacer(minLength: 4)
                    if !over {
                        TimeLeft(state: context.state)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.white.opacity(0.75))
                            .frame(width: 56, alignment: .trailing)
                    }
                }
                if over {
                    Capsule().fill(.white.opacity(0.22)).frame(height: 4)
                } else {
                    ProgressLine(state: context.state, tint: tint)
                    ActivityControls(paused: context.state.paused, hasNext: context.attributes.hasNext ?? false, device: context.attributes.deviceId)
                }
            }
            .foregroundStyle(.white)
            .padding(14)
            .opacity(paused ? 0.72 : 1)
            .background {
                if let art {
                    // the artwork, soft and dark, behind everything
                    Image(uiImage: art).resizable().scaledToFill().blur(radius: 28).overlay(Color.black.opacity(0.55))
                }
            }
            .activityBackgroundTint(art == nil ? .black.opacity(0.78) : .black.opacity(0.35))
            .activitySystemActionForegroundColor(.white)
        } dynamicIsland: { context in
            let tint = Color(hex: context.attributes.tint)
            let paused = context.state.paused || context.isStale
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    ActivityArt(file: context.attributes.image, radius: 9)
                        .frame(width: 62, height: 40)
                        .padding(.leading, 4)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    TimeLeft(state: context.state)
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(tint)
                        .frame(maxWidth: 60, alignment: .trailing)
                        .padding(.trailing, 4)
                }
                DynamicIslandExpandedRegion(.center) {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(context.attributes.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                        if let d = context.attributes.device {
                            OnDevice(name: d, kind: context.attributes.deviceKind).foregroundStyle(tint)
                        } else if !context.attributes.subtitle.isEmpty {
                            Text(context.attributes.subtitle).font(.caption2).foregroundStyle(.secondary).lineLimit(1)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(spacing: 6) {
                        ProgressLine(state: context.state, tint: tint)
                        ActivityControls(paused: context.state.paused, hasNext: context.attributes.hasNext ?? false, device: context.attributes.deviceId)
                    }
                    .padding(.horizontal, 6)
                    .opacity(paused ? 0.75 : 1)
                }
            } compactLeading: {
                // the tiny poster
                ActivityArt(file: context.attributes.image, radius: 4)
                    .frame(width: 30, height: 20)
                    .opacity(paused ? 0.6 : 1)
            } compactTrailing: {
                if paused {
                    Image(systemName: "pause.fill").font(.caption2).foregroundStyle(tint)
                } else {
                    TimeLeft(state: context.state)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(tint)
                        .frame(maxWidth: 46)
                }
            } minimal: {
                ActivityRing(state: context.state, tint: tint).frame(width: 20, height: 20)
            }
            .keylineTint(tint)
        }
    }
}

/// A watch party's countdown: the title and who's hosting, with a clock that ticks by itself.
struct PartyCountdownActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: PartyAttributes.self) { context in
            let soon = context.state.at > .now
            HStack(spacing: 12) {
                ActivityArt(file: context.attributes.image, radius: 10)
                    .frame(width: 84, height: 50)
                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.white.opacity(0.14), lineWidth: 0.5))
                VStack(alignment: .leading, spacing: 2) {
                    Text("WATCH PARTY").font(.system(size: 10, weight: .heavy)).kerning(0.6).foregroundStyle(.white.opacity(0.6))
                    Text(context.attributes.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                    Text("\(context.attributes.host)" + (context.state.going > 1 ? " · \(context.state.going) in" : "")).font(.caption).foregroundStyle(.white.opacity(0.7)).lineLimit(1)
                }
                Spacer(minLength: 4)
                if soon {
                    Text(context.state.at, style: .timer)
                        .font(.system(size: 26, weight: .bold, design: .rounded)).monospacedDigit()
                        .multilineTextAlignment(.trailing).frame(maxWidth: 110, alignment: .trailing)
                } else {
                    Text("On now").font(.headline.weight(.bold))
                }
            }
            .padding(14)
            .foregroundStyle(.white)
            .activityBackgroundTint(.black.opacity(0.75))
            .activitySystemActionForegroundColor(.white)
            .widgetURL(URL(string: "couch://title/\(context.attributes.type)/\(context.attributes.metaId)"))
        } dynamicIsland: { context in
            DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    ActivityArt(file: context.attributes.image, radius: 8).frame(width: 64, height: 40)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Text(context.state.at, style: .timer).font(.title3.weight(.bold)).monospacedDigit().frame(maxWidth: 90, alignment: .trailing)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(context.attributes.title).font(.subheadline.weight(.semibold)).lineLimit(1)
                        Text("Watch party · \(context.attributes.host)" + (context.state.going > 1 ? " · \(context.state.going) in" : "")).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            } compactLeading: {
                Image(systemName: "party.popper.fill").foregroundStyle(.white)
            } compactTrailing: {
                Text(context.state.at, style: .timer).monospacedDigit().frame(maxWidth: 52).font(.caption.weight(.semibold))
            } minimal: {
                Image(systemName: "party.popper.fill").foregroundStyle(.white)
            }
            .widgetURL(URL(string: "couch://title/\(context.attributes.type)/\(context.attributes.metaId)"))
        }
    }
}
