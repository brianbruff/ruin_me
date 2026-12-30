import SwiftUI

@main
struct SDRWatchApp: App {
    var body: some Scene {
        WindowGroup { RootView() }
    }
}

let amber = Color(red: 1, green: 0xb7 / 255, blue: 0x65 / 255)
let cream = Color(red: 0xf0 / 255, green: 0xe4 / 255, blue: 0xc8 / 255)

struct RootView: View {
    @AppStorage("host") private var host = ""
    @AppStorage("code") private var code = ""
    @State private var editing = false

    var body: some View {
        Group {
            if editing || host.isEmpty || code.isEmpty {
                PairView(host: host, code: code) { (host, code, editing) = ($0, $1, false) }
            } else {
                RadioView(host: host, code: code) { editing = true }
            }
        }
        .tint(amber)
    }
}

/// The Mac's address and pairing code, typed once.
struct PairView: View {
    @State var host: String
    @State var code: String
    let done: (String, String) -> Void

    private var digits: String { code.filter(\.isNumber) }

    var body: some View {
        Form {
            Section("From Setup on the Mac") {
                TextField("Address", text: $host)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                TextField("Code", text: $code)
            }
            Button("Connect") { done(host.trimmingCharacters(in: .whitespaces), digits) }
                .disabled(feedURL(host: host, path: "/", query: []) == nil || digits.count != 8)
        }
    }
}
