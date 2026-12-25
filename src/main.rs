use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use env_logger::Env;
use log::{error, info};

use image_compressor_cli::cli;
use image_compressor_cli::compressor;
use image_compressor_cli::error::{Error, Result};
use image_compressor_cli::report::RunReport;

/// Entry point for the image compressor CLI.
///
/// Any error is logged and turned into a non-zero exit code, so the binary
/// behaves predictably when called from a script.
fn main() -> ExitCode {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();

    match run() {
        Ok(code) => code,
        Err(e) => {
            error!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Parse the arguments, compress the requested images, and report the result.
///
/// # Returns
///
/// [`ExitCode::SUCCESS`] when every image was handled, and
/// [`ExitCode::FAILURE`] when at least one image failed, so callers can detect
/// partial failures without parsing the log.
fn run() -> Result<ExitCode> {
    let args = cli::parse_args();

    if let Some(threads) = args.threads {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()?;
    }

    let input_path = Path::new(args.input_path());
    let output_dir = args.output_dir();

    if !input_path.exists() {
        error!("Input path does not exist: {}", input_path.display());
        return Err(Error::InputNotFound(input_path.to_path_buf()));
    }

    std::fs::create_dir_all(&output_dir)?;
    let started = Instant::now();

    let outcomes = if input_path.is_file() {
        vec![compressor::process_file(
            input_path,
            &output_dir,
            args.quality,
            args.max_dimension,
        )?]
    } else {
        compressor::process_directory(input_path, &output_dir, args.quality, args.max_dimension)?
    };

    let report = RunReport::new(
        env!("CARGO_PKG_VERSION"),
        input_path.display().to_string(),
        output_dir.display().to_string(),
        args.quality,
        args.max_dimension,
        started.elapsed().as_millis(),
        outcomes,
    );

    if let Some(path) = &args.report {
        report.write_json(Path::new(path))?;
        info!("Wrote report to {path}");
    }

    info!(
        "Compression complete. {} compressed, {} failed ({:.1}% saved). Output: {}",
        report.files_compressed,
        report.files_failed,
        report.saved_percent,
        output_dir.display()
    );

    Ok(if report.has_failures() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
