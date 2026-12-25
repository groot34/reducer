//! Machine-readable run reports.
//!
//! Every run can emit a JSON summary describing exactly what happened: the
//! settings used, the wall-clock duration, the aggregate byte savings, and a
//! per-file breakdown. That makes the tool scriptable — a CI job or a batch
//! pipeline can parse the report instead of scraping human-readable log lines.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use serde::Serialize;

use crate::error::Result;

/// What happened to a single image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Compressed and written to the output directory.
    Ok,
    /// Processing failed; [`FileOutcome::error`] explains why.
    Failed,
}

/// The result of processing one image.
#[derive(Debug, Clone, Serialize)]
pub struct FileOutcome {
    /// Path that was read.
    pub input: String,
    /// Path that was written, when one was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Size of the input file, in bytes.
    pub input_bytes: u64,
    /// Size of the written file, in bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_bytes: Option<u64>,
    /// Outcome of this file.
    pub status: Status,
    /// Failure message, present only when `status` is [`Status::Failed`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl FileOutcome {
    /// A file that was compressed successfully.
    pub fn compressed(
        input: impl Into<String>,
        output: impl Into<String>,
        input_bytes: u64,
        output_bytes: u64,
    ) -> Self {
        Self {
            input: input.into(),
            output: Some(output.into()),
            input_bytes,
            output_bytes: Some(output_bytes),
            status: Status::Ok,
            error: None,
        }
    }

    /// A file that could not be compressed.
    pub fn failed(input: impl Into<String>, input_bytes: u64, error: impl Into<String>) -> Self {
        Self {
            input: input.into(),
            output: None,
            input_bytes,
            output_bytes: None,
            status: Status::Failed,
            error: Some(error.into()),
        }
    }
}

/// A machine-readable summary of one run.
///
/// Build it with [`RunReport::new`], which fills in the aggregate fields from
/// the per-file outcomes.
#[derive(Debug, Clone, Serialize)]
pub struct RunReport {
    /// Version of the tool that produced the report.
    pub version: String,
    /// Input path that was scanned.
    pub input: String,
    /// Output directory that was written to.
    pub output: String,
    /// JPEG quality used for this run.
    pub quality: u8,
    /// Longest side allowed after resizing.
    pub max_dimension: u32,
    /// Wall-clock duration of the run, in milliseconds.
    pub elapsed_ms: u128,
    /// Number of images considered (unsupported files are not counted).
    pub files_total: usize,
    /// Number of images compressed successfully.
    pub files_compressed: usize,
    /// Number of images that failed.
    pub files_failed: usize,
    /// Total bytes read from successfully compressed images.
    pub bytes_in: u64,
    /// Total bytes written for successfully compressed images.
    pub bytes_out: u64,
    /// Percentage of bytes saved across successfully compressed images.
    pub saved_percent: f64,
    /// Per-image detail.
    pub files: Vec<FileOutcome>,
}

impl RunReport {
    /// Build a report for a finished run and fill in the aggregate fields.
    pub fn new(
        version: impl Into<String>,
        input: impl Into<String>,
        output: impl Into<String>,
        quality: u8,
        max_dimension: u32,
        elapsed_ms: u128,
        files: Vec<FileOutcome>,
    ) -> Self {
        let mut report = Self {
            version: version.into(),
            input: input.into(),
            output: output.into(),
            quality,
            max_dimension,
            elapsed_ms,
            files_total: 0,
            files_compressed: 0,
            files_failed: 0,
            bytes_in: 0,
            bytes_out: 0,
            saved_percent: 0.0,
            files,
        };
        report.summarise();
        report
    }

    /// Recompute the totals from [`RunReport::files`].
    fn summarise(&mut self) {
        let succeeded: Vec<&FileOutcome> = self
            .files
            .iter()
            .filter(|f| f.status == Status::Ok)
            .collect();

        self.files_total = self.files.len();
        self.files_compressed = succeeded.len();
        self.files_failed = self.files.len() - self.files_compressed;

        self.bytes_in = succeeded.iter().map(|f| f.input_bytes).sum();
        self.bytes_out = succeeded.iter().map(|f| f.output_bytes.unwrap_or(0)).sum();

        self.saved_percent = if self.bytes_in == 0 {
            0.0
        } else {
            (1.0 - self.bytes_out as f64 / self.bytes_in as f64) * 100.0
        };
    }

    /// Whether any image failed, so the caller can pick a non-zero exit code.
    pub fn has_failures(&self) -> bool {
        self.files_failed > 0
    }

    /// Write the report to `path` as pretty-printed JSON.
    pub fn write_json(&self, path: &Path) -> Result<()> {
        let mut writer = BufWriter::new(File::create(path)?);
        serde_json::to_writer_pretty(&mut writer, self)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(input_bytes: u64, output_bytes: u64) -> FileOutcome {
        FileOutcome::compressed("in.png", "out.png", input_bytes, output_bytes)
    }

    #[test]
    fn aggregates_are_computed_from_the_files() {
        let report = RunReport::new(
            "0.1.0",
            "in",
            "out",
            85,
            1280,
            12,
            vec![
                outcome(1000, 250),
                outcome(1000, 750),
                FileOutcome::failed("broken.png", 10, "decode failed"),
            ],
        );

        assert_eq!(report.files_total, 3);
        assert_eq!(report.files_compressed, 2);
        assert_eq!(report.files_failed, 1);
        assert_eq!(report.bytes_in, 2000);
        assert_eq!(report.bytes_out, 1000);
        assert!((report.saved_percent - 50.0).abs() < f64::EPSILON);
        assert!(report.has_failures());
    }

    #[test]
    fn saved_percent_is_zero_when_nothing_was_read() {
        let report = RunReport::new("0.1.0", "in", "out", 85, 1280, 0, Vec::new());
        assert_eq!(report.files_total, 0);
        assert_eq!(report.saved_percent, 0.0);
        assert!(!report.has_failures());
    }

    #[test]
    fn reports_serialise_to_json_with_the_expected_shape() {
        let report = RunReport::new("0.1.0", "in", "out", 70, 640, 5, vec![outcome(400, 100)]);
        let json = serde_json::to_value(&report).unwrap();

        assert_eq!(json["version"], "0.1.0");
        assert_eq!(json["saved_percent"], 75.0);
        assert_eq!(json["files"][0]["status"], "ok");
        assert_eq!(json["files"][0]["output_bytes"], 100);
    }

    #[test]
    fn failed_files_serialise_with_a_reason() {
        let outcome = FileOutcome::failed("broken.png", 3, "decode failed");
        let json = serde_json::to_value(&outcome).unwrap();
        assert_eq!(json["status"], "failed");
        assert_eq!(json["error"], "decode failed");
        assert!(json.get("output").is_none(), "no output path on failure");
    }
}
