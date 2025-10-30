# Design Document

## Overview

The Google Photos Timestamp Updater (Rust) is a command-line tool that processes Google Photos export data to synchronize file timestamps with the actual photo-taken times stored in metadata files. The tool leverages Rust's performance, safety, and error handling capabilities for efficient and reliable processing.

## Architecture

The application follows a modular design with clear separation of concerns using Rust's module system:

```
src/
├── main.rs (CLI interface and orchestration)
├── lib.rs (library exports)
├── cli.rs (command-line argument parsing)
├── scanner.rs (recursive directory traversal)
├── metadata.rs (JSON parsing and timestamp extraction)
├── updater.rs (file system timestamp modification)
├── directory_updater.rs (directory timestamp management)
├── logger.rs (comprehensive logging system)
└── error.rs (custom error types)
```

## Components and Interfaces

### 1. Main Application Controller (`main.rs`)
- **Purpose**: Orchestrates the entire process flow
- **Responsibilities**: 
  - Initialize CLI and logging
  - Coordinate between modules
  - Handle top-level error management
  - Provide progress reporting and final summary

### 2. CLI Module (`cli.rs`)
- **Purpose**: Command-line interface and argument validation
- **Interface**:
  ```rust
  pub struct Args {
      pub folder_path: PathBuf,
  }
  
  pub fn parse_args() -> Result<Args, CliError>
  pub fn validate_path(path: &Path) -> Result<(), ValidationError>
  ```
- **Responsibilities**:
  - Parse command-line arguments using `clap`
  - Validate folder path existence and permissions
  - Test read/write access

### 3. File Scanner (`scanner.rs`)
- **Purpose**: Recursively discovers metadata and media files
- **Interface**:
  ```rust
  pub struct ScanResult {
      pub metadata_files: Vec<PathBuf>,
      pub media_files: Vec<PathBuf>,
      pub orphaned_media: Vec<PathBuf>,
  }
  
  pub fn scan_directory(root_path: &Path) -> Result<ScanResult, ScanError>
  ```
- **Responsibilities**:
  - Use `walkdir` crate for recursive traversal
  - Identify metadata and media files
  - Detect orphaned media files

### 4. Metadata Processor (`metadata.rs`)
- **Purpose**: Handles JSON parsing and timestamp extraction
- **Interface**:
  ```rust
  #[derive(Deserialize)]
  pub struct PhotoMetadata {
      pub title: String,
      #[serde(rename = "photoTakenTime")]
      pub photo_taken_time: PhotoTakenTime,
  }
  
  #[derive(Deserialize)]
  pub struct PhotoTakenTime {
      pub timestamp: String,
  }
  
  pub fn parse_metadata_file(file_path: &Path) -> Result<PhotoMetadata, MetadataError>
  pub fn get_corresponding_media_file(metadata_path: &Path) -> Result<PathBuf, PathError>
  ```
- **Responsibilities**:
  - Parse JSON using `serde_json`
  - Extract and validate timestamps
  - Handle malformed data gracefully

### 5. Timestamp Updater (`updater.rs`)
- **Purpose**: Modifies file system timestamps
- **Interface**:
  ```rust
  pub fn update_file_timestamps(file_path: &Path, timestamp: i64) -> Result<(), UpdateError>
  pub fn convert_timestamp(timestamp_str: &str) -> Result<SystemTime, TimestampError>
  ```
- **Responsibilities**:
  - Update both creation and modification times using `filetime` crate
  - Handle cross-platform timestamp operations
  - Manage file system permission errors

### 6. Directory Timestamp Updater (`directory_updater.rs`)
- **Purpose**: Updates directory timestamps based on contained files
- **Interface**:
  ```rust
  pub fn update_directory_timestamps(
      directories: &[PathBuf],
      file_timestamps: &HashMap<PathBuf, SystemTime>
  ) -> Result<DirectoryUpdateStats, UpdateError>
  
  pub fn collect_directories_from_scan(
      metadata_files: &[PathBuf],
      media_files: &[PathBuf]
  ) -> Vec<PathBuf>
  
  pub fn build_file_timestamp_map(
      processed_files: &[(PathBuf, SystemTime)]
  ) -> HashMap<PathBuf, SystemTime>
  ```
