use std::path::Path;
use image::{GenericImageView, ImageFormat, imageops::FilterType};
use walkdir::WalkDir;
use indicatif::{ProgressBar, ProgressStyle};
use oxipng::{InFile, OutFile, Options};
use log::{info, warn};
use std::sync::Arc;
use rayon::prelude::*;

use crate::utils;

/// Compress every supported image found under `input_dir`.
///
/// Files are walked recursively, compressed in parallel, and written to
/// `output_dir` using the path of each file relative to `input_dir`.
///
/// # Arguments
///
/// * `input_dir` - Directory to scan
/// * `output_dir` - Directory to write the results to
/// * `quality` - JPEG compression quality (0-100)
/// * `max_dimension` - Longest side allowed after resizing
pub fn process_directory(input_dir: &Path, output_dir: &Path, quality: u8, max_dimension: u32) -> Result<(), Box<dyn std::error::Error>> {
    // Resolve the output directory once so the walk can skip it. When the
    // output folder lives inside the input folder, walking into it would
    // re-compress the tool's own results on every run.
    let output_root = output_dir.canonicalize().ok();

    let entries: Vec<_> = WalkDir::new(input_dir)
        .into_iter()
        .filter_entry(|entry| {
            output_root
                .as_ref()
                .is_none_or(|out| entry.path().canonicalize().map_or(true, |path| path != *out))
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .collect();

    let progress_bar = Arc::new(ProgressBar::new(entries.len() as u64));
    progress_bar.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
        .unwrap()
        .progress_chars("#>-"));

    entries.par_iter().for_each(|entry| {
        let path = entry.path();

        if path.extension().is_some_and(utils::is_supported_format) {
            let relative_path = path.strip_prefix(input_dir).unwrap();
            let output_path = output_dir.join(relative_path);

            if let Some(parent) = output_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }

            match compress_image(path, &output_path, quality, max_dimension) {
                Ok(_) => info!("Compressed: {}", path.display()),
                Err(e) => warn!("Failed to compress {}: {}", path.display(), e),
            }
        }

        progress_bar.inc(1);
    });

    progress_bar.finish_with_message("Compression complete");
    Ok(())
}

/// Compress one image file straight into `output_dir`.
///
/// This is the drag-and-drop path: the caller passes a single file and the
/// result keeps the original file name inside the output directory.
///
/// # Arguments
///
/// * `input_path` - Image file to compress
/// * `output_dir` - Directory to write the result to
/// * `quality` - JPEG compression quality (0-100)
/// * `max_dimension` - Longest side allowed after resizing
pub fn process_file(input_path: &Path, output_dir: &Path, quality: u8, max_dimension: u32) -> Result<(), Box<dyn std::error::Error>> {
    let file_name = input_path
        .file_name()
        .ok_or("Input path has no file name")?;
    let output_path = output_dir.join(file_name);

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    match compress_image(input_path, &output_path, quality, max_dimension) {
        Ok(_) => {
            info!("Compressed: {}", input_path.display());
            println!("Compressed: {} -> {}", input_path.display(), output_path.display());
            Ok(())
        },
        Err(e) => {
            warn!("Failed to compress {}: {}", input_path.display(), e);
            Err(e)
        },
    }
}

/// Compress a single image.
///
/// The image is resized so its longest side fits within `max_dimension`, then
/// written to `output_path` using the format implied by that path's extension.
///
/// # Arguments
///
/// * `input_path` - Image to read
/// * `output_path` - Where to write the compressed image
/// * `quality` - JPEG compression quality (0-100)
/// * `max_dimension` - Longest side allowed after resizing
fn compress_image(input_path: &Path, output_path: &Path, quality: u8, max_dimension: u32) -> Result<(), Box<dyn std::error::Error>> {
    let img = image::open(input_path)?;

    let (width, height) = img.dimensions();
    let (new_width, new_height) = utils::calculate_new_dimensions(width, height, max_dimension);
    let resized = img.resize(new_width, new_height, FilterType::Lanczos3);

    match utils::determine_output_format(output_path) {
        ImageFormat::Jpeg => {
            let mut output_file = std::fs::File::create(output_path)?;
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output_file, quality);
            resized.write_with_encoder(encoder)?;
        },
        ImageFormat::Png => {
            resized.save(output_path)?;

            let input = InFile::Path(output_path.to_path_buf());
            let output = OutFile::from_path(output_path.to_path_buf());

            oxipng::optimize(&input, &output, &Options::default())?;
        },
        other => {
            resized.save_with_format(output_path, other)?;
        },
    }

    Ok(())
}
