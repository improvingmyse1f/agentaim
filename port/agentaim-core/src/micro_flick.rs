use crate::{AimAngles, AimPoint, AimTarget, PerspectiveProjection, SplitMix64};

#[derive(Clone, Copy)]
pub struct MicroFlick {
    offset: AimAngles,
}

impl MicroFlick {
    pub fn new(rng: &mut SplitMix64) -> Self {
        let direction = if rng.next_unit() < 0.5 { -1.0 } else { 1.0 };
        Self {
            offset: AimAngles {
                yaw_degrees: direction * rng.next_double(2.5, 10.0),
                pitch_degrees: rng.next_double(-2.0, 2.0),
            },
        }
    }

    pub fn advance(&mut self, delta: AimAngles, camera: PerspectiveProjection) -> AimTarget {
        self.offset.yaw_degrees -= delta.yaw_degrees;
        self.offset.pitch_degrees -= delta.pitch_degrees;
        let (angles, point) = camera.project(self.offset);
        self.offset = angles;
        AimTarget::new(
            AimPoint::new(point.x, point.y),
            camera.focal_length() * (2.0 * 0.8_f64.to_radians().tan()),
        )
    }
}
