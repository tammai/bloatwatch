import Foundation
import Testing
@testable import Bloatwatch

struct LocalizationTests {
    func table(_ language: String) throws -> [String: String] {
        let url = try #require(L10n.bundle.url(forResource: "Localizable", withExtension: "strings", subdirectory: nil, localization: language))
        return try #require(NSDictionary(contentsOf: url) as? [String: String])
    }

    func specifiers(_ s: String) -> [String] {
        let regex = try! NSRegularExpression(pattern: "%(\\d\\$)?(lld|ld|d|@|%)")
        return regex.matches(in: s, range: NSRange(s.startIndex..., in: s)).map { String(s[Range($0.range, in: s)!]) }.sorted()
    }

    @Test func testEveryKeyHasEnglishAndVietnamese() throws {
        let en = try table("en")
        let vi = try table("vi")
        for key in L.allCases {
            let e = try #require(en[key.rawValue], "missing in en: \(key.rawValue)")
            let v = try #require(vi[key.rawValue], "missing in vi: \(key.rawValue)")
            #expect(!e.isEmpty && !v.isEmpty)
            #expect(specifiers(e) == specifiers(v), "format specifiers differ for \(key.rawValue)")
        }
        // No stray keys nobody uses
        let known = Set(L.allCases.map(\.rawValue))
        #expect(Set(en.keys) == known)
        #expect(Set(vi.keys) == known)
    }

    @Test func testFollowsOSLanguageWithEnglishFallback() {
        #expect(L10n.language(for: ["vi-VN", "en-US"]) == "vi")
        #expect(L10n.language(for: ["en-GB"]) == "en")
        #expect(L10n.language(for: ["fr-FR", "de"]) == "en")
        #expect(L10n.text(.actionRestart, language: "vi") == "Khởi động lại")
        #expect(L10n.text(.panelNotRunning, language: "en", 3) == "Not running (3)")
    }
}
