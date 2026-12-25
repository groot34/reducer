//! Typed errors for the compressor.
//!
//! The binary used to bubble up `Box<dyn Error>`, which erases the cause of a
//! failure and makes it impossible to react to specific problems. Every
//! fallible operation now returns [`Error`], so callers can match on the
//! variant and keep the original source error as a [`std::error::Error`] chain.

use std::path::PathBuf;

use thiserror::Error;

/// Everything that can go wrong while validating input or compressing images.
#[derive(Debug, Error)]
pub enum Error {
    /// The path handed to the CLI does not exist.
    #[error("input path does not exist: {}", .0.display())]
    InputNotFound(PathBuf),

    /// A path has no final component, so no output name can be derived.
    #[error("path has no file name: {}", .0.display())]
    NoFileName(PathBuf),

    /// A single file was given but its extension is not a supported format.
    #[error("unsupported image format: {}", .0.display())]
    UnsupportedFormat(PathBuf),

    /// A file could not be read or written.
    #[error("i/o error")]
    Io(#[from] std::io::Error),

    /// Decoding, resizing, or encoding an image failed.
    #[error("image error while processing {}", .path.display())]
    Image {
        /// The file being handled when the error occurred.
        path: PathBuf,
        /// The underlying decoder/encoder error.
        #[source]
        source: image::ImageError,
    },

    /// The lossless PNG optimiser failed.
    #[error("png optimisation failed for {}", .path.display())]
    Png {
        /// The file being optimised when the error occurred.
        path: PathBuf,
        /// The underlying optimiser error.
        #[source]
        source: oxipng::PngError,
    },

    /// The worker thread pool could not be created.
    #[error("failed to configure the thread pool")]
    Threads(#[from] rayon::ThreadPoolBuildError),

    /// The JSON run report could not be serialised or written.
    #[error("failed to write the run report")]
    Report(#[from] serde_json::Error),
}

impl Error {
    /// Attach the offending path to an [`image::ImageError`].
    pub fn image(path: impl Into<PathBuf>, source: image::ImageError) -> Self {
        Self::Image {
            path: path.into(),
            source,
        }
    }

    /// Attach the offending path to an [`oxipng::PngError`].
    pub fn png(path: impl Into<PathBuf>, source: oxipng::PngError) -> Self {
        Self::Png {
            path: path.into(),
            source,
        }
    }
}

/// Convenience alias for results produced by this crate.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error as _;

    #[test]
    fn messages_name_the_offending_path() {
        let err = Error::InputNotFound(PathBuf::from("C:/missing.png"));
        assert!(err.to_string().contains("C:/missing.png"));
    }

    #[test]
    fn io_errors_convert_automatically() {
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
        let err: Error = io.into();
        assert!(matches!(err, Error::Io(_)));
    }

    #[test]
    fn image_errors_keep_their_source() {
        let source =
            image::ImageError::Unsupported(image::error::UnsupportedError::from_format_and_kind(
                image::error::ImageFormatHint::Unknown,
                image::error::UnsupportedErrorKind::Format(image::error::ImageFormatHint::Unknown),
            ));
        let err = Error::image(PathBuf::from("C:/broken.png"), source);
        assert!(err.source().is_some(), "the cause should be preserved");
    }
}
