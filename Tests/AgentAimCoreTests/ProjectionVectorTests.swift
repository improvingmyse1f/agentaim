import AgentAimCore
import Foundation
import Testing

private struct ProjectionCase: Decodable {
    struct Sample: Decodable {
        let dx, dy, yaw, pitch, x, y: Double
    }
    let width, height, fov: Double
    let samples: [Sample]
}

@Test func projectionMatchesSharedEdgeAndReversalVectors() throws {
    let url = GameplayVectors.fixtureURL.deletingLastPathComponent().appendingPathComponent("projection-v1.json")
    let cases = try JSONDecoder().decode([ProjectionCase].self, from: Data(contentsOf: url))
    #expect(cases.count == 3)
    for scenario in cases {
        let camera = try #require(FPSPerspectiveProjection(horizontalFieldOfView: scenario.fov,
            viewportWidth: scenario.width, viewportHeight: scenario.height, inset: 18))
        var angles = FPSAimAngles()
        for sample in scenario.samples {
            angles.yawDegrees += sample.dx
            angles.pitchDegrees += sample.dy
            let result = camera.project(angles)
            angles = result.angles
            #expect(abs(angles.yawDegrees - sample.yaw) < 1e-9)
            #expect(abs(angles.pitchDegrees - sample.pitch) < 1e-9)
            #expect(abs(result.point.x - sample.x) < 1e-9)
            #expect(abs(result.point.y - sample.y) < 1e-9)
        }
    }
}
