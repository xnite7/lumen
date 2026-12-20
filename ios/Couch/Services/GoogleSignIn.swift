import AuthenticationServices
import CryptoKit
import UIKit
import SwiftUI

/// Sign in with Google without Google's SDK: their sign-in page in a secure sheet (PKCE),
/// the code traded for an ID token, and that token handed to couch's server.
@MainActor
final class GoogleSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = GoogleSignIn()
    private var session: ASWebAuthenticationSession?

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        MainActor.assumeIsolated {
            UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first ?? ASPresentationAnchor()
        }
    }

    private struct Client: Decodable { let id: String? }
    private struct Tokens: Decodable { let id_token: String? }

    /// Google's ID token for whoever signs in, or nil if they closed the sheet.
    func idToken() async throws -> String? {
        guard let c = try? await Net.json(URL(string: crewURL + "/v1/google-client")!, as: Client.self), let client = c.id, !client.isEmpty else {
            throw CouchError.message("Google sign-in isn't set up yet")
        }
        // the app's own return address: Google's reversed client id
        let scheme = client.split(separator: ".").reversed().joined(separator: ".")
        let redirect = "\(scheme):/oauth2redirect"
        let verifier = Self.random(48)
        let challenge = Data(SHA256.hash(data: Data(verifier.utf8))).base64URL
        let state = Self.random(16)
        var u = URLComponents(string: "https://accounts.google.com/o/oauth2/v2/auth")!
        u.queryItems = [
            .init(name: "client_id", value: client),
            .init(name: "redirect_uri", value: redirect),
            .init(name: "response_type", value: "code"),
            .init(name: "scope", value: "openid profile"),
            .init(name: "code_challenge", value: challenge),
            .init(name: "code_challenge_method", value: "S256"),
            .init(name: "state", value: state),
            .init(name: "prompt", value: "select_account"),
        ]
        let back: URL? = try await withCheckedThrowingContinuation { (k: CheckedContinuation<URL?, Error>) in
            let s = ASWebAuthenticationSession(url: u.url!, callbackURLScheme: scheme) { url, err in
                if let e = err as? ASWebAuthenticationSessionError, e.code == .canceledLogin { k.resume(returning: nil); return }
                if let err { k.resume(throwing: err); return }
                k.resume(returning: url)
            }
            s.presentationContextProvider = self
            s.prefersEphemeralWebBrowserSession = false
            session = s
            s.start()
        }
        session = nil
        guard let back else { return nil }
        let q = URLComponents(url: back, resolvingAgainstBaseURL: false)?.queryItems ?? []
        guard q.first(where: { $0.name == "state" })?.value == state, let code = q.first(where: { $0.name == "code" })?.value else {
            throw CouchError.message("Google didn't finish the sign-in")
        }
        // the code for tokens (an app's client: no secret, the verifier proves it's us)
        var r = URLRequest(url: URL(string: "https://oauth2.googleapis.com/token")!)
        r.httpMethod = "POST"
        r.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "content-type")
        var f = URLComponents()
        f.queryItems = [
            .init(name: "code", value: code), .init(name: "client_id", value: client),
            .init(name: "redirect_uri", value: redirect), .init(name: "grant_type", value: "authorization_code"),
            .init(name: "code_verifier", value: verifier),
        ]
        r.httpBody = f.percentEncodedQuery?.data(using: .utf8)
        let (d, _) = try await Net.session.data(for: r)
        guard let t = (try? JSONDecoder().decode(Tokens.self, from: d))?.id_token else { throw CouchError.message("Google didn't finish the sign-in") }
        return t
    }

    private static func random(_ n: Int) -> String {
        var b = [UInt8](repeating: 0, count: n)
        _ = SecRandomCopyBytes(kSecRandomDefault, n, &b)
        return Data(b).base64URL
    }
}

private extension Data {
    var base64URL: String {
        base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }
}

/// The "Continue with Google" button that sits under Apple's.
struct GoogleButton: View {
    var height: CGFloat = 52
    var radius: CGFloat = 14
    var done: () async -> Void = {}
    @State private var busy = false
    @State private var error: String?
    var body: some View {
        Button {
            busy = true
            Task {
                do {
                    if let t = try await GoogleSignIn.shared.idToken() {
                        try await Account.shared.signInGoogle(idToken: t)
                        await Friends.shared.refresh(force: true)
                        await done()
                    }
                } catch { self.error = error.localizedDescription }
                busy = false
            }
        } label: {
            Text("Continue with Google")
                .font(.system(size: height > 48 ? 19 : 17, weight: .medium))
                .foregroundStyle(.white)
                .frame(maxWidth: .infinity).frame(height: height)
                .background(Color.white.opacity(0.12), in: RoundedRectangle(cornerRadius: radius, style: .continuous))
                .overlay { if busy { ProgressView().tint(.white) } }
        }
        .buttonStyle(PressScale())
        .disabled(busy)
        .alert("Couldn't sign in", isPresented: Binding(get: { error != nil }, set: { if !$0 { error = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(error ?? "") }
    }
}
