use bevy::asset::RenderAssetUsages;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::RequestRedraw;
use glowfish_data::{Grid, MinMaxCell};

use crate::camera::{BlocksViewInput, ViewRig, ground_point, view_cursor, view_size};
use crate::colormap::rgba8;
use crate::indicator::HideWhileLoading;
use crate::layout::{FREQ_EXTENT, TIME_EXTENT};
use crate::report::{ReportBusy, ViewerReport};
use crate::signal::{PLOT_MARGIN, plot_rect};
use crate::spectrogram::value_range;
use crate::timeline::TIMELINE_HEIGHT;
use crate::{
    Colormap, DataKind, Dataset, DisplayMode, DisplayedGrid, Layout, Selection,
    VisualizationConfig, VisualizationEntity, fill, format,
};

const BUTTON: Color = Color::srgb(0.2, 0.2, 0.22);
const BUTTON_HOVERED: Color = Color::srgb(0.28, 0.28, 0.31);
const BUTTON_SELECTED: Color = Color::srgb(0.88, 0.88, 0.88);
const TEXT: Color = Color::srgb(0.9, 0.9, 0.9);
const BORDER: Color = Color::srgb(0.7, 0.7, 0.7);
/// Border of a button whose picture is being rendered; the accent of the loading indicators.
const BUSY: Color = Color::srgb(0.16, 0.47, 0.84);
/// Seconds of one pulse of a busy button's border.
const BUSY_PERIOD: f32 = 1.2;
const LEGEND_STEPS: u32 = 256;

#[derive(Component)]
struct ModeButton(DisplayMode);

#[derive(Component)]
struct LegendLabel {
    top: bool,
}

#[derive(Component)]
struct Readout;

#[derive(Component)]
struct Title;

/// The colour bar of the legend; only meaningful for spectrograms.
#[derive(Component)]
struct LegendBar;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::clipboard::SystemClipboard>()
            .add_systems(
                Update,
                (
                    spawn_hud.run_if(resource_exists::<crate::Rebuild>),
                    (style_buttons, update_legend, update_readout, update_title)
                        .after(crate::DataSystems),
                )
                    .chain()
                    .run_if(resource_exists::<Dataset>),
            );
    }
}

fn text(value: impl Into<String>, size: f32) -> impl Bundle {
    colored_text(value, size, TEXT)
}

fn colored_text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

fn button(label: &str) -> impl Bundle {
    (button_frame(), children![text(label, 15.0)])
}

/// A button showing an icon instead of a label, the same size as a text button.
fn icon_button(icon: impl Bundle) -> impl Bundle {
    (button_frame(), children![icon])
}

fn button_frame() -> impl Bundle {
    (
        Button,
        Hovered::default(),
        BlocksViewInput,
        Node {
            padding: UiRect::axes(px(10), px(3)),
            border: px(2).all(),
            border_radius: BorderRadius::all(px(5)),
            ..default()
        },
        BorderColor::all(BORDER),
        BackgroundColor(BUTTON),
    )
}

/// A clipboard drawn from UI nodes in the text colour: a board with two lines of text and a
/// clip on top. As tall as a line of button text.
fn clipboard_icon() -> impl Bundle {
    let part = |left: f32, top: f32, width: f32, height: f32| Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    };
    (
        Node {
            width: px(13),
            height: px(18),
            ..default()
        },
        children![
            // board
            (
                Node {
                    border: px(1.5).all(),
                    border_radius: BorderRadius::all(px(2)),
                    ..part(0.0, 2.5, 13.0, 15.0)
                },
                BorderColor::all(TEXT),
            ),
            // clip
            (
                Node {
                    border_radius: BorderRadius::all(px(1)),
                    ..part(3.5, 1.0, 6.0, 4.0)
                },
                BackgroundColor(TEXT),
            ),
            // lines of text
            (part(3.5, 9.0, 6.0, 1.5), BackgroundColor(TEXT)),
            (part(3.5, 12.5, 6.0, 1.5), BackgroundColor(TEXT)),
        ],
    )
}

