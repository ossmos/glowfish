//! Highlights: marked time ranges, frequency ranges, time × frequency regions and amplitude
//! ranges of a spectrogram.
//!
//! A highlight is the intersection of up to three ranges in physical units (ms, Hz, raw
//! amplitude), so it stays valid at every zoom level. How it is drawn depends on its style:
//! `tint` and `fill` colour the data inside it (in the spectrogram shader, per fragment, so the
//! edges stay exact even when one cell covers many rows), `box` and `outline` draw lines around
//! it. Every highlight also marks its ranges on the axes and the timeline, and can darken the
//! data outside of all highlights ([`VisualizationConfig::dim_outside_highlights`]).

use bevy::prelude::*;
use glowfish_data::{Grid, MinMaxCell};

use crate::indicator::is_loading;
use crate::layout::{FREQ_EXTENT, TIME_EXTENT, VALUE_EXTENT};
use crate::spectrogram::value_range;
use crate::{DataKind, Dataset, DisplayedGrid, Loading, Selection, VisualizationConfig};

/// Most highlights the spectrogram shader handles; further ones are only outlined.
pub const MAX_SHADED_HIGHLIGHTS: usize = 8;
/// Stands for an open end of a range in shader units (finite: infinities are not portable).
const UNBOUNDED: f32 = 1e30;
/// Line width of boxes and outlines in logical pixels at a UI scale of 1.
const LINE_WIDTH: f32 = 3.0;
/// Outlines on the ground are lifted a little so they are not hidden in the ground plane.
const GROUND_LIFT: f32 = 0.01;

/// A range of values; `None` ends are open.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Span {
    pub start: Option<f64>,
    pub end: Option<f64>,
}

impl Span {
    pub fn new(start: Option<f64>, end: Option<f64>) -> Self {
        Self { start, end }
    }

    /// The span with open ends replaced by `-limit` and `limit`.
    fn bounded(self, limit: f64) -> (f64, f64) {
        (self.start.unwrap_or(-limit), self.end.unwrap_or(limit))
    }
}

/// How a highlight is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HighlightStyle {
    /// The data inside keeps its colormap, mixed half with the highlight colour.
    #[default]
    Tint,
    /// The data inside is drawn in the highlight colour; shape and light stay visible.
    Fill,
    /// A wireframe box around the region, from the amplitude range (or the ground) to the top.
    Box,
    /// A rectangle around the region on the ground.
    Outline,
}

/// A marked part of the data: the intersection of the ranges that are set.
#[derive(Debug, Clone, PartialEq)]
pub struct Highlight {
    /// Time from the start of the file in ms; `None` for the whole file.
    pub time_ms: Option<Span>,
    /// Frequency in Hz; `None` for all frequencies.
    pub freq_hz: Option<Span>,
    /// Raw amplitude (the maximum of a cell is tested); `None` for all values.
    pub amplitude: Option<Span>,
    pub style: HighlightStyle,
    pub color: Color,
    /// Shown next to the region and in the legend.
    pub label: Option<String>,
}

impl Highlight {
    /// The rows `(start, end)` of the time range; open ends are far outside of the file.
    pub fn rows(&self, dataset: &Dataset) -> (f64, f64) {
        let (start, end) = self.time_ms.unwrap_or_default().bounded(f64::MAX / 1e7);
        let to_row = |ms: f64| ms * 1e6 / dataset.row_duration;
        (to_row(start), to_row(end))
    }

    /// The bands `(start, end)` of the frequency range (fractional); open ends are far outside.
    pub fn bands(&self, dataset: &Dataset) -> (f64, f64) {
        let (start, end) = self.freq_hz.unwrap_or_default().bounded(f64::MAX / 1e7);
        let to_band = |hz: f64| (hz - dataset.frq_start) / dataset.frq_per_band;
        (to_band(start), to_band(end))
    }

    /// The amplitude range `(min, max)`, open ends as ±[`f32::MAX`].
    pub fn amplitude_range(&self) -> (f32, f32) {
        let (min, max) = self.amplitude.unwrap_or_default().bounded(f64::MAX);
        (
            min.clamp(f32::MIN as f64, f32::MAX as f64) as f32,
            max.clamp(f32::MIN as f64, f32::MAX as f64) as f32,
        )
    }

