// The way in. couch opens on Sign in with Apple or Google; then, since couch
// is invite-only, the ask-to-come-in page until the owner lets you in (from
// midnite.club/admin). Nothing else is reachable until then.

import AuthenticationServices
import SwiftUI

/// Wraps the app: signed out, the sign-in page; not let in yet, the access page; then the tour once.
struct Gate<Content: View>: View {
    @ViewBuilder var content: Content
    @State private var account = Account.shared
    @AppStorage("welcome.toured") private var toured = false
    /// (the screenshot runs open straight onto a page)
    #if DEBUG
    private let open = !Intro.wanted || ProcessInfo.processInfo.arguments.contains("-intro")
    #else
    private let open = !Intro.wanted
    #endif

    var body: some View {
        ZStack {
            if open || (account.couch != nil && account.crew && toured) {
                content
            } else if account.couch == nil {
                SignInPage().transition(.opacity)
            } else if !account.crew {
                AccessPage().transition(.move(edge: .trailing).combined(with: .opacity))
            } else {
                // the quick tour, once
                TourPage { withAnimation(.easeInOut(duration: 0.35)) { toured = true } }
                    .transition(.opacity)
            }
        }
        .animation(.easeInOut(duration: 0.35), value: account.couch?.id)
        .animation(.easeInOut(duration: 0.35), value: account.access)
    }
}

/// couch is invite-only: ask to come in, then wait for the owner's yes.
struct AccessPage: View {
    @State private var account = Account.shared
    @State private var note = ""
    @State private var busy = false
    @State private var error: String?
    @State private var coding = false
    @State private var code = ""
    @Environment(\.scenePhase) private var phase

    private var state: String { account.access }

    var body: some View {
        VStack(spacing: 16) {
            Spacer()
            Image("Mark").resizable().scaledToFit().frame(width: 96).foregroundStyle(.white)
            Text(title).font(.system(size: 30, weight: .heavy)).multilineTextAlignment(.center)
            Text(words).font(.subheadline).foregroundStyle(Theme.dim).multilineTextAlignment(.center).frame(maxWidth: 330)
            Spacer()
            if state == "none" || state == "revoked" {
                TextField("Who are you? (optional)", text: $note, axis: .vertical)
                    .lineLimit(1...3)
                    .padding(.horizontal, 14).padding(.vertical, 13)
                    .background(Color.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                Button { ask() } label: {
                    Text(state == "revoked" ? "Ask again" : "Ask to come in")
                        .font(.headline).frame(maxWidth: .infinity).frame(height: 52)
                        .background(.white, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .foregroundStyle(.black)
                        .overlay { if busy { ProgressView().tint(.black) } }
                }
                .buttonStyle(PressScale())
                .disabled(busy)
            } else if state == "pending" {
                Button { Task { busy = true; await account.checkAccess(); busy = false } } label: {
                    Text("Check again")
                        .font(.headline).frame(maxWidth: .infinity).frame(height: 52)
                        .background(Color.white.opacity(0.12), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .overlay { if busy { ProgressView().tint(.white) } }
                }
                .buttonStyle(PressScale())
                .disabled(busy)
            }
            HStack(spacing: 14) {
                if state == "none" { Button("I have a code") { coding = true } }
                Button("Use another account") { Task { await account.signOutCouch() } }
            }
            .font(.footnote.weight(.medium)).foregroundStyle(Theme.faint)
        }
        .padding(Theme.pad)
        .padding(.bottom, 12)
        .frame(maxWidth: 460)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Theme.bg.ignoresSafeArea())
        .foregroundStyle(.white)
        // (the owner may say yes any time: look again now and then, and when couch comes back)
        .task(id: state) {
            guard state == "pending" else { return }
            await Notes.shared.ask()
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(20))
                await account.checkAccess()
            }
        }
        .task { await account.checkAccess() }
        .onChange(of: phase) { _, p in if p == .active { Task { await account.checkAccess() } } }
        .alert("Access code", isPresented: $coding) {
            TextField("Code", text: $code).textInputAutocapitalization(.never).autocorrectionDisabled()
            Button("Cancel", role: .cancel) { code = "" }
            Button("Continue") {
                let c = code.trimmingCharacters(in: .whitespacesAndNewlines)
                code = ""
                guard !c.isEmpty else { return }
                Task { busy = true; error = await account.askIn(code: c); busy = false }
            }
        }
        .alert("Couldn't do that", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }

    private var title: String {
        switch state {
        case "pending": "You've asked"
        case "denied": "Not this time"
        case "revoked": "Your access ended"
        default: "couch is invite-only"
        }
    }
    private var words: String {
        let you = account.displayName.map { "Signed in as \($0). " } ?? ""
        switch state {
        case "pending": return you + "You'll get a notification the moment you're let in, and couch opens up by itself."
        case "denied": return you + "Your ask wasn't accepted."
        case "revoked": return you + "You can ask to come back in."
        default: return you + "Ask to come in. Saying who you are, or who sent you, helps you get in faster."
        }
    }

    private func ask() {
        busy = true
        Task {
            error = await account.askIn(note: note.trimmingCharacters(in: .whitespacesAndNewlines))
            busy = false
        }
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
            Text(account.discord != nil
                 ? "couch signs in with Apple or Google now. Do it once and your friends, lists and Pro come with you."
                 : "Sign in to pull up a seat. Your list and where you stopped follow you to every device, and your friends can find you.")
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
