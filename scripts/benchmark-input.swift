// Build in a separate module from the core, like the native app.
// See docs/performance.md for the identical workload on the previous revision.
import AgentAimCore
import Foundation

let count = 1_000_000
let profile = FPSSensitivity.defaultTactical
let fov = profile.profile.horizontalFieldOfView()
let camera = FPSPerspectiveProjection(horizontalFieldOfView: fov, viewportWidth: 1470, viewportHeight: 956, inset: 18)!
// A closed sweep avoids spending most of the run clamped to one corner.
let steps: [FPSMouseCounts] = (0..<256).map { i in
    let x = i < 64 || i >= 192 ? 28.0 : -28.0
    let y = i % 128 < 64 ? 16.0 : -16.0
    return FPSMouseCounts(x: x, y: y)
}

func sample() -> (Double, Double) {
    var angles = FPSAimAngles()
    var checksum = 0.0
    let start = DispatchTime.now().uptimeNanoseconds
    for i in 0..<count {
        let movement = steps[i & 255]
        let delta = profile.angleDelta(horizontalCounts: movement.x, verticalCounts: movement.y)
        angles.yawDegrees += delta.yawDegrees
        angles.pitchDegrees += delta.pitchDegrees
        #if BASELINE
        let projection = FPSPerspectiveProjection(horizontalFieldOfView: fov, viewportWidth: 1470, viewportHeight: 956, inset: 18)!
        angles = projection.clamped(angles)
        let point = projection.point(for: angles)
        #else
        let (next, point) = camera.project(angles)
        angles = next
        #endif
        checksum += point.x + point.y
    }
    return (Double(DispatchTime.now().uptimeNanoseconds - start) / Double(count), checksum)
}

let warmup = sample()
let times = (0..<7).map { _ in sample().0 }.sorted()
print("median ns/input", times[3], "checksum", warmup.1, "samples", times)
