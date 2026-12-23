//! A normalized, top-down 256 × 256 avatar and its alpha hit mask.
use agentaim_core::{AimPoint, AimTarget};
use std::sync::Arc;

const SIDE: usize = 256;
const PIXELS: usize = SIDE * SIDE;
const ALPHA_THRESHOLD: u8 = 128;
const STORAGE_PREFIX: &str = "bgra-v1:";

/// Straight-alpha BGRA pixels, shared between settings and active rounds.
#[derive(Clone, Debug)]
pub struct Avatar {
    pixels: Arc<[[u8; 4]]>,
    #[cfg(windows)]
    cache: std::rc::Rc<std::cell::OnceCell<native::CachedBitmap>>,
}

impl Avatar {
    fn from_pixels(pixels: Vec<[u8; 4]>) -> Option<Self> {
        if pixels.len() != PIXELS || !pixels.iter().any(|p| p[3] >= ALPHA_THRESHOLD) {
            return None;
        }
        Some(Self {
            pixels: pixels.into(),
            #[cfg(windows)]
            cache: Default::default(),
        })
    }

    pub fn contains(&self, point: AimPoint, target: AimTarget) -> bool {
        if target.diameter <= 0.0 || !target.diameter.is_finite() {
            return false;
        }
        let u = 0.5 + (point.x - target.center.x) / target.diameter;
        let v = 0.5 + (point.y - target.center.y) / target.diameter;
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return false;
        }
        let x = ((u * SIDE as f64) as usize).min(SIDE - 1);
        let y = ((v * SIDE as f64) as usize).min(SIDE - 1);
        self.pixels[y * SIDE + x][3] >= ALPHA_THRESHOLD
    }

    /// A bounded, versioned format containing only the processed image pixels.
    pub fn encode(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut encoded = String::with_capacity(STORAGE_PREFIX.len() + PIXELS * 8);
        encoded.push_str(STORAGE_PREFIX);
        for byte in self.pixels.iter().flatten() {
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 15) as usize] as char);
        }
        encoded
    }

    pub fn decode(data: &str) -> Option<Self> {
        let bytes = data.strip_prefix(STORAGE_PREFIX)?.as_bytes();
        if bytes.len() != PIXELS * 8 {
            return None;
        }
        fn hex(byte: u8) -> Option<u8> {
            match byte {
                b'0'..=b'9' => Some(byte - b'0'),
                b'a'..=b'f' => Some(byte - b'a' + 10),
                _ => None,
            }
        }
        let mut pixels = Vec::with_capacity(PIXELS);
        for chunk in bytes.as_chunks::<8>().0 {
            let mut pixel = [0; 4];
            for (channel, pair) in pixel.iter_mut().zip(chunk.as_chunks::<2>().0) {
                *channel = hex(pair[0])? * 16 + hex(pair[1])?;
            }
            pixels.push(pixel);
        }
        Self::from_pixels(pixels)
    }
}

#[cfg(any(windows, test))]
fn normalize(source: &[[u8; 4]], width: usize, height: usize) -> Option<Avatar> {
    if width == 0 || height == 0 || width.checked_mul(height)? != source.len() {
        return None;
    }
    let opaque = source.iter().all(|p| p[3] == 255);
    let (mut left, mut top, mut right, mut bottom) = (0, 0, width - 1, height - 1);
    if !opaque {
        (left, top, right, bottom) = (width, height, 0, 0);
        for (i, pixel) in source.iter().enumerate() {
            if pixel[3] >= ALPHA_THRESHOLD {
                let (x, y) = (i % width, i / width);
                left = left.min(x);
                top = top.min(y);
                right = right.max(x);
                bottom = bottom.max(y);
            }
        }
        if left > right || top > bottom {
            return None;
        }
    }
    let crop_width = (right - left + 1) as f64;
    let crop_height = (bottom - top + 1) as f64;
    let scale = if opaque {
        SIDE as f64 / crop_width.min(crop_height)
    } else {
        SIDE as f64 / crop_width.max(crop_height)
    };
    let fit_width = crop_width * scale;
    let fit_height = crop_height * scale;
    let offset_x = (SIDE as f64 - fit_width) / 2.0;
    let offset_y = (SIDE as f64 - fit_height) / 2.0;
    let mut pixels = Vec::with_capacity(PIXELS);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let fx = x as f64 + 0.5 - offset_x;
            let fy = y as f64 + 0.5 - offset_y;
            if fx < 0.0 || fy < 0.0 || fx >= fit_width || fy >= fit_height {
                pixels.push([0; 4]);
                continue;
            }
            let sx = (fx / scale - 0.5 + left as f64).clamp(left as f64, right as f64);
            let sy = (fy / scale - 0.5 + top as f64).clamp(top as f64, bottom as f64);
            let (x0, y0) = (sx.floor() as usize, sy.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(right), (y0 + 1).min(bottom));
            let (dx, dy) = (sx - x0 as f64, sy - y0 as f64);
            let samples = [
                (source[y0 * width + x0], (1.0 - dx) * (1.0 - dy)),
                (source[y0 * width + x1], dx * (1.0 - dy)),
                (source[y1 * width + x0], (1.0 - dx) * dy),
                (source[y1 * width + x1], dx * dy),
            ];
            // Interpolate premultiplied channels so invisible RGB cannot bleed into artwork.
            let alpha: f64 = samples.iter().map(|(p, w)| p[3] as f64 * w).sum();
            let mut pixel = [0; 4];
            if alpha > 0.0 {
                for channel in 0..3 {
                    let premultiplied: f64 = samples
                        .iter()
                        .map(|(p, w)| p[channel] as f64 * p[3] as f64 * w)
                        .sum();
                    pixel[channel] = (premultiplied / alpha).round() as u8;
                }
            }
            let coverage = if opaque {
                let radius = SIDE as f64 / 2.0;
                let distance = (x as f64 + 0.5 - radius).hypot(y as f64 + 0.5 - radius);
                (radius + 0.5 - distance).clamp(0.0, 1.0)
            } else {
                1.0
            };
            pixel[3] = (alpha * coverage).round() as u8;
            if pixel[3] == 0 {
                pixel = [0; 4];
            }
            pixels.push(pixel);
        }
    }
    Avatar::from_pixels(pixels)
}