- **Responsibilities**:
  - Calculate directory creation time as earliest file timestamp
  - Calculate directory modification time as average of 50 earliest files
  - Update directory timestamps using `filetime` crate
  - Handle cross-platform directory timestamp operations
  - Provide detailed logging of directory updates

### 7. Logging System (`logger.rs`)
- **Purpose**: Comprehensive operation and error logging
- **Interface**:
  ```rust
  pub fn setup_logging(log_file_path: &Path) -> Result<(), LogError>
  pub fn log_progress(current: usize, total: usize, item_type: &str)
  pub fn log_processing_summary(result: &ProcessingResult)
  ```
- **Responsibilities**:
  - Use `log` and `env_logger` crates
  - Create timestamped log files
  - Provide structured logging with levels

### 8. Error Handling (`error.rs`)
- **Purpose**: Custom error types and error handling
- **Interface**:
  ```rust
  #[derive(Debug, thiserror::Error)]
  pub enum AppError {
      #[error("CLI error: {0}")]
      Cli(#[from] CliError),
      #[error("Scan error: {0}")]
      Scan(#[from] ScanError),
      #[error("Metadata error: {0}")]
      Metadata(#[from] MetadataError),
      #[error("Update error: {0}")]
      Update(#[from] UpdateError),
  }
  ```

## Data Models

### Core Data Structures
```rust
#[derive(Debug, Clone)]
pub struct ProcessingResult {
    pub total_metadata_files: usize,
    pub successful_updates: usize,
    pub failed_updates: usize,
    pub media_without_metadata: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct PhotoMetadata {
    pub title: String,
    #[serde(rename = "photoTakenTime")]
    pub photo_taken_time: PhotoTakenTime,
    #[serde(rename = "creationTime")]
    pub creation_time: Option<PhotoTakenTime>,
}

#[derive(Debug, Deserialize)]
pub struct PhotoTakenTime {
    pub timestamp: String,
    pub formatted: String,
}
```

## Error Handling

### Error Strategy
- Use `thiserror` for custom error types with automatic `From` implementations
- Use `anyhow` for application-level error handling and context
- Implement graceful error recovery - continue processing on individual file failures
- Provide detailed error messages with file paths and context

### Error Categories
1. **CLI Errors**: Invalid arguments, path validation failures
2. **I/O Errors**: File system access, permission issues
3. **Parse Errors**: Invalid JSON, missing fields
4. **Timestamp Errors**: Invalid timestamp formats, conversion failures

## Dependencies

### Core Dependencies
```toml
[dependencies]
clap = { version = "4.0", features = ["derive"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
walkdir = "2.0"
filetime = "0.2"
log = "0.4"
env_logger = "0.10"
thiserror = "1.0"
anyhow = "1.0"
chrono = { version = "0.4", features = ["serde"] }
```

### Development Dependencies
```toml
[dev-dependencies]
tempfile = "3.0"
assert_cmd = "2.0"
predicates = "3.0"
```

## Testing Strategy

### Unit Testing
- Test each module independently with comprehensive test coverage
- Use `tempfile` for creating test directories and files
- Mock file system operations where appropriate
- Test error conditions and edge cases

### Integration Testing
- Use `assert_cmd` for end-to-end CLI testing
- Test with real Google Photos export structure
- Verify actual file timestamp modifications
- Test error scenarios with corrupted files

### Performance Testing
- Benchmark processing speed with large datasets
- Memory usage profiling
- Comparison with Python implementation

## Platform Considerations

### Cross-Platform Compatibility
- Use `std::path::PathBuf` for platform-agnostic path handling
- Leverage `filetime` crate for cross-platform timestamp operations
- Handle Windows vs Unix path separators automatically
- Account for different file system timestamp precision

### Performance Optimization
- Leverage Rust's zero-cost abstractions
- Use parallel processing with `rayon` for large datasets (future enhancement)
- Efficient memory management with ownership system
- Minimize allocations in hot paths

## Logging and Monitoring

### Structured Logging
- Use structured logging with consistent format
- Include file paths, timestamps, and operation context
- Support different log levels (ERROR, WARN, INFO, DEBUG)
- Create timestamped log files with rotation support

### Progress Reporting
- Real-time progress updates during processing
- Percentage completion for large datasets
- Running statistics (successes/failures)
- Estimated time remaining for large operations