import Testing
@testable import AgentAimCore

struct TargetMaskTests {
    private let target = AimTarget(center: .zero, diameter: 12)

    @Test func mapsImageRowsAndColumnsToAimCoordinates() throws {
        let upper = try #require(TargetMask(side: 3, alpha: [
            0, 255, 0,
            255, 0, 0,
            0, 0, 0
        ]))
        let lower = try #require(TargetMask(side: 3, alpha: [
            0, 0, 0,
            0, 0, 255,
            0, 255, 0
        ]))
        let up = AimPoint(x: 0, y: 4)
        let down = AimPoint(x: 0, y: -4)
        let left = AimPoint(x: -4, y: 0)
        let right = AimPoint(x: 4, y: 0)
        #expect(upper.contains(up, in: target))
        #expect(upper.contains(left, in: target))
        #expect(!upper.contains(down, in: target))
        #expect(!upper.contains(right, in: target))
        #expect(lower.contains(down, in: target))
        #expect(lower.contains(right, in: target))
        #expect(!lower.contains(up, in: target))
        #expect(!lower.contains(left, in: target))
    }

    @Test func respectsAlphaThresholdAndSquareBoundaries() throws {
        let mask = try #require(TargetMask(side: 2, alpha: [0, 127, 128, 255]))
        #expect(!mask.contains(AimPoint(x: -3, y: 3), in: target))
        #expect(!mask.contains(AimPoint(x: 3, y: 3), in: target))
        #expect(mask.contains(AimPoint(x: -6, y: -6), in: target))
        #expect(mask.contains(AimPoint(x: 6, y: -6), in: target))
        #expect(!mask.contains(AimPoint(x: 6.01, y: -6), in: target))
        #expect(!mask.contains(AimPoint(x: 6, y: -6.01), in: target))
        #expect(!mask.contains(AimPoint(x: -6.01, y: 0), in: target))
        #expect(!mask.contains(AimPoint(x: 0, y: 6.01), in: target))
    }

    @Test func rejectsInvalidInputs() throws {
        #expect(TargetMask(side: 0, alpha: []) == nil)
        #expect(TargetMask(side: -1, alpha: [255]) == nil)
        #expect(TargetMask(side: 2, alpha: [255, 255, 255]) == nil)
        #expect(TargetMask(side: 2, alpha: [255, 255, 255, 255, 255]) == nil)
        #expect(TargetMask(side: 2, alpha: [0, 1, 127, 0]) == nil)
        let mask = try #require(TargetMask(side: 1, alpha: [255]))
        #expect(!mask.contains(.zero, in: AimTarget(center: .zero, diameter: 0)))
        #expect(!mask.contains(.zero, in: AimTarget(center: .zero, diameter: -1)))
        #expect(!mask.contains(AimPoint(x: .nan, y: 0), in: target))
        #expect(!mask.contains(AimPoint(x: 0, y: .infinity), in: target))
    }

    @Test func permitsVisibleCornersAndRejectsTransparentCenter() throws {
        var field = TargetField(screenWidth: 100, screenHeight: 100, capacity: 1)
        field.place(target, at: 0)
        let corner = AimPoint(x: 5, y: 5)
        #expect(field.hitTest(at: corner) == nil)
        #expect(field.hitTest(at: .zero) == 0)
        field.targetMask = try #require(TargetMask(side: 3, alpha: [
            0, 0, 255,
            0, 0, 0,
            0, 0, 0
        ]))
        #expect(field.hitTest(at: corner) == 0)
        #expect(field.hitTest(at: .zero) == nil)
    }

    @Test func overlappingTargetsChooseNearestVisibleThenLowestIndex() throws {
        var field = TargetField(screenWidth: 100, screenHeight: 100, capacity: 3)
        field.place(AimTarget(center: AimPoint(x: -2, y: 0), diameter: 12), at: 0)
        field.place(AimTarget(center: AimPoint(x: -1, y: 0), diameter: 12), at: 1)
        field.place(AimTarget(center: AimPoint(x: -2, y: 0), diameter: 12), at: 2)
        field.targetMask = try #require(TargetMask(side: 3, alpha: [
            0, 0, 255,
            0, 0, 255,
            0, 0, 255
        ]))
        #expect(field.hitTest(at: .zero) == 0)
        #expect(field.hitTest(at: AimPoint(x: 2, y: 0)) == 1)
    }

    @Test func roundStatsUsesMaskForHitsAndMisses() throws {
        var field = TargetField(screenWidth: 100, screenHeight: 100, capacity: 1)
        field.place(target, at: 0)
        field.targetMask = try #require(TargetMask(side: 3, alpha: [
            0, 0, 255,
            0, 0, 0,
            0, 0, 0
        ]))
        var stats = RoundStats()
        #expect(stats.fire(at: .zero, in: field) == nil)
        #expect(stats.fire(at: AimPoint(x: 5, y: 5), in: field) == 0)
        #expect(stats.board.shots == 2)
        #expect(stats.board.hits == 1)
        #expect(stats.recentShots.map(\.hit) == [false, true])
    }
}
