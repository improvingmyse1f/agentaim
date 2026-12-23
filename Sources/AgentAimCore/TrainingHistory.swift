import Foundation

/// Offset from the hit target, or the nearest center on a miss. Units are target radii.
/// Only sampled on fire. No cursor trail, desktop coordinates or agent data are retained.
public struct ShotOffset: Equatable, Sendable {
    public let x: Double
    public let y: Double
    public let hit: Bool
}

public struct RoundStats: Sendable {
    public static let sampleLimit = 64
    public private(set) var board = ScoreBoard()
    private var samples: [ShotOffset] = []
    private var next = 0

    public let mode: TrainingMode
    public private(set) var attemptedTargets = 0
    public private(set) var firstShotHits = 0
    private var firstAttempt = true
    private var lastHitElapsed: TimeInterval?

    /// Each completed target starts when its predecessor was hit, or at round start.
    /// Corrections contribute to the duration. Time after the final hit does not.
    public var meanTimeToHit: TimeInterval? {
        guard mode == .micro, let lastHitElapsed, board.hits > 0 else { return nil }
        return lastHitElapsed / Double(board.hits)
    }

    public init(mode: TrainingMode = .classic) {
        self.mode = mode
        samples.reserveCapacity(Self.sampleLimit)
    }

    public var recentShots: [ShotOffset] {
        guard samples.count == Self.sampleLimit else { return samples }
        return Array(samples[next...] + samples[..<next])
    }

    /// Resolve before the renderer replaces the hit target. TargetField owns hit/tie semantics.
    public mutating func fire(at point: AimPoint, in field: TargetField, elapsed: TimeInterval? = nil) -> Int? {
        let hit = field.hitTest(at: point)
        board.registerShot(hit: hit != nil)
        if mode == .micro {
            if firstAttempt {
                attemptedTargets += 1
                if hit != nil { firstShotHits += 1 }
            }
            if hit != nil { lastHitElapsed = elapsed }
            firstAttempt = hit != nil
        }
        let target = hit.flatMap { field.target(at: $0) } ?? field.targets.lazy.compactMap { $0 }.min {
            $0.center.distance(to: point) < $1.center.distance(to: point)
        }
        guard let target, target.radius > 0 else { return hit }
        let sample = ShotOffset(x: (point.x - target.center.x) / target.radius,
                                y: (point.y - target.center.y) / target.radius, hit: hit != nil)
        if samples.count < Self.sampleLimit {
            samples.append(sample)
        } else {
            samples[next] = sample
        }
        next = (next + 1) % Self.sampleLimit
        return hit
    }
}

public struct RoundResult: Sendable {
    public let stats: RoundStats
    public let elapsed: TimeInterval
    public let sensitivity: FPSSensitivity
    public let finishedAt: Date
    /// Small, processed image for the shot plot, even after a later change of target.
    public let targetPNG: Data?

    public init(stats: RoundStats, elapsed: TimeInterval, sensitivity: FPSSensitivity, finishedAt: Date = Date(),
                targetPNG: Data? = nil) {
        self.stats = stats
        self.elapsed = max(0, elapsed)
        self.sensitivity = sensitivity
        self.finishedAt = finishedAt
        self.targetPNG = targetPNG
    }
}

/// Kept for the lifetime of this process only. Empty rounds never displace a result.
public struct TrainingHistory: Sendable {
    public static let limit = 20
    public private(set) var rounds: [RoundResult] = []

    public init() {}

    public mutating func record(_ result: RoundResult) {
        guard result.stats.board.shots > 0 else { return }
        if rounds.count == Self.limit { rounds.removeLast() }
        rounds.insert(result, at: 0)
    }
}
