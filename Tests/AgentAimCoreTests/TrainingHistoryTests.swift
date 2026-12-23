import Testing
import AgentAimCore

struct TrainingHistoryTests {
    private var field: TargetField {
        var field = TargetField(screenWidth: 800, screenHeight: 600, capacity: 3)
        field.place(AimTarget(center: .zero, diameter: 20), at: 0)
        field.place(AimTarget(center: AimPoint(x: 20, y: 0), diameter: 4), at: 2)
        return field
    }

    @Test func usesHitGeometryBeforeRespawnAndNearestOnMiss() {
        var stats = RoundStats()
        #expect(stats.fire(at: AimPoint(x: 10, y: 0), in: field) == 0)
        #expect(stats.fire(at: AimPoint(x: 20, y: -3), in: field) == nil)
        #expect(stats.recentShots.map(\.x) == [1, 0])
        #expect(stats.recentShots.map(\.y) == [0, -1.5])
        #expect(stats.recentShots.map(\.hit) == [true, false])
        #expect(stats.board.accuracy == 0.5)
        #expect(stats.board.streak == 0)
        #expect(stats.board.bestStreak == 1)
    }

    @Test func onlySamplesAreBounded() {
        var stats = RoundStats()
        for i in 0..<201 {
            _ = stats.fire(at: AimPoint(x: 0, y: Double(i)), in: field)
        }
        #expect(stats.board.shots == 201)
        #expect(stats.board.hits == 11)
        #expect(stats.recentShots.count == 64)
        #expect(stats.recentShots.first?.y == 13.7)
        #expect(stats.recentShots.last?.y == 20)
    }

    @Test func newestFirstLimitedToTwentyNonemptyRounds() {
        var history = TrainingHistory()
        var stats = RoundStats()
        _ = stats.fire(at: .zero, in: field)
        for i in 1...30 {
            history.record(RoundResult(stats: stats, elapsed: Double(i), sensitivity: .defaultTactical))
        }
        history.record(RoundResult(stats: RoundStats(), elapsed: 100, sensitivity: .defaultTactical))
        #expect(history.rounds.count == 20)
        #expect(history.rounds.first?.elapsed == 30)
        #expect(history.rounds.last?.elapsed == 11)
    }
}
