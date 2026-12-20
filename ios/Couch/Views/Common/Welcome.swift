// The way in. couch opens on Sign in with Apple (your couch account: your
// library on every device, friends, notifications); nothing else is
// reachable until then. Straight after, one page offers the two optional
// links, Discord and Simkl, with a way past both.

import AuthenticationServices
import SwiftUI

/// Wraps the app: signed out, only the sign-in page; just signed in, the links page once.
struct Gate<Content: View>: View {
    @ViewBuilder var content: Content
    @State private var account = Account.shared
    @AppStorage("welcome.linked") private var linked = false
    @AppStorage("welcome.toured") private var toured = false
    /// (the screenshot runs open straight onto a page)
    private let open = !Intro.wanted

    var body: some View {
        ZStack {
            if open || (account.couch != nil && linked && toured) {
                content
            } else if account.couch != nil && linked {
                // the quick tour, once
                TourPage { withAnimation(.easeInOut(duration: 0.35)) { toured = true } }
                    .transition(.opacity)
            } else if account.couch == nil {
                SignInPage().transition(.opacity)
            } else {
                LinkPage { withAnimation(.easeInOut(duration: 0.35)) { linked = true } }
                    .transition(.move(edge: .trailing).combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.35), value: account.couch?.id)
    }
}

struct SignInPage: View {
    @State private var account = Account.shared
    @State private var busy = false
    @State private var error: String?

    var body: some View {
        VStack(spacing: 16) {
            Spacer()
            Image("Mark").resizable().scaledToFit().frame(width: 112).foregroundStyle(.white)
            Text("couch").font(.system(size: 40, weight: .heavy))
            Text("Sign in to pull up a seat. Your list and where you stopped follow you to every device, and your friends can find you.")
                .font(.subheadline).foregroundStyle(Theme.dim).multilineTextAlignment(.center)
                .frame(maxWidth: 320)
            Spacer()
            SignInWithAppleButton(.signIn) { req in
                req.requestedScopes = [.fullName]
            } onCompletion: { result in
                switch result {
                case .success(let auth):
                    guard let cred = auth.credential as? ASAuthorizationAppleIDCredential else { return }
                    busy = true
                    Task {
                        do {
                            try await account.signInApple(cred)
                            await Friends.shared.refresh(force: true)
                        } catch { self.error = error.localizedDescription }
                        busy = false
                    }
                case .failure(let e):
                    if (e as? ASAuthorizationError)?.code != .canceled { error = e.localizedDescription }
                }
            }
            .signInWithAppleButtonStyle(.white)
            .frame(height: 52)
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            .disabled(busy)
            .overlay { if busy { ProgressView().tint(.black) } }
            GoogleButton()
            HStack(spacing: 14) {
                Link("Terms", destination: URL(string: "\(crewURL)/terms")!)
                Link("Privacy", destination: URL(string: "\(crewURL)/privacy")!)
            }
            .font(.footnote).foregroundStyle(Theme.faint)
        }
        .padding(Theme.pad)
        .padding(.bottom, 12)
        .frame(maxWidth: 460)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.bg.ignoresSafeArea())
        .foregroundStyle(.white)
        .alert("Sign-in", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }
}

struct LinkPage: View {
    let done: () -> Void
    @State private var account = Account.shared
    @State private var simkl = Simkl.shared
    @State private var busy = ""
    @State private var error: String?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("You're in\(account.couch.map { ", \($0.name)" } ?? "").").font(.title.weight(.heavy))
                    Text("Two things you can link now. Both are optional, and both are in Settings later.")
                        .font(.subheadline).foregroundStyle(Theme.dim)
                }
                .padding(.top, 34)

                card(mark: { Image("DiscordMark").resizable().scaledToFit().padding(11) }, tint: Color(red: 0.35, green: 0.40, blue: 0.95),
                     title: "Discord", linked: account.discord.map { "Linked as \($0.name)" },
                     points: ["See what the midnite crew is watching, and join them", "Couchers on the midnite server get couch Pro", "Your Discord picture and banner on your page"],
                     button: "Link Discord", key: "discord") {
                    try await account.signIn()
                }
                if account.discord == nil {
                    // (the sign-in sheet can come up blank for some people: the same thing, in Safari)
                    Button {
                        busy = "discord"
                        Task {
                            do { try await account.signIn(inSafari: true) } catch { self.error = error.localizedDescription }
                            busy = ""
                        }
                    } label: {
                        Text("Blank page? Link Discord through Safari").font(.footnote.weight(.medium)).foregroundStyle(.white.opacity(0.7)).underline()
                    }
                    .disabled(!busy.isEmpty)
                    .padding(.top, -8)
                }
                card(mark: { Image(systemName: "list.star").font(.system(size: 22, weight: .bold)) }, tint: Color(white: 0.22),
                     title: "Simkl", linked: simkl.connected ? (simkl.name.map { "Linked as \($0)" } ?? "Linked") : nil,
                     points: ["Brings in your watchlist and everything you've watched", "Keeps them in step with your other apps", "Your year in numbers, from your real history"],
                     button: "Link Simkl", key: "simkl") {
                    try await simkl.connect()
                }

                Button(action: done) {
                    Text(account.discord != nil || simkl.connected ? "Continue" : "Skip for now")
                        .font(.headline).frame(maxWidth: .infinity).frame(height: 52)
                        .background(account.discord != nil || simkl.connected ? Color.white : Color(white: 0.16), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .foregroundStyle(account.discord != nil || simkl.connected ? .black : .white)
                }
                .buttonStyle(PressScale())
                .padding(.top, 4)
            }
            .padding(Theme.pad)
            .padding(.bottom, 24)
            .frame(maxWidth: 520)
            .frame(maxWidth: .infinity)
        }
        .background(Theme.bg.ignoresSafeArea())
        .foregroundStyle(.white)
        .alert("Linking", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }

    private func card<M: View>(@ViewBuilder mark: () -> M, tint: Color, title: String, linked: String?, points: [String], button: String, key: String,
                               go: @escaping () async throws -> Void) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                mark().foregroundStyle(.white).frame(width: 50, height: 50).background(tint, in: RoundedRectangle(cornerRadius: 13, style: .continuous))
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.title3.weight(.bold))
                    Text(linked ?? "Optional").font(.footnote).foregroundStyle(linked == nil ? Theme.dim : GameTint.green)
                }
                Spacer()
                if linked != nil { Image(systemName: "checkmark.circle.fill").font(.title2).foregroundStyle(GameTint.green) }
            }
            VStack(alignment: .leading, spacing: 7) {
                ForEach(points, id: \.self) { p in
                    Label(p, systemImage: "checkmark").font(.footnote).foregroundStyle(.white.opacity(0.85)).labelStyle(.titleAndIcon)
                }
            }
            if linked == nil {
                Button {
                    busy = key
                    Task {
                        do { try await go() } catch {
                            if (error as? ASWebAuthenticationSessionError)?.code != .canceledLogin { self.error = error.localizedDescription }
                        }
                        busy = ""
                    }
                } label: {
                    HStack {
                        if busy == key { ProgressView().tint(.black) }
                        Text(button).font(.subheadline.weight(.bold))
                    }
                    .frame(maxWidth: .infinity).frame(height: 44)
                    .background(.white, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .foregroundStyle(.black)
                }
                .buttonStyle(PressScale())
                .disabled(!busy.isEmpty)
            }
        }
        .padding(16)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .animation(.snappy, value: linked)
    }
}
