use env_logger::Env;
use log::{error, info};
use std::path::Path;

use image_compressor_cli::{cli, compressor};

/// Entry point for the image compressor CLI.
///
/// Parses the command-line arguments, checks that the input path exists,
/// creates the output directory if needed, and compresses either a single
/// image file or a whole directory tree.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();
    let args = cli::parse_args();

    let input_path = Path::new(args.input_path());
    let output_dir = args.output_dir();

    if !input_path.exists() {
        error!("Input path does not exist: {}", input_path.display());
        return Err("Input path does not exist".into());
    }

    std::fs::create_dir_all(&output_dir)?;

    if input_path.is_file() {
        compressor::process_file(input_path, &output_dir, args.quality, args.max_dimension)?;
    } else {
        compressor::process_directory(input_path, &output_dir, args.quality, args.max_dimension)?;
    }

    info!(
        "Compression complete. Compressed images are in: {}",
        output_dir.display()
    );
    Ok(())
}
