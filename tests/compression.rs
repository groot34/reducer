//! End-to-end tests for the compression engine.
//!
//! Each test builds a throwaway image in a temporary directory, runs the same
//! entry points the binary uses, and checks the result on disk.

use image::{DynamicImage, GenericImageView, Rgb, RgbImage};
use image_compressor_cli::compressor;
use image_compressor_cli::error::Error;
use image_compressor_cli::report::{RunReport, Status};
use std::fs;
use std::path::Path;
use tempfile::tempdir;

/// Write a deterministic RGB image so the compressor has real pixel data.
fn write_test_image(path: &Path, width: u32, height: u32) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let img = RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8])
    });
    DynamicImage::ImageRgb8(img).save(path).unwrap();
}

/// Decode a file and return its `(width, height)`, panicking if it is invalid.
fn dimensions(path: &Path) -> (u32, u32) {
    image::open(path).unwrap().dimensions()
}

#[test]
fn process_file_writes_a_resized_copy() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("photo.png");
    write_test_image(&input, 800, 600);

    let out = dir.path().join("out");
    compressor::process_file(&input, &out, 85, 256).unwrap();

    let result = out.join("photo.png");
    assert!(result.exists(), "compressed file should exist");
    assert_eq!(dimensions(&result), (256, 192));
}

#[test]
fn process_file_never_enlarges_small_images() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("small.png");
    write_test_image(&input, 120, 90);

    let out = dir.path().join("out");
    compressor::process_file(&input, &out, 85, 1280).unwrap();

    assert_eq!(dimensions(&out.join("small.png")), (120, 90));
}

#[test]
fn process_file_reduces_the_file_size() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("large.png");
    write_test_image(&input, 1200, 900);

    let out = dir.path().join("out");
    compressor::process_file(&input, &out, 80, 300).unwrap();

    let original = fs::metadata(&input).unwrap().len();
    let compressed = fs::metadata(out.join("large.png")).unwrap().len();
    assert!(
        compressed < original,
        "compressed {compressed} bytes should be smaller than {original} bytes"
    );
}

#[test]
fn jpeg_input_uses_the_quality_setting() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("photo.jpg");
    write_test_image(&input, 1000, 500);

    let out = dir.path().join("out");
    compressor::process_file(&input, &out, 70, 400).unwrap();

    let result = out.join("photo.jpg");
    assert!(result.exists());
    assert_eq!(dimensions(&result), (400, 200));
}

#[test]
fn process_directory_mirrors_the_folder_structure() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    let out = dir.path().join("out");

    write_test_image(&src.join("photos/portrait.png"), 500, 300);
    write_test_image(&src.join("graphics/logo.jpg"), 400, 400);

    compressor::process_directory(&src, &out, 80, 100).unwrap();

    let portrait = out.join("photos/portrait.png");
    let logo = out.join("graphics/logo.jpg");

    assert!(portrait.exists(), "nested PNG should be recreated");
    assert!(logo.exists(), "nested JPEG should be recreated");
    assert_eq!(dimensions(&portrait), (100, 60));
    assert_eq!(dimensions(&logo), (100, 100));
}

#[test]
fn process_directory_skips_unsupported_files() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    let out = dir.path().join("out");

    write_test_image(&src.join("real.png"), 300, 200);
    fs::write(src.join("notes.txt"), b"not an image").unwrap();

    compressor::process_directory(&src, &out, 80, 1280).unwrap();

    assert!(out.join("real.png").exists());
    assert!(
        !out.join("notes.txt").exists(),
        "non-image files must not be copied to the output"
    );
}

#[test]
fn process_directory_skips_a_nested_output_folder() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    fs::create_dir_all(&src).unwrap();
    write_test_image(&src.join("photo.png"), 400, 300);

    // The output folder sits inside the input folder, which used to make the
    // walker descend into its own results and re-compress them on every run.
    let out = src.join("compressed_images");
    fs::create_dir_all(&out).unwrap();

    compressor::process_directory(&src, &out, 80, 100).unwrap();
    compressor::process_directory(&src, &out, 80, 100).unwrap();

    assert!(
        out.join("photo.png").exists(),
        "the image should be compressed"
    );
    let produced = fs::read_dir(&out).unwrap().count();
    assert_eq!(
        produced, 1,
        "output must hold only the compressed image, not a copy of itself"
    );
}

#[test]
fn empty_directory_succeeds_without_output() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    fs::create_dir_all(&src).unwrap();
    let out = dir.path().join("out");

    compressor::process_directory(&src, &out, 80, 1280).unwrap();

    let produced = fs::read_dir(&out).map(|d| d.count()).unwrap_or(0);
    assert_eq!(produced, 0, "nothing should be written for an empty input");
}

#[test]
fn process_directory_reports_one_outcome_per_image() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    let out = dir.path().join("out");

    write_test_image(&src.join("flat.png"), 300, 200);
    write_test_image(&src.join("nested/deep.jpg"), 300, 200);
    fs::write(src.join("notes.txt"), b"not an image").unwrap();

    let outcomes = compressor::process_directory(&src, &out, 80, 1280).unwrap();

    assert_eq!(outcomes.len(), 2, "only images should produce outcomes");
    assert!(outcomes.iter().all(|o| o.status == Status::Ok));
    assert!(outcomes.iter().all(|o| o.output_bytes.is_some()));
}

#[test]
fn process_file_rejects_an_unsupported_extension() {
    let dir = tempdir().unwrap();
    let input = dir.path().join("notes.txt");
    fs::write(&input, b"not an image").unwrap();

    let err = compressor::process_file(&input, &dir.path().join("out"), 80, 1280).unwrap_err();

    assert!(matches!(err, Error::UnsupportedFormat(_)));
}

#[test]
fn a_corrupt_image_is_reported_as_a_failure() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    fs::create_dir_all(&src).unwrap();

    // The extension is supported, so the file is attempted and must be
    // reported as a failure rather than silently skipped.
    fs::write(src.join("broken.png"), b"definitely not a png").unwrap();
    write_test_image(&src.join("good.png"), 200, 100);

    let outcomes = compressor::process_directory(&src, &dir.path().join("out"), 80, 1280).unwrap();

    let failed = outcomes
        .iter()
        .filter(|o| o.status == Status::Failed)
        .count();
    let ok = outcomes.iter().filter(|o| o.status == Status::Ok).count();
    assert_eq!(failed, 1, "the corrupt file should fail");
    assert_eq!(ok, 1, "the valid file should still be compressed");
    assert!(outcomes.iter().any(|o| o.error.is_some()));
}

#[test]
fn the_run_report_written_to_disk_is_valid_json() {
    let dir = tempdir().unwrap();
    let src = dir.path().join("in");
    write_test_image(&src.join("photo.png"), 800, 600);
    let out = dir.path().join("out");

    let outcomes = compressor::process_directory(&src, &out, 80, 200).unwrap();
    let report = RunReport::new("0.1.0", "in", "out", 80, 200, 7, outcomes);

    let report_path = dir.path().join("report.json");
    report.write_json(&report_path).unwrap();

    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_path).unwrap()).unwrap();

    assert_eq!(json["files_total"], 1);
    assert_eq!(json["files_compressed"], 1);
    assert_eq!(json["quality"], 80);
    assert!(json["saved_percent"].as_f64().unwrap() > 0.0);
    assert_eq!(json["files"][0]["status"], "ok");
}
