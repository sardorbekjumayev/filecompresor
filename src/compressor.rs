use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Supported gzip compression levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompressionLevel {
    Fast,
    #[default]
    Default,
    Best,
}

impl CompressionLevel {
    pub const ALL: [Self; 3] = [Self::Fast, Self::Default, Self::Best];

    /// Converts to the underlying `flate2::Compression` setting.
    pub fn to_flate2(self) -> Compression {
        match self {
            Self::Fast => Compression::fast(),
            Self::Default => Compression::default(),
            Self::Best => Compression::best(),
        }
    }
}

impl fmt::Display for CompressionLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fast => write!(f, "Fast"),
            Self::Default => write!(f, "Balanced"),
            Self::Best => write!(f, "Best"),
        }
    }
}

/// User-selectable operation mode for dropped or entered files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OperationMode {
    #[default]
    Auto,
    Compress,
    Decompress,
}

impl OperationMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Compress, Self::Decompress];
}

impl fmt::Display for OperationMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auto => write!(f, "Auto"),
            Self::Compress => write!(f, "Compress (.gz)"),
            Self::Decompress => write!(f, "Decompress (.gz)"),
        }
    }
}

/// Concrete operation performed on a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Compressed,
    Decompressed,
}

/// Metadata and byte statistics for a completed file operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    pub input_path: PathBuf,
    pub output_path: PathBuf,
    pub action: ActionKind,
    pub input_bytes: u64,
    pub output_bytes: u64,
}

impl ProcessResult {
    /// Returns a concise human-readable summary of size changes.
    pub fn summary(&self) -> String {
        let action_label = match self.action {
            ActionKind::Compressed => "Compressed",
            ActionKind::Decompressed => "Decompressed",
        };
        let ratio_note = size_change_description(self.input_bytes, self.output_bytes);
        let file_name = self
            .output_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("output");

        format!(
            "{action_label} -> {file_name} ({} -> {}, {ratio_note})",
            format_bytes(self.input_bytes),
            format_bytes(self.output_bytes)
        )
    }
}

/// Normalizes a user-typed file path by trimming whitespace and matching quotes.
pub fn normalize_path_input(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let unquoted = if (trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2)
        || (trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2)
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    PathBuf::from(unquoted)
}

/// Formats a byte count into a readable binary-unit string.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit_idx = 0;

    while value >= 1024.0 && unit_idx < UNITS.len() - 1 {
        value /= 1024.0;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", UNITS[unit_idx])
    }
}

fn size_change_description(input_bytes: u64, output_bytes: u64) -> String {
    if input_bytes == 0 {
        return "empty file".to_string();
    }

    if output_bytes <= input_bytes {
        let saved_pct = ((input_bytes - output_bytes) as f64 / input_bytes as f64) * 100.0;
        format!("{saved_pct:.1}% smaller")
    } else {
        let larger_pct = ((output_bytes - input_bytes) as f64 / input_bytes as f64) * 100.0;
        format!("{larger_pct:.1}% larger")
    }
}

fn has_gz_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"))
}

fn resolve_action(path: &Path, mode: OperationMode) -> Result<ActionKind, String> {
    let meta = fs::metadata(path)
        .map_err(|err| format!("Cannot access '{}': {err}", path.display()))?;

    if meta.is_dir() {
        return Err(format!(
            "'{}' is a folder. Please select or drop a file.",
            path.display()
        ));
    }

    if !meta.is_file() {
        return Err(format!(
            "'{}' is not a regular file.",
            path.display()
        ));
    }

    Ok(match mode {
        OperationMode::Auto => {
            if has_gz_extension(path) {
                ActionKind::Decompressed
            } else {
                ActionKind::Compressed
            }
        }
        OperationMode::Compress => ActionKind::Compressed,
        OperationMode::Decompress => ActionKind::Decompressed,
    })
}

fn desired_output_path(input: &Path, action: ActionKind) -> PathBuf {
    match action {
        ActionKind::Compressed => {
            let mut os = OsString::from(input.as_os_str());
            os.push(".gz");
            PathBuf::from(os)
        }
        ActionKind::Decompressed => {
            if has_gz_extension(input)
                && let Some(stem) = input.file_stem()
                && !stem.is_empty()
            {
                return input.with_file_name(stem);
            }

            let mut os = OsString::from(input.as_os_str());
            os.push(".decompressed");
            PathBuf::from(os)
        }
    }
}

