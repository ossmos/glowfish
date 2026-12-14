# The viewer

```sh
glowfish <FILE> [OPTIONS]
```

opens a measurement file. Without a file, a file dialog opens. All
[command line options](command-line.md) and [settings](../configuration.md) apply.

![The viewer](../images/viewer.png)

The window has three parts:

- the **view** with the data, filling the window,
- **controls** on top of it: the display mode on the top left, the PNG and copy buttons on the top
  right and the colour legend on the right,
- the **timeline** at the bottom, an overview of the whole file with the displayed time window.

The viewer only draws a new picture when something changes, so it does not use the graphics
card while you look at the data.

## Controls

The default controls work like a map: the data moves under a fixed camera.

| Action | Mouse | |
| --- | --- | --- |
| Move along time | ++left-button++ drag | the data follows the cursor |
| Rotate the view | ++right-button++ drag | around the vertical axis and up/down |
| Zoom the camera | wheel | |
| Zoom in time | ++ctrl++ + wheel | around the time under the cursor |

Panning only moves in time; the frequency axis always stays in view. The buttons for panning
and rotating can be swapped or moved to the middle button in the
[configuration](../configuration.md#controls).

Below the controls, the **readout** shows the time, frequency and value under the cursor. A
cell of the view usually stands for many spectra; the readout then shows the maximum and the
minimum of all of them.

## The timeline

The timeline at the bottom shows the whole file. The blue frame marks the time window that is
displayed; start, end and length are written below it.

| Action | Mouse |
| --- | --- |
| Move the time window | ++left-button++ drag |
| Select a new time window | ++right-button++ drag |
| Show the whole file | double click with ++left-button++ |

A left click outside of the frame moves the window there, centred on the click. A right
click without dragging does nothing: a new window is only selected once the mouse has moved a
few pixels.

**Hatched areas** have not been loaded yet. glowfish only reads the parts of a file that you
look at: opening a short time window of a large file is fast, and the timeline fills in as you
move around. Areas that have been loaded once are kept in memory (see
[`loading.cache_mb`](../configuration.md#loading)).

## Surface and cubes

Switch with the buttons on the top left, or start in a mode with `--mode surface` or
`--mode cubes`.

**Surface**
:   A connected surface through all cells. Light on the graphics card, good for overviews.

**Cubes**
:   One column per cell. Shows the cells as they are, with clear edges between them.

With `--cells range` (or `view.cells = "range"`), cubes span from the **minimum** to the
**maximum** of their cell instead of standing on the ground. This shows short gaps as well as
short peaks:

![Cubes from minimum to maximum](../images/cubes-range.png)

## How large files are shown

A file can hold millions of spectra, far more than can be drawn. glowfish combines neighbouring
spectra (and frequency bands) into cells and keeps the **minimum and the maximum** of every
cell. Nothing is averaged away: a single short peak still reaches its full height in an
overview of the whole file.

How many cells are drawn is set by [`view.max_cells`](../configuration.md#view). The default of
65 536 gives 512 cells along time and 128 along frequency.

![A whole 6.6 GB file](../images/surface-overview.png)

When you move or zoom, the data that is already loaded is shown immediately; the rest is loaded
in the background and a yellow bar on top of the timeline shows the progress. A new move
cancels loading that is no longer needed.

## Axes

With `--axes` (or `view.axes = true` in the [configuration](../configuration.md#view)), the
view gets axes with ticks and labels:

- spectrograms: **time** in ms along the front edge and **frequency** along the left edge of
  the data, on the ground,
- signals: **time** in ms below and **amplitude** left of the plot.

![Axes on a spectrogram](../images/axes.png)

The ticks follow the displayed time window, so they update while you pan and zoom. The labels
are always drawn upright and facing you, whatever the angle of the view. `--no-axes` hides the
axes when they are switched on in the configuration. The titles of the axes, like every other
text of the viewer, can be changed or translated in the
[configuration](../configuration.md#labels).

For signals, the value labels of the colour legend are hidden while the axes are shown: the
amplitude axis shows the same range.

## Colours and scaling

The colour and the height both show the amplitude. The legend on the right shows which values
the colours stand for. Which range of values fills the height is set by the
[scaling](../configuration.md#scaling):

- `auto` (default): from the smallest to the largest value that is displayed,
- `linear`: from 0 to the largest value the file can hold,
- `fixed`: a range you choose, e.g. to compare several files.

### Colormaps

The colours come from a colormap, set with `--colormap` or
[`view.colormap`](../configuration.md#view):

- `viridis` (default): dark purple over teal to yellow. Equal steps in value look like equal
  steps in colour, and it stays readable with colour vision deficiencies and in grayscale.
- `jet`: dark blue over cyan, yellow and red to dark red, familiar from MATLAB and many
  measurement tools. Its bright cyan and yellow bands can look like edges that are not in the
  data, so compare values with the legend or the readout.
- `analyzer4d`: blue over red and yellow to white, as in the Analyzer4D 3D view. Most of the
  range runs through red and yellow, and the top tenth is plain white.

The colormap applies to the plot, the legend and the timeline.

## Signals

Time signals are drawn as a flat plot of amplitude over time. Each column of the plot covers the
lowest and highest sample at that time, so peaks remain visible in long recordings.

![A time signal](../images/signal.png)

In a signal plot, the wheel zooms in time around the cursor; ++ctrl++ is not needed.
Panning and the timeline work as for spectrograms.

## Saving a picture

The **PNG** button saves the displayed time window as the same picture
[`glowfish export`](export.md) renders: the plot, the colour legend, the axis labels and a title,
without buttons and timeline. The picture uses the current camera angle, display mode and
colours, and its size is [`export.width` × `export.height`](../configuration.md#export)
(1920 × 1080 by default), whatever the size of the window. It is saved to the current directory
and named after the measurement file and the displayed rows, e.g.
`p000665c0b01_000_3642696-3646792.png`.

The **copy** button next to it, with the clipboard icon, puts the picture on the clipboard
instead, ready to paste into a report, a chat or an image editor. What is copied is set by
[`clipboard.format`](../configuration.md#clipboard); so far the only format is `"png"`, the
same picture the PNG button saves.

The picture is rendered in the background and takes a second or two; the viewer stays usable
meanwhile. Until the picture is saved or copied, the border of the button pulses blue and the
button ignores further presses.
