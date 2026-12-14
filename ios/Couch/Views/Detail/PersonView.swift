// An actor's or creator's page: their picture, a few lines about them, and
// what they're in, best known first. Tap anything to open it.

import SwiftUI

struct PersonView: View {
    let name: String
    struct Info: Decodable {
        let name: String
        var photo: String?
        var bio: String?
        var born: String?
        var known: String?
        let items: [MetaPreview]
    }
    @State private var info: Info?
    @State private var failed = false
    @State private var more = false

    private var age: String? {
        guard let b = info?.born, let d = ISO8601DateFormatter.dateOnly.date(from: b) else { return nil }
        let y = Calendar.current.dateComponents([.year], from: d, to: .now).year ?? 0
        return y > 0 ? "\(y)" : nil
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 14) {
                AsyncImage(url: info?.photo.flatMap(URL.init(string:))) { $0.resizable().scaledToFill() } placeholder: {
                    Circle().fill(Color(white: 0.16)).overlay(Text(String(name.prefix(1))).font(.largeTitle.weight(.bold)))
                }
                .frame(width: 128, height: 128).clipShape(Circle())
                .overlay(Circle().strokeBorder(Theme.line, lineWidth: 0.5))
                .padding(.top, 12)
                Text(info?.name ?? name).font(.system(size: 26, weight: .heavy)).multilineTextAlignment(.center)
                let line = [info?.known.map { $0 == "Acting" ? "Actor" : $0 == "Directing" ? "Director" : $0 }, age.map { "\($0) years old" }].compactMap { $0 }
                if !line.isEmpty { Text(line.joined(separator: " · ")).font(.subheadline).foregroundStyle(Theme.dim) }
                if let bio = info?.bio {
                    Text(bio)
                        .font(.subheadline).lineSpacing(2)
                        .foregroundStyle(.white.opacity(0.78))
                        .lineLimit(more ? nil : 4)
                        .onTapGesture { withAnimation(.snappy) { more.toggle() } }
                        .padding(.horizontal, Theme.pad)
                }
                if let items = info?.items, !items.isEmpty {
                    Text("Known for").font(.rowTitle).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, Theme.pad).padding(.top, 8)
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 104, maximum: 170), spacing: 10)], spacing: 14) {
                        ForEach(items) { x in
                            NavigationLink(value: x) {
                                VStack(alignment: .leading, spacing: 5) {
                                    Art(url: x.posterURL)
                                        .aspectRatio(2 / 3, contentMode: .fill)
                                        .clipShape(RoundedRectangle(cornerRadius: Theme.posterRadius, style: .continuous))
                                    Text(x.name).font(.caption.weight(.semibold)).lineLimit(1)
                                    if let y = x.releaseInfo { Text(y).font(.caption2).foregroundStyle(Theme.dim) }
                                }
                            }
                            .buttonStyle(PressScale())
                            .foregroundStyle(.white)
                            .contextMenu { TitleMenu(meta: x) }
                        }
                    }
                    .padding(.horizontal, Theme.pad)
                } else if failed || (info != nil && info?.items.isEmpty == true) {
                    Text("couldn't find what \(name) is in").font(.subheadline).foregroundStyle(Theme.dim).padding(.top, 30)
                } else {
                    CouchLoader().padding(.top, 30)
                }
            }
            .padding(.bottom, 40)
        }
        .background(Theme.bg)
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: name) {
            guard info == nil, let q = name.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed), let u = URL(string: "\(crewURL)/person?name=\(q)") else { return }
            if let i = try? await Net.json(u, as: Info.self) { withAnimation(.easeOut(duration: 0.25)) { info = i } } else { failed = true }
        }
    }
}

extension ISO8601DateFormatter {
    /// "1974-11-11"
    static let dateOnly: ISO8601DateFormatter = {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withFullDate]
        return f
    }()
}
