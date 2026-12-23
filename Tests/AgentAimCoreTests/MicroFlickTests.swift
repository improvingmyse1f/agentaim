import AgentAimCore
import Testing

@Test func correctionsCountOncePerAttemptedTarget() {
    var stats = RoundStats(mode: .micro)
    var field = TargetField(screenWidth: 1440, screenHeight: 900, capacity: 1)
    field.place(AimTarget(center: .zero, diameter: 16), at: 0)
    for x in [20.0, 10, 1, 0, 25] {
        _ = stats.fire(at: AimPoint(x: x, y: 0), in: field)
    }
    #expect(stats.firstShotHits == 1)
    #expect(stats.attemptedTargets == 3)
    #expect(stats.board.hits == 2)
    #expect(stats.board.shots == 5)
}

@Test func fixedSightFollowsCountsAndNeverSpawnsOnSight() throws {
    let camera = try #require(FPSPerspectiveProjection(horizontalFieldOfView: 103,
        viewportWidth: 1470, viewportHeight: 956, inset: 18))
    var rng = SplitMix64(seed: 42)
    let center = AimPoint(x: 735, y: 478)
    for _ in 0..<100 {
        var drill = MicroFlick(using: &rng)
        let start = drill.move(by: FPSAimAngles(), camera: camera)
        #expect(!start.contains(center))
        let delta = FPSSensitivity.defaultTactical.angleDelta(horizontalCounts: 1, verticalCounts: 0)
        let next = drill.move(by: delta, camera: camera)
        #expect(next.center.x < start.center.x)
        #expect(next.diameter == start.diameter)
        let correction = drill.offset
        let end = drill.move(by: correction, camera: camera)
        #expect(end.center == center)
    }
}

@Test func completedTargetsIncludeCorrectionsButExcludeUnfinishedTime() {
    var stats = RoundStats(mode: .micro)
    var field = TargetField(screenWidth: 1440, screenHeight: 900, capacity: 1)
    field.place(AimTarget(center: .zero, diameter: 16), at: 0)
    let miss = AimPoint(x: 10, y: 0)
    _ = stats.fire(at: miss, in: field, elapsed: 0.15)
    #expect(stats.meanTimeToHit == nil)
    _ = stats.fire(at: .zero, in: field, elapsed: 0.6)
    _ = stats.fire(at: .zero, in: field, elapsed: 1)
    _ = stats.fire(at: miss, in: field, elapsed: 5)
    #expect(stats.meanTimeToHit == 0.5)
}
