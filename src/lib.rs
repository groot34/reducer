//! Image Compressor CLI.
//!
//! A small library backing the `image_compressor_cli` binary. It exposes the
//! building blocks the binary wires together:
//!
//! * [`cli`] — command-line argument parsing.
//! * [`compressor`] — the compression engine for files and directory trees.
//! * [`report`] — typed, serialisable outcomes and the JSON run report.
//! * [`error`] — the crate-wide error type.
//! * [`utils`] — pure helpers for resizing math and format detection.

pub mod cli;
pub mod compressor;
pub mod error;
pub mod report;
pub mod utils;
