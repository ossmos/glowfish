use bevy::prelude::*;

use crate::Colormap;

/// Colour of cells without data.
pub const PLACEHOLDER: Color = Color::srgb(0.33, 0.33, 0.35);

/// The viridis colormap for `t` in `0.0..=1.0`, as a polynomial fit (also used in the shader,
/// keep both in sync). Perceptually uniform and readable with colour vision deficiencies.
pub fn viridis(t: f32) -> Color {
    const C: [[f32; 3]; 7] = [
        [0.277_727_3, 0.005_407_344, 0.334_099_8],
        [0.105_093_04, 1.404_613_5, 1.384_590_2],
        [-0.330_861_83, 0.214_847_56, 0.095_095_16],
        [-4.634_230_5, -5.799_101, -19.332_441],
        [6.228_27, 14.179_933, 56.690_55],
        [4.776_385, -13.745_145, -65.353_035],
        [-5.435_456, 4.645_852_6, 26.312_435],
    ];
    let t = t.clamp(0.0, 1.0);
    let channel = |i: usize| {
        C.iter()
            .rev()
            .fold(0.0, |acc, c| acc * t + c[i])
            .clamp(0.0, 1.0)
    };
    Color::srgb(channel(0), channel(1), channel(2))
}

/// The jet colormap for `t` in `0.0..=1.0`: dark blue, blue, cyan, yellow, red, dark red,
/// piecewise linear like MATLAB's `jet` (also used in the shader, keep both in sync). Familiar,
/// but not perceptually uniform: its bright cyan and yellow bands look like edges in the data.
pub fn jet(t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let channel = |center: f32| (1.5 - (4.0 * t - center).abs()).clamp(0.0, 1.0);
    Color::srgb(channel(3.0), channel(2.0), channel(1.0))
}

/// The Analyzer4D colormap for `t` in `0.0..=1.0`, piecewise linear (also used in the shader,
/// keep both in sync): blue to red up to 0.1, red to yellow up to 0.5, yellow to white up to 0.9,
/// then white.
pub fn analyzer4d(t: f32) -> Color {
    const BLUE: [f32; 3] = [0.0, 0.0, 1.0];
    const RED: [f32; 3] = [1.0, 0.0, 0.0];
    const YELLOW: [f32; 3] = [1.0, 1.0, 0.0];
    const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
    let mix = |a: [f32; 3], b: [f32; 3], f: f32| {
        let f = f.clamp(0.0, 1.0);
        Color::srgb(
            a[0] + (b[0] - a[0]) * f,
            a[1] + (b[1] - a[1]) * f,
            a[2] + (b[2] - a[2]) * f,
        )
    };
    let t = t.clamp(0.0, 1.0);
    if t < 0.1 {
        mix(BLUE, RED, t / 0.1)
    } else if t < 0.5 {
        mix(RED, YELLOW, (t - 0.1) / 0.4)
    } else {
        // reaches white at 0.9 and stays there
        mix(YELLOW, WHITE, (t - 0.5) / 0.4)
    }
}

impl Colormap {
    /// The colour for `t` in `0.0..=1.0`.
    pub fn color(self, t: f32) -> Color {
        match self {
            Colormap::Viridis => viridis(t),
            Colormap::Jet => jet(t),
            Colormap::Analyzer4D => analyzer4d(t),
        }
    }
}

/// RGBA8 sRGB bytes of `color`.
pub fn rgba8(color: Color) -> [u8; 4] {
    color.to_srgba().to_u8_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viridis_endpoints() {
        // dark purple to yellow
        let [r, g, b, _] = rgba8(viridis(0.0));
        assert!(r < 80 && g < 10 && b > 70, "{r} {g} {b}");
        let [r, g, b, _] = rgba8(viridis(1.0));
        assert!(r > 230 && g > 220 && b < 60, "{r} {g} {b}");
        assert_eq!(viridis(-1.0), viridis(0.0));
    }

    #[test]
    fn jet_runs_from_dark_blue_over_green_to_dark_red() {
        assert_eq!(rgba8(jet(0.0)), [0, 0, 128, 255]);
        assert_eq!(rgba8(jet(0.5)), [128, 255, 128, 255]);
        assert_eq!(rgba8(jet(1.0)), [128, 0, 0, 255]);
        // pure blue, cyan, yellow and red on the way
        assert_eq!(rgba8(jet(0.125)), [0, 0, 255, 255]);
        assert_eq!(rgba8(jet(0.375)), [0, 255, 255, 255]);
        assert_eq!(rgba8(jet(0.625)), [255, 255, 0, 255]);
        assert_eq!(rgba8(jet(0.875)), [255, 0, 0, 255]);
        assert_eq!(jet(2.0), jet(1.0));
        assert_eq!(Colormap::Jet.color(0.3), jet(0.3));
        assert_eq!(Colormap::default().color(0.3), viridis(0.3));
    }

    #[test]
    fn analyzer4d_runs_from_blue_over_red_and_yellow_to_white() {
        assert_eq!(rgba8(analyzer4d(0.0)), [0, 0, 255, 255]);
        assert_eq!(rgba8(analyzer4d(0.05)), [128, 0, 128, 255]);
        assert_eq!(rgba8(analyzer4d(0.1)), [255, 0, 0, 255]);
        assert_eq!(rgba8(analyzer4d(0.3)), [255, 128, 0, 255]);
        assert_eq!(rgba8(analyzer4d(0.5)), [255, 255, 0, 255]);
        // halfway from yellow to white; (0.7 - 0.5) / 0.4 rounds to just below 0.5 in f32
        let [r, g, b, _] = rgba8(analyzer4d(0.7));
        assert!(
            r == 255 && g == 255 && (127..=128).contains(&b),
            "{r} {g} {b}"
        );
        assert_eq!(rgba8(analyzer4d(0.9)), [255, 255, 255, 255]);
        assert_eq!(rgba8(analyzer4d(1.0)), [255, 255, 255, 255]);
        assert_eq!(analyzer4d(-1.0), analyzer4d(0.0));
        assert_eq!(analyzer4d(2.0), analyzer4d(1.0));
        assert_eq!(Colormap::Analyzer4D.color(0.3), analyzer4d(0.3));
    }
}
