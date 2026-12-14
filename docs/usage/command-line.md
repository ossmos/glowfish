# Command line reference

```text
glowfish [OPTIONS] [PATH]                       open a file or folder in the viewer
glowfish export <FILE> -o <PNG> [OPTIONS]       render FILE to a PNG
glowfish config [--default | --init]            show, print or create the configuration
```

`glowfish --help` and `glowfish <command> --help` list the options as well.

## Opening a file or folder

```sh
glowfish [OPTIONS] [PATH]
```

`PATH` is a measurement file or a folder; see [Opening a folder](folders.md). Without it, a file
dialog opens.

| Option | | Configuration key |
| --- | --- | --- |
| `--recursive` | include files in subfolders of a folder (default) | `metadata.recursive` |
| `--no-recursive` | only files directly in the folder | `metadata.recursive` |

## View options

These options work for the viewer and for `export`. They override the
[configuration file](../configuration.md).

| Option | Values | Configuration key |
| --- | --- | --- |
| `--config <FILE>` | configuration file to use instead of the default location | |
| `--mode <MODE>` | `surface`, `cubes` | `view.mode` |
| `--cells <CELLS>` | `max`, `range` | `view.cells` |
| `--colormap <NAME>` | `viridis`, `jet` | `view.colormap` |
| `--max-cells <N>` | most cells drawn | `view.max_cells` |
| `--axes`, `--no-axes` | show or hide the axes; the last one given wins | `view.axes` |
| `--scaling <MODE>` | `linear`, `auto`, `fixed` | `scaling.mode` |
| `--min <VALUE>` | lower value of fixed scaling | `scaling.min` |
| `--max <VALUE>` | upper value of fixed scaling | `scaling.max` |
| `--start <MS>` | start of the time window in ms (default: start of the file) | |
| `--end <MS>` | end of the time window in ms (default: end of the file) | |
| `--yaw <DEGREES>` | camera rotation around the vertical axis | `view.yaw` |
| `--pitch <DEGREES>` | camera elevation | `view.pitch` |
| `--distance <D>` | camera distance | `view.distance` |
| `--threads <N>` | threads that load data, 0 for automatic | `loading.threads` |
| `--cache-mb <MIB>` | memory for loaded data | `loading.cache_mb` |
| `--highlight <SPEC>` | mark a region of a spectrogram; repeat for several, see [Highlights](#highlights) | |
| `--dim` | darken the data outside of the highlights | |

`--min` or `--max` without `--scaling` switch to fixed scaling; fixed scaling needs both.

Times are given in milliseconds from the start of the file, as shown in the viewer's timeline.
A window that reaches past the end of the file ends at the end of the file.

### Highlights

`--highlight` marks a time range, a frequency range, a time × frequency region or an amplitude
range of a spectrogram. `SPEC` is a comma-separated list; at least one range is needed, and a
highlight covers where all its ranges overlap.

| Item | Meaning |
| --- | --- |
| `t=START..END` | time in ms from the start of the file; `s` and `ms` suffixes are allowed |
| `f=LOW..HIGH` | frequency in Hz; `k`, `M`, `kHz`, `MHz` suffixes are allowed |
| `a=MIN..MAX`, `a>MIN` | raw amplitude; the maximum of each cell is tested |
| `style=STYLE` | `tint` (default): mix the colour in; `fill`: draw in the colour; `box`: wireframe box; `outline`: rectangle on the ground |
| `color=COLOR` | a name (`red`, `orange`, `yellow`, `green`, `cyan`, `blue`, `magenta`, `white`, `gray`, `black`) or `#RRGGBB`; default: a colour per highlight |
| `label=TEXT` | shown next to the region and in the legend (no commas) |

Range ends can be left out: `t=120..` is everything from 120 ms on. Every highlight is also marked
on the axes (with `--axes`) and on the timeline. Only the first 8 highlights take part in `tint`,
`fill` and `--dim`. Signal files show no highlights yet. When a folder is opened, the highlights
apply to every file opened from it.

```sh
glowfish export file.000 -o events.png --axes --dim \
    --highlight "t=20000..45000,f=200k..700k,style=box,label=event A" \
    --highlight "a>7000000,color=red"
```

## export

```sh
glowfish export <FILE> -o <PNG> [--size WIDTHxHEIGHT] [VIEW OPTIONS]
```

See [Exporting images](export.md).

## config

```sh
glowfish config            # where the configuration file is and whether it exists
glowfish config --default  # print the default configuration with comments
glowfish config --init     # create the configuration file with the defaults
```

`--init` does not overwrite an existing file.

## Exit status

glowfish exits with status 0 on success and 1 on errors, e.g. a file that cannot be read, an
invalid configuration or an export that could not be written. The reason is printed to the
error output:

```text
error: --start 500000 ms is after the end of the file (120000.3 ms)
```
