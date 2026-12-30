import XCTest

@testable import FeedCore

final class FeedTests: XCTestCase {
    /// A reply as the Mac writes it, with rows two columns wide.
    private func state(view: String = "a-1", made: Int, rows: [UInt8]) throws -> Reply {
        let json = """
            {"view":"\(view)","low":14068000,"span":12000,"tuned":14074000,"signal":-73.5,"made":\(made),"width":2,\
            "rows":"\(Data(rows).base64EncodedString())"}
            """
        return try JSONDecoder().decode(Reply.self, from: Data(json.utf8))
    }

    func testDecoding() throws {
        let state = try state(made: 7, rows: [1, 2])
        XCTAssertEqual(state.tuned, 14_074_000)
        XCTAssertEqual(state.signal, -73.5)
        XCTAssertEqual(state.rows, Data([1, 2]))
    }

    func testRowsGoNewestFirstOnce() throws {
        var history = History()
        history.take(try state(made: 2, rows: [2, 2, 1, 1]))
        history.take(try state(made: 4, rows: [4, 4, 3, 3]))
        // Late or repeated replies add nothing.
        history.take(try state(made: 4, rows: [4, 4]))
        history.take(try state(made: 3, rows: [3, 3]))
        XCTAssertEqual(history.rows.map { $0.first }, [4, 3, 2, 1])
        XCTAssertEqual(history.made, 4)
    }

    func testAnotherViewStartsAgain() throws {
        var history = History()
        history.take(try state(made: 9, rows: [9, 9]))
        history.take(try state(view: "b-1", made: 1, rows: [1, 1]))
        XCTAssertEqual(history.rows, [Data([1, 1])])
    }

    func testHistoryIsBoundedAndBadRowsAreIgnored() throws {
        var history = History()
        history.take(try state(made: 500, rows: [UInt8](repeating: 5, count: 1000)))
        XCTAssertEqual(history.rows.count, History.limit)
        history.take(try state(made: 501, rows: [1]))
        XCTAssertEqual(history.made, 500)
    }

    func testFiguresReadAsOnTheMac() {
        let levels: [Double] = [-127, -121, -79, -73, -63, -53]
        XCTAssertEqual(levels.map(sUnits), ["S0", "S1", "S8", "S9", "S9+10", "S9+20"])
        XCTAssertEqual(dotted(14_074_000.4), "14.074.000")
        XCTAssertEqual([enhanced.first, enhanced.last], [0x000000, 0xc07cff])
    }

    func testAddresses() {
        XCTAssertEqual(
            feedURL(host: " mac.local ", path: "/v1/tune", query: [("freq", "1")])?.absoluteString,
            "http://mac.local:7373/v1/tune?freq=1")
        XCTAssertEqual(feedURL(host: "10.0.0.2:80", path: "/v1/state", query: [])?.port, 80)
        XCTAssertNil(feedURL(host: "", path: "/", query: []))
        XCTAssertNil(feedURL(host: "mac.local/x", path: "/", query: []))
    }
}
