import Foundation

public enum TrainingMode: Sendable {
    case classic
    case micro
}

/// The sight stays at the viewport center. Positive input reduces the target's
/// angular offset. A miss leaves the current offset untouched.
public struct MicroFlick: Sendable {
    public private(set) var offset: FPSAimAngles
    private static let diameterInFocalLengths = 2 * tan(0.8 * Double.pi / 180)

    public init(using rng: inout SplitMix64) {
        let direction: Double = rng.nextUnit() < 0.5 ? -1 : 1
        offset = FPSAimAngles(yawDegrees: direction * rng.nextDouble(in: 2.5...10),
                              pitchDegrees: rng.nextDouble(in: -2...2))
    }

    public mutating func move(by delta: FPSAimAngles, camera: FPSPerspectiveProjection) -> AimTarget {
        offset.yawDegrees -= delta.yawDegrees
        offset.pitchDegrees -= delta.pitchDegrees
        let result = camera.project(offset)
        offset = result.angles
        return AimTarget(center: AimPoint(x: result.point.x, y: result.point.y),
                         diameter: camera.focalLength * Self.diameterInFocalLengths)
    }
}
