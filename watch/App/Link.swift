// Talks to the Mac: asks what there is to see while the app's on screen, and sends where the Crown has tuned.
// Plain HTTP with data tasks, which is what watchOS allows (Apple's TN3135).

import Foundation

@MainActor
final class Link: ObservableObject {
    enum Status: Equatable {
        case connecting, connected
        case failed(String)
    }

    @Published private(set) var status = Status.connecting
    @Published private(set) var history = History()
    @Published private(set) var state: Reply?
    /// What's been tuned here and the Mac doesn't yet say it has.
    @Published private(set) var wanted: Double?

    var tuned: Double? { wanted ?? state?.tuned }

    private var host = ""
    private var code = ""
    private var sending: Task<Void, Never>?
    private let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = 4
        configuration.waitsForConnectivity = false
        return URLSession(configuration: configuration)
    }()

    /// Keeps asking until the task's cancelled, and so recovers by itself.
    func watch(host: String, code: String, every seconds: Double) async {
        if (host, code) != (self.host, self.code) {
            (self.host, self.code, history, state, wanted, status) = (host, code, History(), nil, nil, .connecting)
        }
        while !Task.isCancelled {
            var pause = seconds
            do {
                let query = [("view", history.view), ("after", String(history.made))]
                let data = try await send("GET", "/v1/state", query)
                let reply = try JSONDecoder().decode(Reply.self, from: data)
                history.take(reply)
                state = reply
                if sending == nil { wanted = nil }
                status = .connected
            } catch is CancellationError {
                return
            } catch let error as URLError where error.code == .cancelled {
                return
            } catch Refused.code {
                status = .failed("Wrong code")
                pause = max(seconds, 3)
            } catch {
                status = .failed("Can't reach the Mac")
                pause = max(seconds, 2)
            }
            try? await Task.sleep(for: .seconds(pause))
        }
    }

    /// Tunes by `hertz`. A fast spin of the Crown sends only where it's got to, five times a second at most.
    func tune(by hertz: Double) {
        guard let from = tuned, status == .connected else { return }
        wanted = from + hertz
        guard sending == nil else { return }
        sending = Task {
            var sent: Double?
            while let freq = wanted, freq != sent {
                sent = freq
                _ = try? await send("POST", "/v1/tune", [("freq", String(format: "%.0f", freq))])
                try? await Task.sleep(for: .milliseconds(200))
            }
            sending = nil
        }
    }

    private enum Refused: Error { case code, other }

    private func send(_ method: String, _ path: String, _ query: [(String, String)]) async throws -> Data {
        guard let url = feedURL(host: host, path: path, query: query) else { throw Refused.other }
        var request = URLRequest(url: url)
        request.httpMethod = method
        request.setValue(code, forHTTPHeaderField: "X-Code")
        let (data, response) = try await session.data(for: request)
        switch (response as? HTTPURLResponse)?.statusCode {
        case 200, 204: return data
        case 401: throw Refused.code
        default: throw Refused.other
        }
    }
}
