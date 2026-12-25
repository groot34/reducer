use clap::Parser;
use std::ops::RangeInclusive;
use std::path::PathBuf;

/// Command-line interface for the image compressor.
#[derive(Debug, Parser)]
#[command(
    name = "image_compressor_cli",
    version,
    about = "Compress images in a folder or a single image"
)]
pub struct Args {
    /// Image file or directory to compress. Handy for drag-and-drop, and takes
    /// precedence over --input when both are given.
    #[arg(value_name = "PATH")]
    pub path: Option<String>,

    /// Input directory or image file
    #[arg(short, long, default_value = ".")]
    pub input: String,

    /// Output directory (defaults to your Desktop)
    #[arg(short, long, value_name = "DIR")]
    pub output: Option<String>,

    /// Compression quality (0-100), used for JPEG
    #[arg(short, long, default_value = "85", value_parser = parse_quality)]
    pub quality: u8,

    /// Maximum image dimension, in pixels
    #[arg(long, default_value = "1280", value_parser = parse_dimension)]
    pub max_dimension: u32,

    /// Number of worker threads (defaults to the number of CPU cores)
    #[arg(long, value_name = "N", value_parser = parse_threads)]
    pub threads: Option<usize>,

    /// Write a JSON summary of the run to this file
    #[arg(long, value_name = "FILE")]
    pub report: Option<String>,
}

/// Parse a number that must fall inside `range`.
///
/// Argument values cross a trust boundary, so they are validated here rather
/// than deep inside the compression engine.
fn parse_in_range<T>(value: &str, range: RangeInclusive<T>) -> Result<T, String>
where
    T: std::str::FromStr + PartialOrd + Copy + std::fmt::Display,
{
    let parsed: T = value
        .parse()
        .map_err(|_| format!("`{value}` is not a valid number"))?;

    if range.contains(&parsed) {
        Ok(parsed)
    } else {
        Err(format!(
            "`{value}` is out of range ({}..={})",
            range.start(),
            range.end()
        ))
    }
}

/// Parse a JPEG quality in the 1-100 range.
fn parse_quality(value: &str) -> Result<u8, String> {
    parse_in_range(value, 1..=100)
}

/// Parse a maximum dimension of at least one pixel.
fn parse_dimension(value: &str) -> Result<u32, String> {
    parse_in_range(value, 1..=u32::MAX)
}

/// Parse a worker thread count of at least one.
fn parse_threads(value: &str) -> Result<usize, String> {
    parse_in_range(value, 1..=usize::MAX)
}

impl Args {
    /// The path to read images from, preferring the positional argument.
    pub fn input_path(&self) -> &str {
        self.path.as_deref().unwrap_or(&self.input)
    }

    /// The directory to write compressed images to, falling back to the
    /// user's Desktop when `--output` is not given.
    pub fn output_dir(&self) -> PathBuf {
        self.output
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(default_output_dir)
    }
}

/// The default output directory: the user's Desktop, or a local folder when the
/// Desktop cannot be resolved.
fn default_output_dir() -> PathBuf {
    dirs::desktop_dir().unwrap_or_else(|| PathBuf::from("compressed_images"))
}

/// Parse the command-line arguments.
///
/// # Returns
///
/// An `Args` struct holding the parsed options.
pub fn parse_args() -> Args {
    Args::parse()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn positional_path_is_used_when_given() {
        let args = Args::parse_from(["imgc", "C:/pics/one.png"]);
        assert_eq!(args.input_path(), "C:/pics/one.png");
    }

    #[test]
    fn falls_back_to_input_flag() {
        let args = Args::parse_from(["imgc", "--input", "C:/folder"]);
        assert_eq!(args.input_path(), "C:/folder");
    }

    #[test]
    fn positional_path_takes_precedence_over_input_flag() {
        let args = Args::parse_from(["imgc", "--input", "C:/folder", "C:/pics/one.png"]);
        assert_eq!(args.input_path(), "C:/pics/one.png");
    }

    #[test]
    fn defaults_are_applied() {
        let args = Args::parse_from(["imgc"]);
        assert_eq!(args.input_path(), ".");
        assert!(
            args.output.is_none(),
            "output should default to the Desktop"
        );
        assert_eq!(args.quality, 85);
        assert_eq!(args.max_dimension, 1280);
        assert!(args.threads.is_none());
        assert!(args.report.is_none());
    }

    #[test]
    fn options_are_parsed() {
        let args = Args::parse_from([
            "imgc",
            "--output",
            "out",
            "--quality",
            "40",
            "--max-dimension",
            "1920",
            "--threads",
            "3",
            "--report",
            "run.json",
        ]);
        assert_eq!(args.output.as_deref(), Some("out"));
        assert_eq!(args.quality, 40);
        assert_eq!(args.max_dimension, 1920);
        assert_eq!(args.threads, Some(3));
        assert_eq!(args.report.as_deref(), Some("run.json"));
    }

    #[test]
    fn output_flag_overrides_the_desktop_default() {
        let args = Args::parse_from(["imgc", "--output", "C:/out"]);
        assert_eq!(args.output_dir(), PathBuf::from("C:/out"));
    }

    #[test]
    fn output_defaults_to_the_desktop() {
        let args = Args::parse_from(["imgc"]);
        let expected = dirs::desktop_dir().unwrap_or_else(|| PathBuf::from("compressed_images"));
        assert_eq!(args.output_dir(), expected);
    }

    #[test]
    fn out_of_range_quality_is_rejected() {
        let err = Args::try_parse_from(["imgc", "--quality", "0"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation);
    }

    #[test]
    fn zero_threads_are_rejected() {
        let err = Args::try_parse_from(["imgc", "--threads", "0"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ValueValidation);
    }
}