fn spawn_hud(
    mut commands: Commands,
    dataset: Res<Dataset>,
    config: Res<VisualizationConfig>,
    mut images: ResMut<Assets<Image>>,
) {
    let interactive = config.layout == Layout::Interactive;
    // the timeline only exists in the interactive layout
    let bottom = if interactive { TIMELINE_HEIGHT } else { 0.0 };
    let legend = images.add(Image::new(
        Extent3d {
            width: 1,
            height: LEGEND_STEPS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        legend_pixels(config.colormap),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    ));

    // top left: display mode (spectrograms only), or the title of a report
    if !interactive {
        commands.spawn((
            VisualizationEntity,
            HideWhileLoading,
            Node {
                position_type: PositionType::Absolute,
                left: px(config.view_left + 14.0),
                top: px(12),
                ..default()
            },
            children![(Title, text("", 16.0))],
        ));
    } else if dataset.kind == DataKind::Spectrogram {
        commands.spawn((
            VisualizationEntity,
            HideWhileLoading,
            Node {
                position_type: PositionType::Absolute,
                left: px(config.view_left + 10.0),
                top: px(10),
                column_gap: px(4),
                ..default()
            },
            children![
                (
                    button(&config.labels.surface),
                    ModeButton(DisplayMode::Surface),
                    observe(set_mode(DisplayMode::Surface))
                ),
                (
                    button(&config.labels.cubes),
                    ModeButton(DisplayMode::Cubes),
                    observe(set_mode(DisplayMode::Cubes))
                ),
            ],
        ));
    }

    // top right: export
    if interactive {
        commands.spawn((
            VisualizationEntity,
            HideWhileLoading,
            Node {
                position_type: PositionType::Absolute,
                right: px(10),
                top: px(10),
                column_gap: px(6),
                ..default()
            },
            children![
                (
                    button(&config.labels.save_png),
                    ReportBusy::default(),
                    observe(export_png)
                ),
                (
                    icon_button(clipboard_icon()),
                    ReportBusy::default(),
                    observe(crate::clipboard::copy)
                ),
            ],
        ));
    }

    // right: colour legend
    commands.spawn((
        VisualizationEntity,
        HideWhileLoading,
        Node {
            position_type: PositionType::Absolute,
            right: px(14),
            top: px(52),
            bottom: px(bottom + 40.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: px(4),
            ..default()
        },
        children![
            (LegendLabel { top: true }, text("", 13.0)),
            (
                LegendBar,
                ImageNode {
                    image_mode: NodeImageMode::Stretch,
                    ..ImageNode::new(legend)
                },
                Node {
                    width: px(14),
                    // fill the column instead of taking the image's 1 x 256 aspect ratio
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    border: px(1).all(),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.7, 0.7, 0.7)),
                // signals are drawn in one colour; the labels remain as the value range
                if dataset.kind == DataKind::Signal {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
            ),
            (LegendLabel { top: false }, text("", 13.0)),
        ],
    ));

    // bottom left: readout and axes
    let axes = match dataset.kind {
        DataKind::Spectrogram => config.labels.hint_spectrogram.clone(),
        DataKind::Signal => config.labels.hint_signal.clone(),
    };
    let labels = commands
        .spawn((
            VisualizationEntity,
            HideWhileLoading,
            Node {
                position_type: PositionType::Absolute,
                left: px(config.view_left + 10.0),
                bottom: px(bottom + 8.0),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
        ))
        .id();
    // the hint is redundant next to real axes
    if !config.axes {
        commands
            .entity(labels)
            .with_child(colored_text(axes, 13.0, Color::srgb(0.65, 0.65, 0.65)));
    }
    // highlights with a label: colour swatch and label
    if dataset.kind == DataKind::Spectrogram {
        for highlight in &config.highlights {
            let Some(label) = highlight.label.clone().filter(|l| !l.is_empty()) else {
                continue;
            };
            commands.entity(labels).with_child((
                Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Node {
                            width: px(12),
                            height: px(12),
                            ..default()
                        },
                        BackgroundColor(highlight.color),
                    ),
                    colored_text(label, 13.0, highlight.color),
                ],
            ));
        }
    }
    if interactive {
        commands
            .entity(labels)
            .with_child((Readout, text("", 14.0)));
    }
}

/// Report title: file name, time range and frequency range.
fn update_title(
    dataset: Res<Dataset>,
    selection: Option<Res<Selection>>,
    mut titles: Query<&mut Text, With<Title>>,
) {
    let Some(selection) = selection else { return };
    if !selection.is_changed() && !dataset.is_changed() {
        return;
    }
    let mut parts = vec![
        dataset.name.clone(),
        format!(
            "{} - {}",
            format::milliseconds(dataset.row_time_ms(selection.start)),
            format::milliseconds(dataset.row_time_ms(selection.end)),
        ),
    ];
    if dataset.kind == DataKind::Spectrogram {
        parts.push(format!(
            "{} - {}",
            format::frequency(dataset.band_frequency(0.0)),
            format::frequency(dataset.band_frequency(dataset.bands() as f64)),
        ));
    }
    let title = parts.join("    ");
    for mut text in &mut titles {
        text.0.clone_from(&title);
    }
}

fn set_mode(mode: DisplayMode) -> impl FnMut(On<Activate>, ResMut<VisualizationConfig>) {
    move |_, mut config| {
        if config.mode != mode {
            config.mode = mode;
        }
    }
}

fn export_png(activate: On<Activate>, view: ViewerReport, busy: Query<&ReportBusy>) {
    let Ok(busy) = busy.get(activate.entity) else {
        return;
    };
    let path = std::path::PathBuf::from(view.file_name());
    view.spawn(busy, move |image| {
        crate::save_png(&image, &path)
            .map(|()| format!("saved {}", path.display()))
            .map_err(|e| e.to_string())
    });
}

/// What [`style_buttons`] reads and changes on a button.
type ButtonStyle = (
    &'static Hovered,
    Option<&'static ModeButton>,
    Option<&'static mut ReportBusy>,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
    &'static Children,
);

fn style_buttons(
    config: Res<VisualizationConfig>,
    time: Res<Time<Real>>,
    mut buttons: Query<ButtonStyle, With<Button>>,
    mut texts: Query<&mut TextColor>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let now = time.elapsed_secs();
    for (hovered, mode, busy, mut background, mut border, children) in &mut buttons {
        let selected = mode.is_some_and(|m| m.0 == config.mode);
        // seconds since the render of this button started, while it runs
        let busy_for = busy.and_then(|mut busy| {
            // bookkeeping only; nothing reacts to changes of this component
            let busy = busy.bypass_change_detection();
            busy.since = busy.is_busy().then(|| busy.since.unwrap_or(now));
            busy.since.map(|since| now - since)
        });
        let busy = busy_for.is_some();
        let color = match (selected, busy, hovered.get()) {
            (true, _, _) => BUTTON_SELECTED,
            // a busy button ignores presses, so it does not light up under the cursor
            (false, false, true) => BUTTON_HOVERED,
            _ => BUTTON,
        };
        background.set_if_neq(BackgroundColor(color));
        let edge = match busy_for {
            Some(secs) => {
                // the viewer only draws on input; keep drawing while the border pulses
                redraw.write(RequestRedraw);
                BORDER.mix(&BUSY, busy_pulse(secs))
            }
            None => BORDER,
        };
        border.set_if_neq(BorderColor::all(edge));
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                let color = if selected { Color::BLACK } else { TEXT };
                text.set_if_neq(TextColor(color));
            }
        }
    }
}