    /// Whether the data inside is coloured by the shader.
    pub fn is_shaded(&self) -> bool {
        matches!(self.style, HighlightStyle::Tint | HighlightStyle::Fill)
    }
}

/// The region of a highlight in the local units of the spectrogram mesh for `grid`:
/// `[x0, x1, z0, z1]` with x in time cells from the first cell of the grid and z in frequency
/// cells. Open ends become ±[`UNBOUNDED`].
pub(crate) fn local_rect(
    highlight: &Highlight,
    dataset: &Dataset,
    grid: &Grid<MinMaxCell>,
) -> Vec4 {
    let rows_per_cell = grid.rows_per_cell() as f64;
    let local = |value: f64| (value as f32).clamp(-UNBOUNDED, UNBOUNDED);
    let (start, end) = highlight.rows(dataset);
    let to_x = |row: f64| local(row / rows_per_cell - grid.first_cell as f64);
    let (low, high) = highlight.bands(dataset);
    let to_z = |band: f64| local(band / grid.bands_per_cell as f64);
    let x = match highlight.time_ms {
        Some(_) => (to_x(start), to_x(end)),
        None => (-UNBOUNDED, UNBOUNDED),
    };
    let z = match highlight.freq_hz {
        Some(_) => (to_z(low), to_z(high)),
        None => (-UNBOUNDED, UNBOUNDED),
    };
    Vec4::new(x.0, x.1, z.0, z.1)
}

/// The region of a highlight on the ground of the 3D view, `(x range, z range)` in world units,
/// clipped to the displayed data; `None` if it is not visible.
pub(crate) fn ground_rect(
    highlight: &Highlight,
    dataset: &Dataset,
    selection: &Selection,
) -> Option<(Vec2, Vec2)> {
    let span = selection.span().max(f64::MIN_POSITIVE);
    let (start, end) = highlight.rows(dataset);
    let to_x = |row: f64| ((row - selection.start) / span * TIME_EXTENT as f64) as f32;
    let x = Vec2::new(
        to_x(start).clamp(0.0, TIME_EXTENT),
        to_x(end).clamp(0.0, TIME_EXTENT),
    );
    let bands = dataset.bands().max(1) as f64;
    let (low, high) = highlight.bands(dataset);
    let to_z = |band: f64| (band / bands * FREQ_EXTENT as f64) as f32;
    let z = Vec2::new(
        to_z(low).clamp(0.0, FREQ_EXTENT),
        to_z(high).clamp(0.0, FREQ_EXTENT),
    );
    (x.x < x.y && z.x < z.y).then_some((x, z))
}

/// Boxes that are hidden behind the data where they pass behind it, for depth.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub(crate) struct HighlightBoxGizmos;

/// Outlines and axis markers; drawn on top, since the data mostly covers the ground.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub(crate) struct HighlightGroundGizmos;

pub struct HighlightPlugin;

impl Plugin for HighlightPlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<HighlightBoxGizmos>()
            .init_gizmo_group::<HighlightGroundGizmos>()
            .add_systems(
                Update,
                (configure_gizmos, draw_highlights)
                    .chain()
                    .after(crate::DataSystems)
                    .run_if(resource_exists::<Dataset>),
            );
    }
}

/// Line widths follow the label size like the axes, so exported images keep their proportions.
fn configure_gizmos(
    ui_scale: Res<UiScale>,
    mut store: ResMut<GizmoConfigStore>,
    mut done: Local<bool>,
) {
    if *done && !ui_scale.is_changed() {
        return;
    }
    *done = true;
    let (config, _) = store.config_mut::<HighlightBoxGizmos>();
    config.line.width = LINE_WIDTH * ui_scale.0;
    let (config, _) = store.config_mut::<HighlightGroundGizmos>();
    config.line.width = LINE_WIDTH * ui_scale.0;
    config.depth_bias = -1.0;
}

