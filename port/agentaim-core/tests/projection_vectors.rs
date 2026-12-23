use agentaim_core::{AimAngles, PerspectiveProjection};
use serde::Deserialize;

#[derive(Deserialize)]
struct Sample {
    dx: f64,
    dy: f64,
    yaw: f64,
    pitch: f64,
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct Scenario {
    width: f64,
    height: f64,
    fov: f64,
    samples: Vec<Sample>,
}

#[test]
fn projection_matches_shared_edge_and_reversal_vectors() {
    let cases: Vec<Scenario> =
        serde_json::from_str(include_str!("../../../fixtures/projection-v1.json")).unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        let camera = PerspectiveProjection::new(case.fov, case.width, case.height, 18.0).unwrap();
        let mut angles = AimAngles::default();
        for sample in case.samples {
            angles.yaw_degrees += sample.dx;
            angles.pitch_degrees += sample.dy;
            let (next, point) = camera.project(angles);
            angles = next;
            assert!((angles.yaw_degrees - sample.yaw).abs() < 1e-9);
            assert!((angles.pitch_degrees - sample.pitch).abs() < 1e-9);
            assert!((point.x - sample.x).abs() < 1e-9);
            assert!((point.y - sample.y).abs() < 1e-9);
        }
    }
}