#[cfg(windows)]
mod native;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_mask_matches_top_down_coordinates_and_closed_edges() {
        let mut pixels = vec![[0; 4]; PIXELS];
        pixels[0][3] = 128;
        pixels[SIDE - 1][3] = 127;
        pixels[PIXELS - 1][3] = 255;
        let avatar = Avatar::from_pixels(pixels).unwrap();
        let target = AimTarget::new(AimPoint::new(100.0, 100.0), 20.0);
        assert!(avatar.contains(AimPoint::new(90.0, 90.0), target));
        assert!(!avatar.contains(AimPoint::new(110.0, 90.0), target));
        assert!(!avatar.contains(AimPoint::new(90.0, 110.0), target));
        assert!(avatar.contains(AimPoint::new(110.0, 110.0), target));
        assert!(!avatar.contains(AimPoint::new(110.01, 110.0), target));
        assert!(!avatar.contains(AimPoint::new(f64::NAN, 90.0), target));
    }

    #[test]
    fn transparent_padding_is_cropped_then_aspect_fit() {
        let mut source = vec![[0; 4]; 6 * 4];
        source[7] = [20, 40, 80, 255];
        source[8] = [20, 40, 80, 255];
        let avatar = normalize(&source, 6, 4).unwrap();
        assert_eq!(avatar.pixels[128 * SIDE], [20, 40, 80, 255]);
        assert_eq!(avatar.pixels[128 * SIDE + SIDE - 1], [20, 40, 80, 255]);
        assert_eq!(avatar.pixels[0], [0; 4]);
        assert!(normalize(&[[0, 0, 0, 127]], 1, 1).is_none());
    }

    #[test]
    fn opaque_artwork_fills_a_circle() {
        let source = [[20, 40, 80, 255]; 6];
        let avatar = normalize(&source, 3, 2).unwrap();
        assert_eq!(avatar.pixels[128 * SIDE + 128], source[0]);
        assert_eq!(avatar.pixels[0], [0; 4]);
        assert_eq!(avatar.pixels[PIXELS - 1], [0; 4]);
        assert!(avatar.pixels[128][3] >= ALPHA_THRESHOLD);
    }

    #[test]
    fn storage_round_trip_and_validation() {
        let avatar = normalize(&[[10, 20, 30, 255]], 1, 1).unwrap();
        let encoded = avatar.encode();
        let restored = Avatar::decode(&encoded).unwrap();
        assert_eq!(avatar.pixels, restored.pixels);
        assert!(Arc::ptr_eq(&avatar.pixels, &avatar.clone().pixels));
        assert!(Avatar::decode(&encoded[..encoded.len() - 1]).is_none());
        assert!(Avatar::decode(&format!("{STORAGE_PREFIX}{}", "00".repeat(PIXELS * 4))).is_none());
        assert!(
            Avatar::decode(&format!("{STORAGE_PREFIX}{}", "ffzzffff".repeat(PIXELS))).is_none()
        );
    }
}
