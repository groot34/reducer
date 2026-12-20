use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[clap(version = "1.0", author = "Your Name", about = "Compresses images in a folder")]
pub struct Args {
    /// Image file or directory to compress. Handy for drag-and-drop, and takes
    /// precedence over --input when both are given.
    #[clap(value_name = "PATH")]
    pub path: Option<String>,

    /// Input directory or image file
    #[clap(short, long, default_value = ".")]
    pub input: String,

    /// Output directory (defaults to your Desktop)
    #[clap(short, long)]
    pub output: Option<String>,

    /// Compression quality (0-100)
    #[clap(short, long, default_value = "85")]
    pub quality: u8,

    /// Maximum image dimension
    #[clap(long, default_value = "1280")]
    pub max_dimension: u32,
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
        assert!(args.output.is_none(), "output should default to the Desktop");
        assert_eq!(args.quality, 85);
        assert_eq!(args.max_dimension, 1280);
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
        ]);
        assert_eq!(args.output.as_deref(), Some("out"));
        assert_eq!(args.quality, 40);
        assert_eq!(args.max_dimension, 1920);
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
}
