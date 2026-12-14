//! Renders a file to a PNG offscreen with [`glowfish_viz::render_report`], the same renderer as
//! the PNG and copy buttons of the viewer.

use std::path::{Path, PathBuf};

use anyhow::bail;
use bevy::math::UVec2;
use glowfish_viz::{Report, render_report, save_png};

use crate::options::{ViewOptions, open_dataset};

pub fn run(
    file: &Path,
    output: PathBuf,
    size: Option<(u32, u32)>,
    options: &ViewOptions,
) -> anyhow::Result<()> {
    if !output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        bail!("the output file must end with .png");
    }
    if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty())
        && !dir.is_dir()
    {
        bail!("the folder {} does not exist", dir.display());
    }
    let config = options.config()?;
    let dataset = open_dataset(file, &config)?;
    let selection = options.selection(&dataset)?;
    options.check_highlights(&dataset);
    let mut visualization = options.visualization(&config)?;
    if let Some((width, height)) = size {
        visualization.export_size = UVec2::new(width, height);
    }
    let report = Report {
        dataset,
        selection,
        config: visualization,
    };
    let image = render_report(report, true)?;
    save_png(&image, &output)?;
    println!("wrote {}", output.display());
    Ok(())
}

/// Parses `WIDTHxHEIGHT`.
pub fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let (w, h) = text
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("expected WIDTHxHEIGHT, got {text:?}"))?;
    let parse = |v: &str| {
        v.trim()
            .parse::<u32>()
            .ok()
            .filter(|&v| (1..=16384).contains(&v))
            .ok_or_else(|| format!("{v:?} is not a size between 1 and 16384"))
    };
    Ok((parse(w)?, parse(h)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1920x1080"), Ok((1920, 1080)));
        assert_eq!(parse_size("640X480"), Ok((640, 480)));
        assert!(parse_size("1920").is_err());
        assert!(parse_size("0x10").is_err());
        assert!(parse_size("axb").is_err());
    }
}
