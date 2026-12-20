//! Image Compressor CLI.
//!
//! A small library backing the `image_compressor_cli` binary. It exposes the
//! three building blocks the binary wires together:
//!
//! * [`cli`] — command-line argument parsing.
//! * [`compressor`] — the compression engine for files and directory trees.
//! * [`utils`] — pure helpers for resizing math and format detection.

pub mod cli;
pub mod compressor;
pub mod utils;