/// Returns a non-colliding path by appending ` (N)` before the extension if needed.
pub fn unique_output_path(desired: &Path) -> PathBuf {
    if !desired.exists() {
        return desired.to_path_buf();
    }

    let parent = desired.parent().unwrap_or_else(|| Path::new(""));
    let stem = desired
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = desired.extension().and_then(|e| e.to_str());

    for index in 1u64.. {
        let candidate_name = match ext {
            Some(ext) if !ext.is_empty() => format!("{stem} ({index}).{ext}"),
            _ => format!("{stem} ({index})"),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }

    desired.to_path_buf()
}

/// Compresses or decompresses a single file using streaming buffered gzip I/O.
pub fn process_file(
    input_path: &Path,
    mode: OperationMode,
    level: CompressionLevel,
) -> Result<ProcessResult, String> {
    let action = resolve_action(input_path, mode)?;
    let input_bytes = fs::metadata(input_path)
        .map_err(|err| format!("Failed to read metadata for '{}': {err}", input_path.display()))?
        .len();

    let desired = desired_output_path(input_path, action);
    let output_path = unique_output_path(&desired);

    let io_result = match action {
        ActionKind::Compressed => compress_stream(input_path, &output_path, level),
        ActionKind::Decompressed => decompress_stream(input_path, &output_path),
    };

    if let Err(err) = io_result {
        // Remove partial output so failed runs do not leave corrupt files behind.
        let _ = fs::remove_file(&output_path);
        return Err(err);
    }

    let output_bytes = fs::metadata(&output_path)
        .map_err(|err| format!("Failed to read output size for '{}': {err}", output_path.display()))?
        .len();

    Ok(ProcessResult {
        input_path: input_path.to_path_buf(),
        output_path,
        action,
        input_bytes,
        output_bytes,
    })
}

fn compress_stream(input: &Path, output: &Path, level: CompressionLevel) -> Result<(), String> {
    let input_file =
        File::open(input).map_err(|err| format!("Could not open '{}': {err}", input.display()))?;
    let output_file = File::create(output)
        .map_err(|err| format!("Could not create '{}': {err}", output.display()))?;

    let mut reader = BufReader::new(input_file);
    let writer = BufWriter::new(output_file);
    let mut encoder = GzEncoder::new(writer, level.to_flate2());

    io::copy(&mut reader, &mut encoder)
        .map_err(|err| format!("Compression failed for '{}': {err}", input.display()))?;

    let mut writer = encoder
        .finish()
        .map_err(|err| format!("Failed to finalize gzip stream: {err}"))?;
    writer
        .flush()
        .map_err(|err| format!("Failed to flush compressed file: {err}"))?;

    Ok(())
}

fn decompress_stream(input: &Path, output: &Path) -> Result<(), String> {
    let input_file =
        File::open(input).map_err(|err| format!("Could not open '{}': {err}", input.display()))?;
    let output_file = File::create(output)
        .map_err(|err| format!("Could not create '{}': {err}", output.display()))?;

    let reader = BufReader::new(input_file);
    let mut decoder = GzDecoder::new(reader);
    let mut writer = BufWriter::new(output_file);

    io::copy(&mut decoder, &mut writer)
        .map_err(|err| format!("Decompression failed (is '{}' a valid .gz file?): {err}", input.display()))?;

    writer
        .flush()
        .map_err(|err| format!("Failed to flush decompressed file: {err}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("filecompresor_{name}_{nanos}"));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn round_trip_compress_and_decompress_auto() {
        let dir = temp_dir("roundtrip");
        let original_path = dir.join("sample.txt");
        let payload = b"Hello Rust! ".repeat(500);
        fs::write(&original_path, &payload).expect("write sample");

        let compressed = process_file(&original_path, OperationMode::Auto, CompressionLevel::Best)
            .expect("compress succeeds");
        assert_eq!(compressed.action, ActionKind::Compressed);
        assert_eq!(compressed.output_path, dir.join("sample.txt.gz"));
        assert!(compressed.output_bytes < compressed.input_bytes);

        // Remove original so decompression restores exact filename without collision suffix.
        fs::remove_file(&original_path).expect("remove original");

        let decompressed = process_file(
            &compressed.output_path,
            OperationMode::Auto,
            CompressionLevel::Default,
        )
        .expect("decompress succeeds");
        assert_eq!(decompressed.action, ActionKind::Decompressed);
        assert_eq!(decompressed.output_path, original_path);
        assert_eq!(
            fs::read(&decompressed.output_path).expect("read restored"),
            payload
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unique_output_avoids_overwrite() {
        let dir = temp_dir("unique");
        let input = dir.join("data.log");
        fs::write(&input, b"log line 1\nlog line 2\n").expect("write input");

        let first = process_file(&input, OperationMode::Compress, CompressionLevel::Fast)
            .expect("first compress");
        let second = process_file(&input, OperationMode::Compress, CompressionLevel::Fast)
            .expect("second compress");

        assert_eq!(first.output_path, dir.join("data.log.gz"));
        assert_eq!(second.output_path, dir.join("data.log (1).gz"));
        assert!(first.output_path.exists());
        assert!(second.output_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_directory_and_missing_file() {
        let dir = temp_dir("errors");
        let dir_err = process_file(&dir, OperationMode::Auto, CompressionLevel::Default)
            .expect_err("directory should fail");
        assert!(dir_err.contains("folder"));

        let missing = dir.join("does_not_exist.bin");
        let missing_err = process_file(&missing, OperationMode::Auto, CompressionLevel::Default)
            .expect_err("missing file should fail");
        assert!(missing_err.contains("Cannot access"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_gzip_cleans_up_partial_output() {
        let dir = temp_dir("corrupt_gz");
        let bad_gz = dir.join("broken.txt.gz");
        fs::write(&bad_gz, b"not actually gzip data").expect("write bad gz");

        let err = process_file(&bad_gz, OperationMode::Decompress, CompressionLevel::Default)
            .expect_err("corrupt gz must fail");
        assert!(err.contains("Decompression failed"));
        assert!(!dir.join("broken.txt").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_bytes_and_normalize_input() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.00 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.00 MB");
        assert_eq!(
            normalize_path_input("  \"/tmp/my file.txt\"  "),
            PathBuf::from("/tmp/my file.txt")
        );
        assert_eq!(
            normalize_path_input("'/tmp/other.gz'"),
            PathBuf::from("/tmp/other.gz")
        );
    }
}
