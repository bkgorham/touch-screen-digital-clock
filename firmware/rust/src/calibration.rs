pub(crate) type Coordinates = (i32, i32);

pub(crate) const TARGETS: [Coordinates; 4] = [(24, 24), (295, 24), (24, 215), (295, 215)];

/// The first three raw points define an affine mapping to the LCD.
pub(crate) struct Calibration {
    origin: Coordinates,
    right: Coordinates,
    down: Coordinates,
    determinant: i32,
}

impl Calibration {
    pub(crate) fn from_points(points: [Coordinates; 3]) -> Option<Self> {
        if points
            .iter()
            .any(|&(x, y)| !(0..=4095).contains(&x) || !(0..=4095).contains(&y))
        {
            return None;
        }
        let [origin, right, down] = points;
        let right = (right.0 - origin.0, right.1 - origin.1);
        let down = (down.0 - origin.0, down.1 - origin.1);
        let determinant = right.0 * down.1 - right.1 * down.0;
        (determinant.abs() >= 1_000_000).then_some(Self {
            origin,
            right,
            down,
            determinant,
        })
    }

    pub(crate) fn map(&self, raw: Coordinates) -> Coordinates {
        let x = raw.0 - self.origin.0;
        let y = raw.1 - self.origin.1;
        let along_right = x * self.down.1 - y * self.down.0;
        let along_down = self.right.0 * y - self.right.1 * x;
        (
            TARGETS[0].0
                + (i64::from(along_right) * i64::from(TARGETS[1].0 - TARGETS[0].0)
                    / i64::from(self.determinant)) as i32,
            TARGETS[0].1
                + (i64::from(along_down) * i64::from(TARGETS[2].1 - TARGETS[0].1)
                    / i64::from(self.determinant)) as i32,
        )
    }

    pub(crate) fn validates(&self, raw: Coordinates) -> bool {
        let (x, y) = self.map(raw);
        (x - TARGETS[3].0).abs() <= 20 && (y - TARGETS[3].1).abs() <= 20
    }
}

pub(crate) fn encode(points: [Coordinates; 3]) -> [u8; 12] {
    let mut bytes = [0; 12];
    for (index, (x, y)) in points.into_iter().enumerate() {
        let start = index * 4;
        bytes[start..start + 2].copy_from_slice(&(x as u16).to_le_bytes());
        bytes[start + 2..start + 4].copy_from_slice(&(y as u16).to_le_bytes());
    }
    bytes
}

pub(crate) fn decode(bytes: &[u8]) -> Option<Calibration> {
    if bytes.len() != 12 {
        return None;
    }
    Calibration::from_points(std::array::from_fn(|index| {
        let start = index * 4;
        let x = u16::from_le_bytes([bytes[start], bytes[start + 1]]);
        let y = u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]);
        (i32::from(x), i32::from(y))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_swapped_and_reversed_axes() {
        let points = [(830, 3700), (890, 650), (3300, 3760)];
        let calibration = decode(&encode(points)).unwrap();
        for (raw, target) in points.into_iter().zip(TARGETS) {
            assert_eq!(calibration.map(raw), target);
        }
        assert!(calibration.validates((3360, 710)));
        assert!(!calibration.validates((3000, 1000)));
    }

    #[test]
    fn rejects_repeated_taps_and_invalid_storage() {
        assert!(Calibration::from_points([(830, 1000); 3]).is_none());
        assert!(decode(&[0; 8]).is_none());
        assert!(decode(&[255; 12]).is_none());
    }
}
