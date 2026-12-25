use image::ImageFormat;
use std::ffi::OsStr;
use std::path::Path;

/// File extensions this tool knows how to compress, lower-case and without the
/// leading dot.
const SUPPORTED_FORMATS: [&str; 10] = [
    "jpg", "jpeg", "png", "gif", "webp", "tiff", "tga", "bmp", "ico", "hdr",
];

/// Calculate new dimensions for the image while maintaining aspect ratio.
///
/// The longest side is capped at `max_dimension`; images that already fit keep
/// their original dimensions, so an image is never enlarged.
///
/// # Arguments
///
/// * `width` - Current width
/// * `height` - Current height
/// * `max_dimension` - Longest side allowed
///
/// # Returns
///
/// A `(width, height)` pair to resize to.
pub fn calculate_new_dimensions(width: u32, height: u32, max_dimension: u32) -> (u32, u32) {
    if width > height {
        let new_width = width.min(max_dimension);
        let new_height = (height as f32 * (new_width as f32 / width as f32)) as u32;
        (new_width, new_height)
    } else {
        let new_height = height.min(max_dimension);
        let new_width = (width as f32 * (new_height as f32 / height as f32)) as u32;
        (new_width, new_height)
    }
}

/// Determine the output format from the extension of an output path.
///
/// # Arguments
///
/// * `output_path` - Path the image will be written to
///
/// # Returns
///
/// The matching `ImageFormat`, defaulting to JPEG for unknown extensions.
pub fn determine_output_format(output_path: &Path) -> ImageFormat {
    let extension = output_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);

    match extension.as_deref() {
        Some("jpg" | "jpeg") => ImageFormat::Jpeg,
        Some("png") => ImageFormat::Png,
        Some("gif") => ImageFormat::Gif,
        Some("webp") => ImageFormat::WebP,
        Some("tiff") => ImageFormat::Tiff,
        Some("tga") => ImageFormat::Tga,
        Some("bmp") => ImageFormat::Bmp,
        Some("ico") => ImageFormat::Ico,
        Some("hdr") => ImageFormat::Hdr,
        _ => ImageFormat::Jpeg, // Default to JPEG if unknown
    }
}

/// Check whether a file extension belongs to a supported image format.
///
/// # Arguments
///
/// * `extension` - Extension to test, without the leading dot
///
/// # Returns
///
/// `true` when the extension is supported, matched case-insensitively.
pub fn is_supported_format(extension: &OsStr) -> bool {
    extension
        .to_str()
        .map(|ext| SUPPORTED_FORMATS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    #[test]
    fn landscape_is_capped_on_width() {
        assert_eq!(calculate_new_dimensions(4000, 3000, 1280), (1280, 960));
    }

    #[test]
    fn portrait_is_capped_on_height() {
        assert_eq!(calculate_new_dimensions(1080, 3840, 1280), (360, 1280));
    }

    #[test]
    fn square_keeps_aspect_ratio() {
        assert_eq!(calculate_new_dimensions(2000, 2000, 1280), (1280, 1280));
    }

    #[test]
    fn small_images_are_never_enlarged() {
        assert_eq!(calculate_new_dimensions(800, 600, 1280), (800, 600));
        assert_eq!(calculate_new_dimensions(10, 10, 1280), (10, 10));
    }

    #[test]
    fn exactly_max_dimension_is_unchanged() {
        assert_eq!(calculate_new_dimensions(1280, 720, 1280), (1280, 720));
    }

    #[test]
    fn format_detection_covers_every_supported_extension() {
        let cases = [
            ("a.jpg", ImageFormat::Jpeg),
            ("a.jpeg", ImageFormat::Jpeg),
            ("a.png", ImageFormat::Png),
            ("a.gif", ImageFormat::Gif),
            ("a.webp", ImageFormat::WebP),
            ("a.tiff", ImageFormat::Tiff),
            ("a.tga", ImageFormat::Tga),
            ("a.bmp", ImageFormat::Bmp),
            ("a.ico", ImageFormat::Ico),
            ("a.hdr", ImageFormat::Hdr),
        ];

        for (name, expected) in cases {
            assert_eq!(
                determine_output_format(&PathBuf::from(name)),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn format_detection_is_case_insensitive() {
        assert_eq!(
            determine_output_format(&PathBuf::from("photo.PNG")),
            ImageFormat::Png
        );
        assert_eq!(
            determine_output_format(&PathBuf::from("photo.JPG")),
            ImageFormat::Jpeg
        );
    }

    #[test]
    fn unknown_extension_defaults_to_jpeg() {
        assert_eq!(
            determine_output_format(&PathBuf::from("archive.zip")),
            ImageFormat::Jpeg
        );
        assert_eq!(
            determine_output_format(&PathBuf::from("no_extension")),
            ImageFormat::Jpeg
        );
    }

    #[test]
    fn supported_formats_are_recognised_case_insensitively() {
        assert!(is_supported_format(OsStr::new("png")));
        assert!(is_supported_format(OsStr::new("PNG")));
        assert!(is_supported_format(OsStr::new("JpEg")));
        assert!(!is_supported_format(OsStr::new("txt")));
        assert!(!is_supported_format(OsStr::new("")));
    }
}
