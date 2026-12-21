import XCTest
@testable import HEX

final class AgyRelayPairingLinkTests: XCTestCase {
    func testParsesCanonicalDeepLink() {
        let raw = "soor://pair?server=wss%3A%2F%2Fsoor-agy-relay.soor-kh.workers.dev&account=acct_00112233445566778899aabb&token=00112233445566778899aabbccddeeff"
        let parsed = AgyRelayPairingLink.parse(raw)
        XCTAssertEqual(
            parsed,
            AgyRelayPairingLink(
                relayBaseWssURL: "wss://soor-agy-relay.soor-kh.workers.dev",
                accountID: "acct_00112233445566778899aabb",
                token: "00112233445566778899aabbccddeeff"
            )
        )
    }

    func testDefaultsServerWhenOmitted() {
        let raw = "soor://pair?account=acct_12345678&token=0123456789abcdef"
        let parsed = AgyRelayPairingLink.parse(raw)
        XCTAssertEqual(parsed?.relayBaseWssURL, AgyRelaySettings.defaultRelayWssURL)
        XCTAssertEqual(parsed?.accountID, "acct_12345678")
    }

    func testParsesDirectRelayWssURL() {
        let raw = "wss://soor-agy-relay.soor-kh.workers.dev/v1/relay?account=acct_00112233445566778899aabb&role=mobile&token=00112233445566778899aabbccddeeff"
        let parsed = AgyRelayPairingLink.parse(raw)
        XCTAssertEqual(parsed?.relayBaseWssURL, "wss://soor-agy-relay.soor-kh.workers.dev")
        XCTAssertEqual(parsed?.accountID, "acct_00112233445566778899aabb")
    }

    func testRejectsInsecureOrInvalidLinks() {
        XCTAssertNil(AgyRelayPairingLink.parse("soor://pair?server=ws://example.com&account=acct_12345678&token=0123456789abcdef"))
        XCTAssertNil(AgyRelayPairingLink.parse("soor://pair?account=bad&token=0123456789abcdef"))
        XCTAssertNil(AgyRelayPairingLink.parse("soor://pair?account=acct_12345678&token=short"))
        XCTAssertNil(AgyRelayPairingLink.parse("https://soor-web.vercel.app/"))
    }
}