#[allow(clippy::too_many_arguments)]
fn draw_highlights(
    mut boxes: Gizmos<HighlightBoxGizmos>,
    mut ground: Gizmos<HighlightGroundGizmos>,
    dataset: Res<Dataset>,
    config: Res<VisualizationConfig>,
    selection: Option<Res<Selection>>,
    displayed: Option<Res<DisplayedGrid>>,
    loading: Res<Loading>,
) {
    if dataset.kind != DataKind::Spectrogram || config.highlights.is_empty() {
        return;
    }
    let (Some(selection), Some(displayed)) = (selection, displayed) else {
        return;
    };
    if is_loading(Some(&displayed), &loading) {
        return;
    }
    let range = value_range(config.scaling, dataset.full_scale, &displayed.grid);
    for highlight in &config.highlights {
        let Some((x, z)) = ground_rect(highlight, &dataset, &selection) else {
            continue;
        };
        let color = highlight.color;
        match highlight.style {
            HighlightStyle::Box => {
                let (min, max) = highlight.amplitude_range();
                let height = |value: f32| range.normalize(value).clamp(0.0, 1.0) * VALUE_EXTENT;
                let (bottom, top) = match highlight.amplitude {
                    Some(_) => (height(min), height(max)),
                    None => (0.0, VALUE_EXTENT),
                };
                let center = Vec3::new((x.x + x.y) / 2.0, (bottom + top) / 2.0, (z.x + z.y) / 2.0);
                let size = Vec3::new(x.y - x.x, (top - bottom).max(GROUND_LIFT), z.y - z.x);
                boxes.cube(Transform::from_translation(center).with_scale(size), color);
            }
            HighlightStyle::Outline => {
                ground_rectangle(&mut ground, x, z, color);
            }
            HighlightStyle::Tint | HighlightStyle::Fill => {}
        }
        if config.axes {
            axis_markers(&mut ground, highlight, x, z, color);
        }
    }
}

fn ground_rectangle(gizmos: &mut Gizmos<HighlightGroundGizmos>, x: Vec2, z: Vec2, color: Color) {
    let corner = |x: f32, z: f32| Vec3::new(x, GROUND_LIFT, z);
    gizmos.linestrip(
        [
            corner(x.x, z.x),
            corner(x.y, z.x),
            corner(x.y, z.y),
            corner(x.x, z.y),
            corner(x.x, z.x),
        ],
        color,
    );
}

/// The time and frequency ranges as coloured segments on the axes (see `axes.rs`).
fn axis_markers(
    gizmos: &mut Gizmos<HighlightGroundGizmos>,
    highlight: &Highlight,
    x: Vec2,
    z: Vec2,
    color: Color,
) {
    use crate::axes::OFFSET;
    if highlight.time_ms.is_some() {
        let at = FREQ_EXTENT + OFFSET;
        gizmos.line(Vec3::new(x.x, 0.0, at), Vec3::new(x.y, 0.0, at), color);
    }
    if highlight.freq_hz.is_some() {
        let at = -OFFSET;
        gizmos.line(Vec3::new(at, 0.0, z.x), Vec3::new(at, 0.0, z.y), color);
    }
}

