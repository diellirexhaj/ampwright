//! The icon of the window: a knob, drawn here so that there is no file to load.

use eframe::egui::IconData;

const SIZE: usize = 64;

pub fn icon() -> IconData {
    // Four points per pixel in each direction give smooth edges.
    const FINE: usize = 4;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0u32; 4];
            for i in 0..FINE * FINE {
                let at = |pixel: usize, step: usize| {
                    let fine = pixel as f32 + (step as f32 + 0.5) / FINE as f32;
                    fine / SIZE as f32 * 2.0 - 1.0
                };
                let [r, g, b, a] = color(at(x, i % FINE), at(y, i / FINE));
                for (sum, c) in sum
                    .iter_mut()
                    .zip([r * a / 255, g * a / 255, b * a / 255, a])
                {
                    *sum += c;
                }
            }
            let n = (FINE * FINE) as u32;
            let alpha = sum[3] / n;
            let straight = |c: u32| (c / n * 255).checked_div(alpha).unwrap_or(0).min(255) as u8;
            rgba.extend([
                straight(sum[0]),
                straight(sum[1]),
                straight(sum[2]),
                alpha as u8,
            ]);
        }
    }
    IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

/// Colour at a point from -1 to 1.
fn color(x: f32, y: f32) -> [u32; 4] {
    let radius = x.hypot(y);
    // The pointer stands at two o'clock.
    let (sin, cos) = 0.6f32.sin_cos();
    let along = x * sin - y * cos;
    let across = x * cos + y * sin;
    if across.abs() < 0.09 && (0.25..0.78).contains(&along) {
        [0xf2, 0xf2, 0xf3, 255]
    } else if radius < 0.9 {
        [0x1b, 0x2f, 0x9e, 255]
    } else {
        [0; 4]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_icon_is_round() {
        let icon = super::icon();
        let alpha = |x: usize, y: usize| icon.rgba[(y * 64 + x) * 4 + 3];
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        assert_eq!((alpha(0, 0), alpha(32, 32)), (0, 255));
    }
}
