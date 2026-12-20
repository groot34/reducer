use clap::Parser;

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

    /// Output directory path
    #[clap(short, long, default_value = "compressed_images")]
    pub output: String,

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
}

/// Parse the command-line arguments.
///
/// # Returns
///
/// An `Args` struct holding the parsed options.
pub fn parse_args() -> Args {
    Args::parse()
}
