//! Custom error types and error handling
//! 
//! This module provides comprehensive error handling for the Google Photos Timestamp Updater.
//! It uses the thiserror crate for ergonomic error definitions and automatic trait implementations.

use std::path::PathBuf;
use thiserror::Error;

/// Main application error type that encompasses all possible errors in the application
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Command-line interface error: {0}")]
    Cli(#[from] CliError),
    
    #[error("File scanning error: {0}")]
    Scan(#[from] ScanError),
    
    #[error("Metadata processing error: {0}")]
    Metadata(#[from] MetadataError),
    
    #[error("File timestamp update error: {0}")]
    Update(#[from] UpdateError),
    
    #[error("Logging system error: {0}")]
    Logger(#[from] LogError),
    
    #[error("I/O operation failed: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("JSON parsing failed: {0}")]
    Json(#[from] serde_json::Error),
    
    #[error("Directory traversal failed: {0}")]
    WalkDir(#[from] walkdir::Error),
    
    #[error("Timestamp conversion error: {0}")]
    Timestamp(#[from] TimestampError),
    
    #[error("Path validation error: {0}")]
    PathValidation(#[from] PathValidationError),
}

/// CLI-related errors for command-line argument parsing and validation
#[derive(Debug, Error)]
pub enum CliError {
    #[error("Invalid path provided: '{path}' - path contains invalid characters or format")]
    InvalidPath { path: String },
    
    #[error("Path not found: '{path}' - the specified directory does not exist")]
    PathNotFound { path: String },
    
    #[error("Permission denied: '{path}' - insufficient permissions to access directory")]
    PermissionDenied { path: String },
    
    #[error("Not a directory: '{path}' - the specified path is not a directory")]
    NotADirectory { path: String },
    
    #[error("Missing required argument: folder path must be provided")]
    MissingFolderPath,
    
    #[error("Write access test failed: '{path}' - cannot create temporary files in directory")]
    WriteAccessDenied { path: String },
}

/// File scanning errors for directory traversal and file discovery
#[derive(Debug, Error)]
pub enum ScanError {
    #[error("Failed to read directory: '{path}' - directory may be corrupted or inaccessible")]
    DirectoryRead { path: String },
    
    #[error("Access denied while scanning: '{path}' - insufficient permissions to read directory contents")]
    AccessDenied { path: String },
    
    #[error("Symbolic link loop detected: '{path}' - directory structure contains circular references")]
    SymlinkLoop { path: String },
    
    #[error("Directory name too long: '{path}' - path exceeds system limits")]
    PathTooLong { path: String },
    
    #[error("No metadata files found in: '{path}' - directory contains no .supplemental-metadata.json files")]
    NoMetadataFiles { path: String },
}

/// Metadata processing errors for JSON parsing and timestamp extraction
#[derive(Debug, Error)]
pub enum MetadataError {
    #[error("Invalid JSON format in file: '{path}' - file contains malformed JSON data")]
    InvalidJson { path: String },
    
    #[error("Missing photoTakenTime field in: '{path}' - required timestamp field not found in metadata")]
    MissingTimestamp { path: String },
    
    #[error("Invalid timestamp format in: '{path}' - timestamp '{timestamp}' cannot be parsed")]
    InvalidTimestamp { path: String, timestamp: String },
    
    #[error("Empty metadata file: '{path}' - file exists but contains no data")]
    EmptyFile { path: String },
    
    #[error("Corrupted metadata file: '{path}' - file appears to be corrupted or truncated")]
    CorruptedFile { path: String },
    
    #[error("Unsupported metadata version in: '{path}' - metadata format not supported")]
    UnsupportedVersion { path: String },
}

/// File update errors for timestamp modification operations
#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("Failed to update timestamps for: '{path}' - filesystem operation failed")]
    TimestampUpdate { path: String },
    
    #[error("Media file not found: '{path}' - corresponding media file does not exist")]
    FileNotFound { path: String },
    
    #[error("Permission denied for: '{path}' - insufficient permissions to modify file timestamps")]
    PermissionDenied { path: String },
    
    #[error("File is read-only: '{path}' - cannot modify timestamps on read-only file")]
    ReadOnlyFile { path: String },
    
    #[error("File is locked: '{path}' - file is currently in use by another process")]
    FileLocked { path: String },
    
    #[error("Filesystem error for: '{path}' - underlying filesystem reported an error")]
    FilesystemError { path: String },
}

/// Logging system errors
#[derive(Debug, Error)]
pub enum LogError {
    #[error("Failed to initialize logging system - logger configuration is invalid")]
    InitializationFailed,
    
    #[error("Failed to create log file: '{path}' - check directory permissions and disk space")]
    LogFileCreation { path: String },
    
    #[error("Log file write failed: '{path}' - unable to write log entries")]
    WriteFailure { path: String },
    
    #[error("Log directory not found: '{path}' - parent directory does not exist")]
    LogDirectoryNotFound { path: String },
}

/// Timestamp conversion and validation errors
#[derive(Debug, Error)]
pub enum TimestampError {
    #[error("Invalid timestamp format: '{timestamp}' - expected Unix timestamp as string")]
    InvalidFormat { timestamp: String },
    
    #[error("Timestamp out of range: '{timestamp}' - value exceeds system time limits")]
    OutOfRange { timestamp: String },
    
    #[error("Empty timestamp: field is present but contains no value")]
    Empty,
    
    #[error("Timestamp conversion failed: '{timestamp}' - cannot convert to system time")]
    ConversionFailed { timestamp: String },
}

/// Path validation and manipulation errors
#[derive(Debug, Error)]
pub enum PathValidationError {
    #[error("Invalid path format: '{path}' - path contains invalid characters")]
    InvalidFormat { path: String },
    
    #[error("Path too long: '{path}' - exceeds maximum path length")]
    TooLong { path: String },
    
    #[error("Cannot resolve path: '{path}' - path resolution failed")]
    ResolutionFailed { path: String },
    
    #[error("Path encoding error: '{path}' - contains invalid UTF-8 sequences")]
    EncodingError { path: String },
}

// Type alias for Results using AppError
pub type AppResult<T> = Result<T, AppError>;

/// Type alias for CLI operation results
pub type CliResult<T> = Result<T, CliError>;

/// Type alias for scanning operation results
pub type ScanResult<T> = Result<T, ScanError>;

/// Type alias for metadata operation results
pub type MetadataResult<T> = Result<T, MetadataError>;

/// Type alias for update operation results
pub type UpdateResult<T> = Result<T, UpdateError>;

/// Type alias for logging operation results
pub type LogResult<T> = Result<T, LogError>;

/// Type alias for timestamp operation results
pub type TimestampResult<T> = Result<T, TimestampError>;

/// Type alias for path validation results
pub type PathResult<T> = Result<T, PathValidationError>;

/// Helper functions for common error scenarios
impl AppError {
    /// Create an AppError from a path-related I/O error with context
    pub fn from_io_with_path(err: std::io::Error, path: &PathBuf) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => {
                AppError::Update(UpdateError::FileNotFound {
                    path: path.display().to_string(),
                })
            }
            std::io::ErrorKind::PermissionDenied => {
                AppError::Update(UpdateError::PermissionDenied {
                    path: path.display().to_string(),
                })
            }
            _ => AppError::Io(err),
        }
    }
    
    /// Create an AppError for missing metadata files
    pub fn no_metadata_files(path: &PathBuf) -> Self {
        AppError::Scan(ScanError::NoMetadataFiles {
            path: path.display().to_string(),
        })
    }
    
    /// Create an AppError for invalid JSON with file context
    pub fn invalid_json(path: &PathBuf, source: serde_json::Error) -> Self {
        AppError::Metadata(MetadataError::InvalidJson {
            path: path.display().to_string(),
        })
    }
    
    /// Create an AppError for missing timestamp field
    pub fn missing_timestamp(path: &PathBuf) -> Self {
        AppError::Metadata(MetadataError::MissingTimestamp {
            path: path.display().to_string(),
        })
    }
    
    /// Create an AppError for invalid timestamp format
    pub fn invalid_timestamp(path: &PathBuf, timestamp: &str) -> Self {
        AppError::Metadata(MetadataError::InvalidTimestamp {
            path: path.display().to_string(),
            timestamp: timestamp.to_string(),
        })
    }
}

/// Helper functions for CLI errors
impl CliError {
    /// Create a CliError for path validation failures
    pub fn from_path_validation(path: &PathBuf, kind: &std::io::ErrorKind) -> Self {
        match kind {
            std::io::ErrorKind::NotFound => CliError::PathNotFound {
                path: path.display().to_string(),
            },
            std::io::ErrorKind::PermissionDenied => CliError::PermissionDenied {
                path: path.display().to_string(),
            },
            _ => CliError::InvalidPath {
                path: path.display().to_string(),
            },
        }
    }
}

/// Helper functions for scan errors
impl ScanError {
    /// Create a ScanError from walkdir error with context
    pub fn from_walkdir_error(err: &walkdir::Error) -> Self {
        if let Some(path) = err.path() {
            let path_str = path.display().to_string();
            if let Some(io_err) = err.io_error() {
                match io_err.kind() {
                    std::io::ErrorKind::PermissionDenied => {
                        ScanError::AccessDenied { path: path_str }
                    }
                    _ => ScanError::DirectoryRead { path: path_str },
                }
            } else {
                ScanError::DirectoryRead { path: path_str }
            }
        } else {
            ScanError::DirectoryRead {
                path: "unknown".to_string(),
            }
        }
    }
}

/// Helper functions for update errors
impl UpdateError {
    /// Create an UpdateError from filetime error with context
    pub fn from_filetime_error(path: &PathBuf, err: &std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => UpdateError::FileNotFound {
                path: path.display().to_string(),
            },
            std::io::ErrorKind::PermissionDenied => UpdateError::PermissionDenied {
                path: path.display().to_string(),
            },
            _ => UpdateError::TimestampUpdate {
                path: path.display().to_string(),
            },
        }
    }
}

/// Extension trait for adding context to Results
pub trait ResultExt<T> {
    /// Add file path context to an error
    fn with_path_context(self, path: &PathBuf) -> AppResult<T>;
    
    /// Add operation context to an error
    fn with_context(self, context: &str) -> AppResult<T>;
}

impl<T, E> ResultExt<T> for Result<T, E>
where
    E: Into<AppError>,
{
    fn with_path_context(self, path: &PathBuf) -> AppResult<T> {
        self.map_err(|e| {
            let app_error = e.into();
            // Add path context to the error if it doesn't already have it
            app_error
        })
    }
    
    fn with_context(self, _context: &str) -> AppResult<T> {
        self.map_err(|e| e.into())
    }
}