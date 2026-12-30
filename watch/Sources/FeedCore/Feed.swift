// What the Mac sends, and what's made of it. No interface here, so that complications and haptics can use it too.

import Foundation

/// A reply to `/v1/state`: see `src/feed.rs`.
public struct Reply: Decodable, Sendable {
    /// Which run and which frequencies the rows are of.
    public let view: String
    public let low: Double
    public let span: Double
    public let tuned: Double
    /// The level in the filter, in dBm.
    public let signal: Double
    /// The number of the newest row.
    public let made: Int
    public let width: Int
    /// The rows, newest first, a byte for each column.
    public let rows: Data
}

/// The waterfall as it's been received, newest row first.
public struct History: Sendable {
    public static let limit = 120

    public private(set) var view = ""
    public private(set) var made = 0
    public private(set) var width = 0
    public private(set) var rows: [Data] = []

    public init() {}

    /// Adds what's new in `state`. Rows of another view replace those held, and rows already held are left out.
    public mutating func take(_ state: Reply) {
        if state.view != view {
            (view, width, rows, made) = (state.view, state.width, [], 0)
        }
        guard state.width > 0, state.width == width, state.rows.count % width == 0 else { return }
        let new = min(state.rows.count / width, max(state.made - made, 0))
        let start = state.rows.startIndex
        let added = (0..<new).map { i in state.rows.subdata(in: start + i * width..<start + (i + 1) * width) }
        rows = Array((added + rows).prefix(Self.limit))
        made = max(made, state.made)
    }
}

/// A level as an S-meter shows it on HF: S9 is -73 dBm, and each S-unit 6 dB.
public func sUnits(_ dbm: Double) -> String {
    let over = dbm + 73
    if over >= 5 {
        return "S9+\(Int(max((over / 10).rounded(), 1) * 10))"
    }
    return "S\(Int(min(max((9 + over / 6).rounded(), 0), 9)))"
}

/// `14074000` as `14.074.000`, as radios show it.
public func dotted(_ freq: Double) -> String {
    let hz = Int(freq.rounded())
    return String(format: "%d.%03d.%03d", hz / 1_000_000, hz / 1000 % 1000, hz % 1000)
}

/// Thetis's "Enhanced", as in `src/ui/color.rs`: 256 colors, weakest first, as 0xRRGGBB.
public let enhanced: [UInt32] = {
    let stops: [UInt32] = [0x000000, 0x0000ff, 0x00ffff, 0x00ff00, 0xffff00, 0xff0000, 0xff00ff, 0xc07cff]
    return (0..<256).map { i in
        let at = Double(i) / 255 * Double(stops.count - 1)
        let a = min(Int(at), stops.count - 2)
        return [16, 8, 0].reduce(0) { color, shift in
            let from = Double(stops[a] >> shift & 0xff), to = Double(stops[a + 1] >> shift & 0xff)
            return color | UInt32((from + (to - from) * (at - Double(a))).rounded()) << shift
        }
    }
}()

/// Where to send a request: `host` is a name or an address as typed, with a port or without.
public func feedURL(host: String, path: String, query: [(String, String)]) -> URL? {
    let typed = host.trimmingCharacters(in: .whitespaces)
    guard !typed.isEmpty, var parts = URLComponents(string: "http://\(typed)"), parts.path.isEmpty else { return nil }
    parts.port = parts.port ?? 7373
    parts.path = path
    parts.queryItems = query.map { URLQueryItem(name: $0.0, value: $0.1) }
    return parts.url
}
