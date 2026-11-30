// The "now playing" Live Activity: Dynamic Island and Lock Screen. The clock
// runs on its own from the last sample; the app only updates on pause, play
// and seek. (Free for everyone.)

import ActivityKit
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

private extension CouchActivityAttributes.ContentState {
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

struct NowPlayingActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: CouchActivityAttributes.self) { context in
            let tint = Color(hex: context.attributes.tint)
            // Lock Screen / banner: the title's artwork across the back, its
            // poster-shaped thumb, then the words and the line
            let art = context.attributes.image.flatMap { UIImage(contentsOfFile: Shared.folder.appendingPathComponent($0).path) }
            // (the clock ran out with the app shut: show it as stopped, not a full bar)
            let over = context.isStale && !context.state.paused
            HStack(spacing: 14) {
                ZStack {
                    if let art {
                        Image(uiImage: art).resizable().scaledToFill()
                    } else {
                        LinearGradient(colors: [Color(white: 0.32), Color(white: 0.16)], startPoint: .topLeading, endPoint: .bottomTrailing)
                        Image(systemName: "sofa.fill").font(.title3).foregroundStyle(.white.opacity(0.85))
                    }
                }
                .frame(width: 92, height: 56)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.white.opacity(0.14), lineWidth: 0.5))
                VStack(alignment: .leading, spacing: 3) {
                    Text(context.attributes.title)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(1)
                    if !context.attributes.subtitle.isEmpty {
                        Text(context.attributes.subtitle)
                            .font(.caption)
                            .foregroundStyle(.white.opacity(0.7))
                            .lineLimit(1)
                    }
                    Spacer(minLength: 2)
                    HStack(spacing: 8) {
                        Image(systemName: context.state.paused || over ? "pause.fill" : "play.fill")
                            .font(.caption2.weight(.bold))
                            .foregroundStyle(.white.opacity(0.85))
                        if over {
                            Capsule().fill(.white.opacity(0.25)).frame(height: 4)
                        } else {
                            ProgressLine(state: context.state, tint: .white)
                            TimeLeft(state: context.state)
                                .font(.caption2.weight(.semibold))
                                .foregroundStyle(.white.opacity(0.7))
                                .frame(width: 52, alignment: .trailing)
                        }
                    }
                }
                .frame(height: 56)
            }
            .foregroundStyle(.white)
            .padding(14)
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
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    ZStack {
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .fill(LinearGradient(colors: [tint, tint.opacity(0.5)], startPoint: .topLeading, endPoint: .bottomTrailing))
                        Image(systemName: "sun.max.fill")
                            .font(.title3)
                            .foregroundStyle(.white)
                    }
                    .frame(width: 44, height: 44)
                    .padding(.leading, 4)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Image(systemName: context.state.paused ? "pause.circle.fill" : "waveform")
                        .font(.title2)
                        .foregroundStyle(tint)
                        .padding(.trailing, 4)
                }
                DynamicIslandExpandedRegion(.center) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(context.attributes.title)
                            .font(.headline)
                            .lineLimit(1)
                        if !context.attributes.subtitle.isEmpty {
                            Text(context.attributes.subtitle)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .lineLimit(1)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    HStack(spacing: 10) {
                        ProgressLine(state: context.state, tint: .white)
                        TimeLeft(state: context.state)
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .frame(width: 58, alignment: .trailing)
                    }
                    .padding(.horizontal, 6)
                }
            } compactLeading: {
                Image(systemName: context.state.paused ? "pause.fill" : "play.fill")
                    .foregroundStyle(tint)
            } compactTrailing: {
                TimeLeft(state: context.state)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(tint)
                    .frame(maxWidth: 46)
            } minimal: {
                Image(systemName: context.state.paused ? "pause.fill" : "play.fill")
                    .foregroundStyle(tint)
            }
            .keylineTint(.white)
        }
    }
}