/// How far a busy button's border is from its normal colour towards [`BUSY`], from 0 to 1, at
/// `secs` after the render started; fully blue right after the press.
fn busy_pulse(secs: f32) -> f32 {
    0.5 + 0.5 * (secs / BUSY_PERIOD * std::f32::consts::TAU).cos()
}

/// Rgba8 pixels of the colour bar, the highest value on top.
fn legend_pixels(colormap: Colormap) -> Vec<u8> {
    (0..LEGEND_STEPS)
        .rev()
        .flat_map(|i| rgba8(colormap.color(i as f32 / (LEGEND_STEPS - 1) as f32)))
        .collect()
}

fn update_legend(
    dataset: Res<Dataset>,
    config: Res<VisualizationConfig>,
    displayed: Option<Res<DisplayedGrid>>,
    mut labels: Query<(&LegendLabel, &mut Text, &mut Visibility)>,
    bars: Query<&ImageNode, With<LegendBar>>,
    mut images: ResMut<Assets<Image>>,
    mut colormap: Local<Option<Colormap>>,
) {
    if *colormap != Some(config.colormap) {
        *colormap = Some(config.colormap);
        for bar in &bars {
            if let Some(mut image) = images.get_mut(&bar.image) {
                image.data = Some(legend_pixels(config.colormap));
            }
        }
    }
    let Some(displayed) = displayed else { return };
    if !displayed.is_changed() && !config.is_changed() {
        return;
    }
    // a signal's amplitude axis shows the same range; spectrograms keep them for the colours
    let visible = !(config.axes && dataset.kind == DataKind::Signal);
    let range = value_range(config.scaling, dataset.full_scale, &displayed.grid);
    for (label, mut text, mut visibility) in &mut labels {
        text.0 = format::amplitude(if label.top { range.max } else { range.min });
        visibility.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// The cell holding `row` and `band`, if the grid has data there.
pub fn cell_at(grid: &Grid<MinMaxCell>, row: u64, band: usize) -> Option<MinMaxCell> {
    let t = (row >> grid.level).checked_sub(grid.first_cell)? as usize;
    let f = band / grid.bands_per_cell.max(1);
    grid.get(t, f).filter(|c| !c.is_empty())
}

#[allow(clippy::too_many_arguments)]
fn update_readout(
    dataset: Res<Dataset>,
    config: Res<VisualizationConfig>,
    selection: Option<Res<Selection>>,
    displayed: Option<Res<DisplayedGrid>>,
    window: Single<&Window>,
    ui_scale: Res<UiScale>,
    cameras: Query<(&Camera, &GlobalTransform), With<ViewRig>>,
    mut readouts: Query<&mut Text, With<Readout>>,
) {
    let (Some(selection), Some(displayed)) = (selection, displayed) else {
        return;
    };
    let cursor = view_cursor(&window, &config, ui_scale.0);
    // (row, band) under the cursor
    let target = cursor.and_then(|cursor| match dataset.kind {
        DataKind::Spectrogram => {
            let (camera, transform) = cameras.single().ok()?;
            let absolute = cursor + Vec2::new(config.view_left_px(ui_scale.0), 0.0);
            let point = ground_point(camera, transform, absolute)?;
            let inside =
                (0.0..=TIME_EXTENT).contains(&point.x) && (0.0..=FREQ_EXTENT).contains(&point.z);
            inside.then(|| {
                let row = selection.start + point.x as f64 / TIME_EXTENT as f64 * selection.span();
                let band = point.z / FREQ_EXTENT * dataset.bands() as f32;
                (row, band.min(dataset.bands() as f32 - 1.0) as usize)
            })
        }
        DataKind::Signal => {
            let rect = plot_rect(
                view_size(&window, &config, ui_scale.0),
                Layout::Interactive,
                ui_scale.0,
            );
            let x = (cursor.x - PLOT_MARGIN[0] * ui_scale.0) / rect.width();
            (0.0..=1.0)
                .contains(&x)
                .then(|| (selection.start + x as f64 * selection.span(), 0))
        }
    });
    let content = match target {
        Some((row, band)) => {
            let labels = &config.labels;
            let time = format::milliseconds(dataset.row_time_ms(row));
            let mut parts = vec![fill(&labels.readout_time, &[("time", &time)])];
            if dataset.kind == DataKind::Spectrogram {
                let frequency = format::frequency(dataset.band_frequency(band as f64));
                parts.push(fill(
                    &labels.readout_frequency,
                    &[("frequency", &frequency)],
                ));
            }
            match cell_at(&displayed.grid, row as u64, band) {
                Some(cell) if cell.min == cell.max => {
                    let value = format::amplitude(cell.max);
                    parts.push(fill(&labels.readout_value, &[("value", &value)]));
                }
                Some(cell) => {
                    let (max, min) = (format::amplitude(cell.max), format::amplitude(cell.min));
                    parts.push(fill(&labels.readout_range, &[("max", &max), ("min", &min)]));
                }
                None => parts.push(labels.readout_not_loaded.clone()),
            }
            parts.retain(|part| !part.is_empty());
            parts.join("   |   ")
        }
        None => String::new(),
    };
    for mut text in &mut readouts {
        if text.0 != content {
            text.0.clone_from(&content);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_border_pulses_between_the_normal_colour_and_blue() {
        assert!((busy_pulse(0.0) - 1.0).abs() < 1e-6);
        assert!(busy_pulse(BUSY_PERIOD / 2.0).abs() < 1e-6);
        assert!((busy_pulse(BUSY_PERIOD) - 1.0).abs() < 1e-5);
        for i in 0..100 {
            assert!((0.0..=1.0).contains(&busy_pulse(i as f32 * 0.05)));
        }
    }

    #[test]
    fn cell_lookup() {
        let grid = Grid {
            range: 8..24,
            level: 2,
            first_cell: 2,
            time_cells: 4,
            freq_cells: 2,
            bands_per_cell: 3,
            bands: 5,
            cells: (0..8)
                .map(|i| MinMaxCell {
                    min: i as f32,
                    max: i as f32,
                })
                .collect(),
        };
        // row 13 -> cell 3 -> t = 1; band 4 -> f = 1
        assert_eq!(cell_at(&grid, 13, 4).unwrap().max, 3.0);
        assert_eq!(cell_at(&grid, 4, 0), None);
        assert_eq!(cell_at(&grid, 100, 0), None);
    }
}
