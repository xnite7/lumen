// The book a title comes from, on its page: the cover standing there like a real one, what it's about,
// where to read it, and the rest of the series in a row under it.

import SwiftUI

struct BookSection: View {
    let info: BookInfo
    @State private var at: Int
    @State private var more = false
    @Environment(\.openURL) private var openURL

    init(info: BookInfo) {
        self.info = info
        _at = State(initialValue: min(max(0, info.at ?? 0), max(0, info.books.count - 1)))
    }

    private var book: BookInfo.Novel { info.books[at] }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(alignment: .top, spacing: 18) {
                Button(action: open) { BookCover(url: URL(string: book.cover), width: 108) }
                    .buttonStyle(PressScale())
                    .accessibilityLabel("Open \(book.title)")
                words
            }
            if let a = book.about {
                Text(a)
                    .font(.subheadline)
                    .lineSpacing(2)
                    .foregroundStyle(.white.opacity(0.85))
                    .lineLimit(more ? nil : 5)
                    .contentShape(Rectangle())
                    .onTapGesture { withAnimation(.snappy) { more.toggle() } }
            }
            if info.books.count > 1 { shelf }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color(white: 0.08), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .padding(.horizontal, Theme.pad)
        .frame(maxWidth: 760)
        .frame(maxWidth: .infinity)
        .sensoryFeedback(.selection, trigger: at)
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(place).font(.footnote.weight(.medium)).foregroundStyle(Theme.dim)
            Text(book.title).font(.title3.weight(.bold)).foregroundStyle(.white).lineLimit(3)
            Text(facts).font(.footnote).foregroundStyle(Theme.dim)
            Button(action: open) {
                Text(book.read != nil ? "Read It Free" : "Find the Book")
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(book.read != nil ? .black : .white)
                    .padding(.horizontal, 16)
                    .frame(height: 38)
                    .background(book.read != nil ? Color.white : Color.white.opacity(0.13), in: Capsule())
            }
            .buttonStyle(PressScale())
            .padding(.top, 8)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .id(at)
        .transition(.opacity)
    }

    /// "Dune, book 1 of 6"
    private var place: String {
        guard info.books.count > 1, let s = info.series else { return info.light ? "The light novel" : "The book" }
        return "\(s), book \(book.n ?? at + 1) of \(info.books.count)"
    }

    private var facts: String {
        var f: [String] = []
        if let a = book.author { f.append(a) }
        if let y = book.year { f.append(String(y)) }
        if let p = book.pages { f.append("\(p) pages") }
        if let v = book.volumes { f.append(v == 1 ? "1 volume" : "\(v) volumes") }
        return f.joined(separator: " · ")
    }

    private var shelf: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 14) {
                ForEach(Array(info.books.enumerated()), id: \.offset) { i, b in
                    Button {
                        withAnimation(.easeOut(duration: 0.22)) { at = i; more = false }
                    } label: {
                        VStack(spacing: 8) {
                            BookCover(url: URL(string: b.cover), width: 58)
                                .opacity(i == at ? 1 : 0.45)
                            // (the one that's open)
                            Capsule().fill(.white).frame(width: 12, height: 3).opacity(i == at ? 1 : 0)
                        }
                    }
                    .buttonStyle(PressScale())
                    .accessibilityLabel(b.title)
                    .accessibilityAddTraits(i == at ? .isSelected : [])
                }
            }
            .padding(.horizontal, 18)
            .padding(.top, 4)
        }
        .padding(.horizontal, -18)
    }

    private func open() {
        if let u = URL(string: book.read ?? book.link) { openURL(u) }
    }
}

/// A book: its cover, the fold by the spine, and the pages showing behind.
struct BookCover: View {
    let url: URL?
    let width: CGFloat

    private var height: CGFloat { (width * 1.52).rounded() }
    private var page: CGFloat { max(2, width * 0.03) }

    var body: some View {
        cover
            .frame(width: width, height: height)
            .overlay(alignment: .leading) { fold }
            .clipShape(RoundedRectangle(cornerRadius: 3, style: .continuous))
            .background(alignment: .leading) { pages }
            .padding(.trailing, page)
            .shadow(color: .black.opacity(0.5), radius: width * 0.1, y: width * 0.06)
    }

    private var cover: some View {
        Pic(url: url, px: Int(width * 5)) { img, _ in
            if let img {
                // (covers come a little narrower or wider: better a hair stretched than the author cut off)
                Image(uiImage: img).resizable()
            } else {
                Color(white: 0.16)
            }
        }
    }

    private var fold: some View {
        HStack(spacing: 0) {
            LinearGradient(colors: [.white.opacity(0.16), .white.opacity(0.02)], startPoint: .leading, endPoint: .trailing).frame(width: width * 0.035)
            LinearGradient(colors: [.black.opacity(0.42), .clear], startPoint: .leading, endPoint: .trailing).frame(width: width * 0.045)
        }
    }

    private var pages: some View {
        LinearGradient(stops: [.init(color: Color(red: 0.55, green: 0.53, blue: 0.48), location: 0.94), .init(color: Color(red: 0.91, green: 0.89, blue: 0.83), location: 1)], startPoint: .leading, endPoint: .trailing)
            .frame(width: width + page, height: height - page * 1.4)
            .clipShape(RoundedRectangle(cornerRadius: 2, style: .continuous))
    }
}
