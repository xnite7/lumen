// "Throw a watch party" (couchers): pick when, add a line, the crew gets it.

import SwiftUI

struct PartySheet: View {
    let meta: MetaPreview
    @State private var when = Date().addingTimeInterval(3600)
    @State private var note = ""
    @State private var busy = false
    @State private var error: String?
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    HStack(spacing: 12) {
                        Art(url: meta.posterURL).frame(width: 54, height: 81).clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                        VStack(alignment: .leading, spacing: 3) {
                            Text(meta.name).font(.headline)
                            Text("The whole crew is invited").font(.footnote).foregroundStyle(Theme.dim)
                        }
                    }
                }
                Section("When") {
                    DatePicker("Starts", selection: $when, in: Date()...Date().addingTimeInterval(89 * 86400))
                }
                Section {
                    TextField("bring snacks. no phones.", text: $note).onChange(of: note) { _, v in if v.count > 140 { note = String(v.prefix(140)) } }
                } header: {
                    Text("A line for the invite")
                } footer: {
                    if let error { Text(error).foregroundStyle(GameTint.red) }
                }
            }
            .navigationTitle("Watch party")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Invite") {
                        busy = true
                        Task {
                            error = await Crew.shared.host(meta, at: when, note: note)
                            busy = false
                            if error == nil { dismiss() }
                        }
                    }
                    .disabled(busy)
                }
            }
        }
        .presentationDetents([.medium, .large])
    }
}
