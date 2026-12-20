import CryptoKit
import XCTest
@testable import Runner

class RunnerTests: XCTestCase {

  func testGruppoPerMacESessione() throws {
    let mini = Data(repeating: 1, count: 32)
    let portatile = Data(repeating: 2, count: 32)
    func gruppo(_ chiave: Data, _ sessione: Int, chiavi: Data) throws -> String {
      let testo = Data("""
        {"tipo":"permesso","titolo":"Test","testo":"Prova","sessione":\(sessione)}
        """.utf8)
      let blob = try ChaChaPoly.seal(testo, using: SymmetricKey(data: chiave), authenticating: ContenutoNotifica.aad)
      let n = try XCTUnwrap(ContenutoNotifica.apriConUna(blob.combined.base64EncodedString(), chiavi: chiavi))
      XCTAssertEqual(n.notifica.sessione, UInt64(sessione))
      return n.gruppo
    }

    let primo = try gruppo(mini, 7, chiavi: mini + portatile)
    XCTAssertEqual(primo, try gruppo(mini, 7, chiavi: portatile + mini))
    XCTAssertNotEqual(primo, try gruppo(portatile, 7, chiavi: mini + portatile))
    XCTAssertNotEqual(primo, try gruppo(mini, 8, chiavi: mini + portatile))
  }

}
