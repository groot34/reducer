mod cli;
mod compressor;
mod utils;

use std::path::Path;
use log::{info, error};
use env_logger::Env;

/// Entry point for the image compressor CLI.
///
/// Parses the command-line arguments, checks that the input path exists,
/// creates the output directory if needed, and runs the compression pass.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();
    let args = cli::parse_args();

    let input_dir = Path::new(&args.input);
    let output_dir = Path::new(&args.output);

    if !input_dir.exists() {
        error!("Input directory does not exist: {}", input_dir.display());
        return Err("Input directory does not exist".into());
    }

    std::fs::create_dir_all(output_dir)?;

    compressor::process_directory(input_dir, output_dir, args.quality, args.max_dimension)?;

    info!("Compression complete. Compressed images are in: {}", output_dir.display());
    Ok(())
}
