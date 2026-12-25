// Where were we: back to a show after two weeks or more, its page says what the last few episodes
// you saw were about. Only ones seen to the end; nothing about the one you're in, or past it.
// (The computer's is desktop/src/views/recap.rs: the same rules.)

import SwiftUI

struct Recap: View {
    let away: String
    let episodes: [Episode]

    /// nil: not away long enough, or nothing to say
    @MainActor
    init?(_ m: MetaDetail) {
        guard m.type == .series, let p = Library.shared.resume(m.id) else { return nil }
        let days = Int(Date().timeIntervalSince(p.updated) / 86400)
        guard days >= 14 else { return nil }
        let all = m.seasons.filter { $0 > 0 }.flatMap { m.episodes($0) }
        let seen = { (e: Episode) in Library.shared.isWatched(e.id) }
        // where you are: the one you're in the middle of, or the first after the last one you've seen
        var at: Int?
        if !p.finished, !Library.shared.isWatched(p.videoId) { at = all.firstIndex { $0.id == p.videoId } }
        if at == nil, let done = all.lastIndex(where: { seen($0) }) { at = done + 1 }
        guard let here = at, here < all.count else { return nil }
        var last: [Episode] = []
        for e in all[..<here].reversed() where last.count < 3 && seen(e) {
            if let a = e.about, a.count > 24 { last.insert(e, at: 0) }
        }
        guard !last.isEmpty else { return nil }
        episodes = last
        away = switch days {
        case ..<60: "\(max(2, days / 7)) weeks"
        case ..<365: "\(max(2, days / 30)) months"
        case ..<730: "over a year"
        default: "\(days / 365) years"
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text("Where were we").font(.headline)
                Text("It's been \(away)").font(.footnote).foregroundStyle(Theme.dim)
            }
            .padding(.horizontal, 16)
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: 18) { ForEach(episodes) { one($0) } }
                    .padding(.horizontal, 16)
                    .scrollTargetLayout()
            }
            .scrollTargetBehavior(.viewAligned)
            .defaultScrollAnchor(.trailing)
        }
        .padding(.vertical, 16)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
    }

    private func one(_ e: Episode) -> some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 11) {
                Art(url: e.thumbnail.flatMap(URL.init(string:)), px: 300)
                    .frame(width: 78, height: 44)
                    .clipShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
                VStack(alignment: .leading, spacing: 1) {
                    Text(e.code).font(.caption).foregroundStyle(Theme.faint)
                    Text(e.label).font(.subheadline.weight(.semibold)).lineLimit(1)
                }
                Spacer(minLength: 0)
            }
            Text(e.about ?? "").font(.footnote).lineSpacing(2).foregroundStyle(.white.opacity(0.82)).lineLimit(6)
        }
        .frame(width: 256, alignment: .topLeading)
    }
}
