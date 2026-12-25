# Image Compressor CLI

A command-line tool for compressing and resizing images. Point it at a folder and it walks every subfolder, writes compressed copies into an output folder, and preserves the original directory structure — or point it at a single image, which is handy for drag-and-drop.

## Features

- Compresses a whole folder tree, or just one image file
- Drag-and-drop friendly: pass a file path as the first argument
- Recurses through nested folders; the output mirrors the input layout
- Processes several images at a time across CPU cores
- Caps the longest side of each image at a configurable maximum
- Re-encodes JPEG at a configurable quality
- Optimizes PNG losslessly with oxipng
- Progress bar with elapsed time and ETA
- Configurable worker-thread count for reproducible, capped-parallelism runs
- Machine-readable JSON run report (`--report`) with per-file outcomes and aggregate savings
- Exit code reflects the run: `0` when every image compressed, `1` on any failure
- Supported formats: JPEG, PNG, GIF, WebP, TIFF, TGA, BMP, ICO, HDR

## Requirements

- Rust 1.88 or newer (edition 2024) — install from <https://rustup.rs>

## Build

```
git clone https://github.com/groot34/reducer.git
cd reducer
cargo build --release
```

The executable is written to `target/release/image_compressor_cli` (`.exe` on Windows).

> **Note for Windows GNU builds.** The committed `.cargo/config.toml` pins the
> linker to the one bundled with the Rust toolchain, to work around a quirk of
> the machine this was built on. `Cargo.toml` also lowers the optimization level
> of the `libdeflate-sys` C dependency, because the MinGW-w64 8.1.0 assembler
> rejects the `.seh_savexmm` directives GCC emits at `-O3` (breaking `--release`).
> Both are machine-specific workarounds — if your toolchain lives elsewhere, edit
> or delete the `.cargo/config.toml` path and the profile override, and build with
> a MinGW-w64 / MSVC toolchain instead.

## Usage

```
image_compressor_cli [OPTIONS] [PATH]
```

### Options

| Option | Default | Description |
| --- | --- | --- |
| `[PATH]` | *(none)* | Image file **or** folder to compress. Handy for drag-and-drop; takes precedence over `--input` |
| `-i`, `--input <PATH>` | `.` | Folder (or image file) to scan, including all subfolders |
| `-o`, `--output <PATH>` | your Desktop | Folder to write results to; created if missing |
| `-q`, `--quality <0-100>` | `85` | JPEG quality. No effect on other formats |
| `--max-dimension <PIXELS>` | `1280` | Maximum length of the longest side |
| `--threads <N>` | number of CPU cores | Worker threads used for compression |
| `--report <FILE>` | *(none)* | Write a JSON summary of the run to this file |
| `-h`, `--help` | | Print help |
| `-V`, `--version` | | Print version |

### Examples

Compress a folder, overriding both the quality and the size cap:

```powershell
.\target\release\image_compressor_cli.exe --input "C:\Users\me\Pictures" --output "C:\Users\me\Pictures-compressed" --quality 80 --max-dimension 1920
```

Every supported image under `Pictures`, nested folders included, is written to `Pictures-compressed` with the same subfolder layout.

Compress a single image. Just drag the file from Explorer onto the terminal window — Windows fills in the quoted path for you:

```powershell
.\target\release\image_compressor_cli.exe "C:\Users\me\Pictures\holiday.jpg"
```

The result keeps the original file name and lands on your Desktop. Pass `--output` to send it elsewhere.

With no options at all, the current folder is compressed onto your Desktop:

```
image_compressor_cli
```

Cap the run to four threads and write a JSON report for the build pipeline to read:

```powershell
.\target\release\image_compressor_cli.exe --input "C:\Users\me\Pictures" --threads 4 --report report.json
```

`report.json` records every file and the totals:

```json
{
  "version": "0.1.0",
  "input": "C:\\Users\\me\\Pictures",
  "output": "C:\\Users\\me\\Desktop",
  "quality": 85,
  "max_dimension": 1280,
  "elapsed_ms": 2960,
  "files_total": 14,
  "files_compressed": 14,
  "files_failed": 0,
  "bytes_in": 12718342,
  "bytes_out": 1163943,
  "saved_percent": 90.85,
  "files": [
    {
      "input": "C:\\Users\\me\\Pictures\\holiday.jpg",
      "output": "C:\\Users\\me\\Desktop\\holiday.jpg",
      "input_bytes": 2048576,
      "output_bytes": 193120,
      "status": "ok",
      "error": null
    }
  ]
}
```

## Testing

```
cargo test
```

The suite has **37 tests**:

- **Unit tests** (25) cover the resize math (landscape, portrait, square, never-enlarge), format detection for all 10 extensions, CLI argument parsing / precedence / validation, the typed error type, and the run-report aggregation and JSON shape.
- **Integration tests** (12, in `tests/compression.rs`) build real images in a temp directory and exercise both entry points end to end — single-file compression, folder-tree mirroring, size reduction, the JPEG quality path, skipping non-image files, skipping a nested output folder, empty-folder handling, one outcome per image, rejecting unsupported extensions, reporting a corrupt image as a failure, and validating the JSON report on disk.

A GitHub Actions workflow (`.github/workflows/ci.yml`) runs `cargo fmt --check`, `cargo clippy --all-targets --all-features`, `cargo test --all`, and a release build on every push, with warnings treated as errors.

## How it works

1. The input path is checked: if it is a file, that one image is compressed; if it is a folder, it is walked recursively and files with a supported image extension are collected.
2. A folder's collected files are compressed concurrently by a pool of worker threads.
3. Each result is written to `--output` — plus that file's path relative to the input, when the input is a folder.
4. Images are resized with Lanczos3 so that the longest side is at most `--max-dimension`. Images already within the limit keep their dimensions.
5. Format-specific handling:
   - **JPEG** — re-encoded at `--quality`.
   - **PNG** — written out, then optimized losslessly by oxipng.
   - **Everything else** — resized and saved in its original format.
6. A file that fails to compress is recorded as a failed outcome; the rest of the run continues.
7. When every file has been handled, the aggregate report is optionally written to `--report`, and the process exits `0` if nothing failed or `1` otherwise.

## Error handling

Failures are modelled with a single crate-wide `Error` enum (`src/error.rs`), built on `thiserror`. Each variant names the offending path and keeps its underlying cause, so an error printed with `{e}` also reports the source chain. This keeps the compression engine free of `unwrap` on fallible I/O and gives the binary one place to decide the exit code.

## Limitations

- A single-file run writes the result into the top level of `--output`; the original folder layout is not recreated (a folder input does recreate it).
- `--quality` applies to JPEG only. Other formats are not quality-tuned, merely resized — with the exception of PNG, which additionally gets lossless optimization.
- Animated GIF and WebP files produce a still image (first frame).
- Images are never enlarged.

## License

MIT — see [LICENSE](LICENSE).

## Acknowledgments

Built with the [`image`](https://github.com/image-rs/image), [`walkdir`](https://github.com/BurntSushi/walkdir), [`rayon`](https://github.com/rayon-rs/rayon), [`oxipng`](https://github.com/shssoichiro/oxipng), [`indicatif`](https://github.com/console-rs/indicatif), [`clap`](https://github.com/clap-rs/clap), [`thiserror`](https://github.com/dtolnay/thiserror), [`serde`](https://github.com/serde-rs/serde) and [`serde_json`](https://github.com/serde-rs/json) crates.