/// The position on the timeline (fractions of its width and height, top = highest frequency)
/// of a highlight: `(left, width, top, height)`; `None` without a time or frequency range or if
/// it is outside of the file.
pub(crate) fn timeline_rect(highlight: &Highlight, dataset: &Dataset) -> Option<Vec4> {
    if highlight.time_ms.is_none() && highlight.freq_hz.is_none() {
        return None;
    }
    let rows = dataset.rows().max(1) as f64;
    let bands = dataset.bands().max(1) as f64;
    let (start, end) = highlight.rows(dataset);
    let (low, high) = highlight.bands(dataset);
    let (left, right) = ((start / rows).clamp(0.0, 1.0), (end / rows).clamp(0.0, 1.0));
    let (bottom, top) = (
        (low / bands).clamp(0.0, 1.0),
        (high / bands).clamp(0.0, 1.0),
    );
    (left < right && bottom < top).then(|| {
        Vec4::new(
            left as f32,
            (right - left) as f32,
            (1.0 - top) as f32,
            (top - bottom) as f32,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loading::tests::dataset;

    fn highlight(time: Option<Span>, freq: Option<Span>) -> Highlight {
        Highlight {
            time_ms: time,
            freq_hz: freq,
            amplitude: None,
            style: HighlightStyle::Box,
            color: Color::WHITE,
            label: None,
        }
    }

    fn grid(first_cell: u64, level: u32) -> Grid<MinMaxCell> {
        Grid {
            range: 0..1,
            level,
            first_cell,
            time_cells: 6,
            freq_cells: 3,
            bands_per_cell: 2,
            bands: 6,
            cells: vec![MinMaxCell { min: 0.0, max: 1.0 }; 18],
        }
    }

    #[test]
    fn local_rect_follows_the_cells() {
        let data = dataset(DataKind::Spectrogram, 1_000, 6);
        let ms = |row: f64| data.row_time_ms(row);
        let hz = |band: f64| data.band_frequency(band);
        let h = highlight(
            Some(Span::new(Some(ms(10.0)), Some(ms(30.0)))),
            Some(Span::new(Some(hz(1.0)), Some(hz(5.0)))),
        );
        // cells of 4 rows starting at row 8: rows 10..30 are cells 0.5..5.5
        let rect = local_rect(&h, &data, &grid(2, 2));
        let expected = Vec4::new(0.5, 5.5, 0.5, 2.5);
        assert!((rect - expected).abs().max_element() < 1e-4, "{rect}");
        // the same highlight at full resolution
        let rect = local_rect(&h, &data, &grid(0, 0));
        let expected = Vec4::new(10.0, 30.0, 0.5, 2.5);
        assert!((rect - expected).abs().max_element() < 1e-4, "{rect}");
    }

    #[test]
    fn open_ranges_are_unbounded() {
        let data = dataset(DataKind::Spectrogram, 1_000, 6);
        let rect = local_rect(&highlight(None, None), &data, &grid(0, 0));
        assert_eq!(
            rect,
            Vec4::new(-UNBOUNDED, UNBOUNDED, -UNBOUNDED, UNBOUNDED)
        );
        let open = highlight(Some(Span::new(Some(data.row_time_ms(100.0)), None)), None);
        let rect = local_rect(&open, &data, &grid(0, 0));
        assert!((rect.x - 100.0).abs() < 1e-3);
        assert_eq!(rect.y, UNBOUNDED);
    }

    #[test]
    fn ground_rect_is_clipped_to_the_selection() {
        let data = dataset(DataKind::Spectrogram, 1_000, 8);
        let h = highlight(
            Some(Span::new(
                Some(data.row_time_ms(50.0)),
                Some(data.row_time_ms(500.0)),
            )),
            None,
        );
        let (x, z) = ground_rect(&h, &data, &Selection::new(0.0, 200.0)).unwrap();
        assert!((x.x - TIME_EXTENT / 4.0).abs() < 1e-4);
        assert_eq!(x.y, TIME_EXTENT);
        assert_eq!(z, Vec2::new(0.0, FREQ_EXTENT));
        assert!(ground_rect(&h, &data, &Selection::new(600.0, 800.0)).is_none());
    }

    #[test]
    fn timeline_rect_puts_high_frequencies_on_top() {
        let data = dataset(DataKind::Spectrogram, 1_000, 8);
        let h = highlight(
            Some(Span::new(
                Some(data.row_time_ms(250.0)),
                Some(data.row_time_ms(500.0)),
            )),
            Some(Span::new(
                Some(data.band_frequency(6.0)),
                Some(data.band_frequency(8.0)),
            )),
        );
        let rect = timeline_rect(&h, &data).unwrap();
        assert!(
            (rect - Vec4::new(0.25, 0.25, 0.0, 0.25))
                .abs()
                .max_element()
                < 1e-6
        );
        let threshold = Highlight {
            amplitude: Some(Span::new(Some(5.0), None)),
            ..highlight(None, None)
        };
        assert!(timeline_rect(&threshold, &data).is_none());
    }

    #[test]
    fn amplitude_range_with_open_ends() {
        let h = Highlight {
            amplitude: Some(Span::new(Some(5.0), None)),
            ..highlight(None, None)
        };
        assert_eq!(h.amplitude_range(), (5.0, f32::MAX));
        assert_eq!(
            highlight(None, None).amplitude_range(),
            (f32::MIN, f32::MAX)
        );
    }
}
