//! Renders a dataset offscreen in the [`Layout::Report`] layout: no window, the camera renders
//! into an image. Used by `glowfish export` and by the PNG and copy buttons of the viewer, so
//! both produce the same picture.

use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::audio::AudioPlugin;
use bevy::ecs::system::SystemParam;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

use crate::{
    Dataset, DisplayedGrid, Layout, Perspective, RenderToImage, Selection, ViewRig,
    VisualizationConfig, VisualizationPlugin,
};

/// Frames and seconds rendered after the data is loaded before capturing: render pipelines
/// compile in the background and are not drawn until they are ready.
const SETTLE_FRAMES: u32 = 10;
const SETTLE_SECS: f32 = 1.0;
/// Give up if loading and rendering take longer than this.
pub const TIMEOUT_SECS: f32 = 300.0;

/// What to render.
#[derive(Clone)]
pub struct Report {
    pub dataset: Dataset,
    /// The time window; `None` shows the whole dataset.
    pub selection: Option<Selection>,
    /// Display settings; the layout is always [`Layout::Report`] and there is no left panel.
    /// `export_size` is the size of the image.
    pub config: VisualizationConfig,
}

#[derive(Debug)]
pub enum ReportError {
    /// Loading and rendering took longer than [`TIMEOUT_SECS`].
    TimedOut,
    /// The renderer stopped without delivering an image.
    NoImage,
    /// The captured image could not be converted or written.
    Save(String),
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut => write!(f, "rendering timed out after {TIMEOUT_SECS} s"),
            Self::NoImage => write!(f, "the renderer did not deliver an image"),
            Self::Save(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ReportError {}

/// The perspective of the current view, so a report shows what the viewer shows.
pub fn report_perspective(rig: &ViewRig) -> Perspective {
    Perspective {
        yaw: rig.yaw,
        pitch: rig.pitch,
        distance: rig.distance,
    }
}

/// Renders `report` and returns the image. Blocks until the data is loaded and drawn; runs its
/// own headless Bevy app, so it can run on any thread, also next to a running viewer.
/// `log` installs Bevy's logger; leave it off when the process already has one.
pub fn render_report(report: Report, log: bool) -> Result<Image, ReportError> {
    let Report {
        dataset,
        selection,
        config,
    } = report;
    let size = config.export_size.max(UVec2::ONE);
    let config = VisualizationConfig {
        layout: Layout::Report,
        view_left: 0.0,
        ..config
    };
    let (sender, receiver) = mpsc::channel();

    let plugins = DefaultPlugins
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
        .disable::<WinitPlugin>()
        .disable::<AudioPlugin>();
    let plugins = if log {
        plugins
    } else {
        plugins.disable::<LogPlugin>()
    };

    let mut app = App::new();
    app.add_plugins(plugins)
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(config)
        // labels keep their size relative to the image (1.0 at 1080 pixels height)
        .insert_resource(UiScale(size.y as f32 / 1080.0))
        .add_plugins(VisualizationPlugin)
        .insert_resource(Capture {
            size,
            dataset: Some(dataset),
            selection,
            image: None,
            frames: 0,
            settled: 0.0,
            elapsed: 0.0,
            requested: false,
            failed: false,
            sender: Some(sender),
        })
        .add_systems(Startup, setup)
        .add_systems(Last, capture);
    let exit = app.run();
    // drop the app (and with it the sender) before waiting, so a missing image cannot block
    drop(app);
    match exit {
        AppExit::Success => receiver.recv().map_err(|_| ReportError::NoImage),
        AppExit::Error(_) => Err(ReportError::TimedOut),
    }
}

/// Writes `image` as PNG without its alpha channel, like Bevy's `save_to_disk`.
pub fn save_png(image: &Image, path: &Path) -> Result<(), ReportError> {
    let image = image
        .clone()
        .try_into_dynamic()
        .map_err(|e| ReportError::Save(format!("cannot convert the image: {e}")))?;
    image
        .to_rgb8()
        .save(path)
        .map_err(|e| ReportError::Save(format!("cannot write {}: {e}", path.display())))
}

/// On a button that renders a report: set while its render runs, so the button can show it is
/// busy and ignores presses until the picture is done.
#[derive(Component, Debug, Clone, Default)]
pub(crate) struct ReportBusy {
    flag: Arc<AtomicBool>,
    /// When the button was first styled as busy, in seconds of real time; set by the HUD so the
    /// pulse of the border starts with the press.
    pub since: Option<f32>,
}

impl ReportBusy {
    pub fn is_busy(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    /// Marks the button busy until the returned guard is dropped; `None` if it already is.
    fn start(&self) -> Option<BusyGuard> {
        (!self.flag.swap(true, Ordering::Relaxed)).then(|| BusyGuard(self.flag.clone()))
    }
}

/// Clears [`ReportBusy`] when dropped, also when the render fails or panics.
struct BusyGuard(Arc<AtomicBool>);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// What the viewer shows, for rendering it as a report from a button.
#[derive(SystemParam)]
pub(crate) struct ViewerReport<'w, 's> {
    dataset: Res<'w, Dataset>,
    selection: Option<Res<'w, Selection>>,
    pub config: Res<'w, VisualizationConfig>,
    rigs: Query<'w, 's, &'static ViewRig>,
}

impl ViewerReport<'_, '_> {
    /// The report of the current view: its time window, settings and camera angle.
    fn report(&self) -> Report {
        let mut config = self.config.clone();
        if let Some(rig) = self.rigs.iter().next() {
            config.perspective = report_perspective(rig);
        }
        Report {
            dataset: self.dataset.clone(),
            selection: self.selection.as_deref().copied(),
            config,
        }
    }

    /// Renders the current view on a worker thread and hands the image to `then`, which returns
    /// a message to log. The viewer keeps running meanwhile; `busy` is set until `then` is done.
    /// Does nothing while `busy` is already set.
    pub fn spawn(
        &self,
        busy: &ReportBusy,
        then: impl FnOnce(Image) -> Result<String, String> + Send + 'static,
    ) {
        let Some(guard) = busy.start() else {
            return;
        };
        let report = self.report();
        let size = report.config.export_size;
        info!("rendering the view at {} x {}", size.x, size.y);
        let spawned = std::thread::Builder::new()
            .name("glowfish report".into())
            .spawn(move || {
                let _guard = guard;
                match render_report(report, false)
                    .map_err(|e| e.to_string())
                    .and_then(then)
                {
                    Ok(message) => info!("{message}"),
                    Err(e) => error!("{e}"),
                }
            });
        if let Err(e) = spawned {
            error!("cannot start rendering: {e}");
        }
    }

    /// File name for the current view: the dataset and the displayed rows.
    pub fn file_name(&self) -> String {
        let range = self
            .selection
            .as_deref()
            .map_or(0..self.dataset.rows(), Selection::rows);
        let stem = self.dataset.name.replace(['.', ' '], "_");
        format!("{stem}_{}-{}.png", range.start, range.end)
    }
}

#[derive(Resource)]
struct Capture {
    size: UVec2,
    dataset: Option<Dataset>,
    selection: Option<Selection>,
    image: Option<Handle<Image>>,
    frames: u32,
    settled: f32,
    elapsed: f32,
    requested: bool,
    failed: bool,
    sender: Option<mpsc::Sender<Image>>,
}

/// Creates the target image, then hands the dataset to the visualization.
fn setup(mut commands: Commands, mut capture: ResMut<Capture>, mut images: ResMut<Assets<Image>>) {
    let mut image = Image::new_target_texture(
        capture.size.x,
        capture.size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    // the screenshot copies from the target
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = images.add(image);
    commands.insert_resource(RenderToImage(image.clone()));
    capture.image = Some(image);
    if let Some(selection) = capture.selection {
        commands.insert_resource(selection);
    }
    if let Some(dataset) = capture.dataset.take() {
        commands.insert_resource(dataset);
    }
}

fn capture(
    mut commands: Commands,
    time: Res<Time>,
    mut capture: ResMut<Capture>,
    displayed: Option<Res<DisplayedGrid>>,
    mut exit: MessageWriter<AppExit>,
) {
    capture.elapsed += time.delta_secs();
    if capture.elapsed > TIMEOUT_SECS && !capture.failed {
        capture.failed = true;
        exit.write(AppExit::error());
        return;
    }
    if capture.requested || !displayed.is_some_and(|d| d.complete) {
        return;
    }
    capture.frames += 1;
    capture.settled += time.delta_secs();
    if capture.frames < SETTLE_FRAMES || capture.settled < SETTLE_SECS {
        return;
    }
    let (Some(image), Some(sender)) = (capture.image.clone(), capture.sender.take()) else {
        return;
    };
    capture.requested = true;
    commands.spawn(Screenshot::image(image)).observe(
        move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            // the receiver only goes away when the caller gave up
            let _ = sender.send(captured.image.clone());
            exit.write(AppExit::Success);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_until_the_guard_is_dropped() {
        let busy = ReportBusy::default();
        assert!(!busy.is_busy());
        let guard = busy.start().expect("idle");
        assert!(busy.is_busy());
        // a second press while busy does not start another render
        assert!(busy.start().is_none());
        // the guard moves to the render thread and clears the flag there, also on panic
        std::thread::spawn(move || {
            let _guard = guard;
            panic!("render failed");
        })
        .join()
        .unwrap_err();
        assert!(!busy.is_busy());
        assert!(busy.start().is_some());
    }

    #[test]
    fn perspective_of_the_current_view() {
        let rig = ViewRig {
            yaw: 0.5,
            pitch: 0.7,
            distance: 12.0,
            ..ViewRig::new(Perspective::default())
        };
        assert_eq!(
            report_perspective(&rig),
            Perspective {
                yaw: 0.5,
                pitch: 0.7,
                distance: 12.0
            }
        );
        // the rig clamps the configured perspective; a report of an unchanged view keeps it
        let initial = Perspective::default();
        assert_eq!(report_perspective(&ViewRig::new(initial)), initial);
    }
}
