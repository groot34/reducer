use std::path::Path;
use std::sync::Arc;

use image::{GenericImageView, ImageFormat, imageops::FilterType};
use indicatif::{ProgressBar, ProgressStyle};
use log::{info, warn};
use oxipng::{InFile, Options, OutFile};
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::error::{Error, Result};
use crate::report::FileOutcome;
use crate::utils;

/// Compress every supported image found under `input_dir`.
///
/// Files are walked recursively, compressed in parallel, and written to
/// `output_dir` using the path of each file relative to `input_dir`. The
/// directory itself is skipped when it sits inside `input_dir`, so a run never
/// re-compresses its own output. Files whose extension is not a supported
/// image format are left alone and omitted from the returned outcomes.
///
/// # Arguments
///
/// * `input_dir` - Directory to scan
/// * `output_dir` - Directory to write the results to
/// * `quality` - JPEG compression quality (1-100)
/// * `max_dimension` - Longest side allowed after resizing
///
/// # Returns
///
/// One [`FileOutcome`] per image considered, successful or not.
pub fn process_directory(
    input_dir: &Path,
    output_dir: &Path,
    quality: u8,
    max_dimension: u32,
) -> Result<Vec<FileOutcome>> {
    // Resolve the output directory once so the walk can skip it. When the
    // output folder lives inside the input folder, walking into it would
    // re-compress the tool's own results on every run.
    let output_root = output_dir.canonicalize().ok();

    let entries: Vec<_> = WalkDir::new(input_dir)
        .into_iter()
        .filter_entry(|entry| {
            output_root.as_ref().is_none_or(|out| {
                entry
                    .path()
                    .canonicalize()
                    .map_or(true, |path| path != *out)
            })
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| e.path().extension().is_some_and(utils::is_supported_format))
        .collect();

    let progress_bar = Arc::new(ProgressBar::new(entries.len() as u64));
    progress_bar.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )
            .unwrap()
            .progress_chars("#>-"),
    );

    let outcomes: Vec<FileOutcome> = entries
        .par_iter()
        .map(|entry| {
            let outcome =
                compress_entry(entry.path(), input_dir, output_dir, quality, max_dimension);
            progress_bar.inc(1);
            outcome
        })
        .collect();

    progress_bar.finish_with_message("Compression complete");
    Ok(outcomes)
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
/// * `quality` - JPEG compression quality (1-100)
/// * `max_dimension` - Longest side allowed after resizing
///
/// # Errors
///
/// Returns [`Error::UnsupportedFormat`] when the extension is not an image
/// format this tool handles, and any error [`compress_image`] produces.
pub fn process_file(
    input_path: &Path,
    output_dir: &Path,
    quality: u8,
    max_dimension: u32,
) -> Result<FileOutcome> {
    if !input_path
        .extension()
        .is_some_and(utils::is_supported_format)
    {
        return Err(Error::UnsupportedFormat(input_path.to_path_buf()));
    }

    let file_name = input_path
        .file_name()
        .ok_or_else(|| Error::NoFileName(input_path.to_path_buf()))?;
    let output_path = output_dir.join(file_name);

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let input_bytes = file_size(input_path);
    let output_bytes = compress_image(input_path, &output_path, quality, max_dimension)?;

    info!("Compressed: {}", input_path.display());
    println!(
        "Compressed: {} -> {}",
        input_path.display(),
        output_path.display()
    );

    Ok(FileOutcome::compressed(
        input_path.display().to_string(),
        output_path.display().to_string(),
        input_bytes,
        output_bytes,
    ))
}

/// Compress one entry found during a directory walk, never failing outright.
///
/// Errors are recorded in the returned outcome so a single bad image cannot
/// abort the whole run.
fn compress_entry(
    path: &Path,
    input_dir: &Path,
    output_dir: &Path,
    quality: u8,
    max_dimension: u32,
) -> FileOutcome {
    let input_bytes = file_size(path);
    let relative_path = path.strip_prefix(input_dir).unwrap_or(path);
    let output_path = output_dir.join(relative_path);

    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    match compress_image(path, &output_path, quality, max_dimension) {
        Ok(output_bytes) => {
            info!("Compressed: {}", path.display());
            FileOutcome::compressed(
                path.display().to_string(),
                output_path.display().to_string(),
                input_bytes,
                output_bytes,
            )
        }
        Err(e) => {
            warn!("Failed to compress {}: {e}", path.display());
            FileOutcome::failed(path.display().to_string(), input_bytes, e.to_string())
        }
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
/// * `quality` - JPEG compression quality (1-100)
/// * `max_dimension` - Longest side allowed after resizing
///
/// # Returns
///
/// The size of the written file, in bytes.
fn compress_image(
    input_path: &Path,
    output_path: &Path,
    quality: u8,
    max_dimension: u32,
) -> Result<u64> {
    let img = image::open(input_path).map_err(|e| Error::image(input_path, e))?;

    let (width, height) = img.dimensions();
    let (new_width, new_height) = utils::calculate_new_dimensions(width, height, max_dimension);
    let resized = img.resize(new_width, new_height, FilterType::Lanczos3);

    match utils::determine_output_format(output_path) {
        ImageFormat::Jpeg => {
            let mut output_file = std::fs::File::create(output_path)?;
            let encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output_file, quality);
            resized
                .write_with_encoder(encoder)
                .map_err(|e| Error::image(output_path, e))?;
        }
        ImageFormat::Png => {
            resized
                .save(output_path)
                .map_err(|e| Error::image(output_path, e))?;

            let input = InFile::Path(output_path.to_path_buf());
            let output = OutFile::from_path(output_path.to_path_buf());

            oxipng::optimize(&input, &output, &Options::default())
                .map_err(|e| Error::png(output_path, e))?;
        }
        other => {
            resized
                .save_with_format(output_path, other)
                .map_err(|e| Error::image(output_path, e))?;
        }
    }

    Ok(file_size(output_path))
}

/// Size of a file in bytes, or `0` when it cannot be read.
fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |meta| meta.len())
}
