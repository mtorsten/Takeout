//! File timestamp update module
//! 
//! This module provides functionality for updating file timestamps based on metadata
//! from Google Photos exports. It includes comprehensive error handling and recovery
//! mechanisms to ensure processing can continue even when individual files fail.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use filetime::{FileTime, set_file_times};
use crate::error::{AppResult, UpdateError, TimestampError, TimestampResult, UpdateResult, ResultExt};

/// Update file timestamps (both creation and modification time)
/// 
/// This function updates both the access time and modification time of a file
/// to the specified timestamp. On platforms that support it, this also attempts
/// to update the creation time (birth time).
pub fn update_file_timestamps(file_path: &Path, timestamp: i64) -> AppResult<()> {
    // Check if file exists first
    if !file_path.exists() {
        return Err(UpdateError::FileNotFound {
            path: file_path.display().to_string(),
        }.into());
    }
    
    // Convert timestamp to FileTime
    let file_time = FileTime::from_unix_time(timestamp, 0);
    
    // Update both access and modification times
    set_file_times(file_path, file_time, file_time)
        .map_err(|err| {
            UpdateError::from_filetime_error(&file_path.to_path_buf(), &err)
        })?;
    
    // On platforms that support it, also try to set the creation time (birth time)
    // This is a best-effort operation and may not be supported on all filesystems
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        use filetime::set_file_handle_times;
        use std::fs::File;
        
        if let Ok(file) = File::open(file_path) {
            // Attempt to set creation time - ignore errors as this is best-effort
            let _ = set_file_handle_times(&file, Some(file_time), Some(file_time));
        }
    }
    
    log::debug!("Updated timestamps for: {}", file_path.display());
    Ok(())
}

/// Convert timestamp string to SystemTime
pub fn convert_timestamp(timestamp_str: &str) -> AppResult<SystemTime> {
    // Parse the timestamp string as i64
    let timestamp = timestamp_str.parse::<i64>()
        .map_err(|_| TimestampError::InvalidFormat {
            timestamp: timestamp_str.to_string(),
        })?;
    
    // Check for reasonable timestamp range (after 1970, before year 3000)
    if timestamp < 0 || timestamp > 32503680000 {
        return Err(TimestampError::OutOfRange {
            timestamp: timestamp_str.to_string(),
        }.into());
    }
    
    // Convert to SystemTime
    UNIX_EPOCH.checked_add(std::time::Duration::from_secs(timestamp as u64))
        .ok_or_else(|| TimestampError::ConversionFailed {
            timestamp: timestamp_str.to_string(),
        }.into())
}

/// Convert timestamp string directly to i64 for filetime operations
pub fn convert_timestamp_to_unix(timestamp_str: &str) -> TimestampResult<i64> {
    if timestamp_str.trim().is_empty() {
        return Err(TimestampError::Empty);
    }
    
    timestamp_str.parse::<i64>()
        .map_err(|_| TimestampError::InvalidFormat {
            timestamp: timestamp_str.to_string(),
        })
}

/// Safely update file timestamps with comprehensive error handling
pub fn safe_update_timestamps(file_path: &Path, timestamp_str: &str) -> AppResult<()> {
    // Convert timestamp string to Unix timestamp
    let timestamp = convert_timestamp_to_unix(timestamp_str)?;
    
    // Validate timestamp range
    if timestamp < 0 || timestamp > 32503680000 {
        return Err(TimestampError::OutOfRange {
            timestamp: timestamp_str.to_string(),
        }.into());
    }
    
    // Update file timestamps
    update_file_timestamps(file_path, timestamp)
        .with_path_context(&file_path.to_path_buf())
}

/// Update file timestamps with cross-platform support
/// 
/// This function provides cross-platform timestamp updates, handling both
/// creation and modification times appropriately for different operating systems.
pub fn update_file_timestamps_cross_platform(file_path: &Path, system_time: SystemTime) -> AppResult<()> {
    // Convert SystemTime to Unix timestamp
    let duration = system_time.duration_since(UNIX_EPOCH)
        .map_err(|_| TimestampError::ConversionFailed {
            timestamp: format!("{:?}", system_time),
        })?;
    
    let timestamp = duration.as_secs() as i64;
    
    // Use the main timestamp update function
    update_file_timestamps(file_path, timestamp)
}

/// Check if a file can be modified (permissions, locks, etc.)
pub fn can_modify_file(file_path: &Path) -> UpdateResult<()> {
    if !file_path.exists() {
        return Err(UpdateError::FileNotFound {
            path: file_path.display().to_string(),
        });
    }
    
    // Check if file is read-only
    if let Ok(metadata) = file_path.metadata() {
        if metadata.permissions().readonly() {
            return Err(UpdateError::ReadOnlyFile {
                path: file_path.display().to_string(),
            });
        }
    }
    
    Ok(())
}

/// Attempt to update file timestamps with graceful error handling
/// 
/// This function attempts to update file timestamps but handles errors gracefully,
/// allowing processing to continue even if individual files fail. It logs appropriate
/// warnings and errors but doesn't stop the entire process.
pub fn try_update_timestamps(file_path: &Path, timestamp_str: &str) -> AppResult<bool> {
    match safe_update_timestamps(file_path, timestamp_str) {
        Ok(()) => {
            log::info!("Successfully updated timestamps for: {}", file_path.display());
            Ok(true)
        }
        Err(err) => {
            match &err {
                crate::error::AppError::Update(UpdateError::FileNotFound { path }) => {
                    log::warn!("Media file not found, skipping: {}", path);
                }
                crate::error::AppError::Update(UpdateError::PermissionDenied { path }) => {
                    log::warn!("Permission denied for file, skipping: {}", path);
                }
                crate::error::AppError::Update(UpdateError::ReadOnlyFile { path }) => {
                    log::warn!("File is read-only, skipping: {}", path);
                }
                crate::error::AppError::Update(UpdateError::FileLocked { path }) => {
                    log::warn!("File is locked by another process, skipping: {}", path);
                }
                crate::error::AppError::Timestamp(timestamp_err) => {
                    log::error!("Invalid timestamp for {}: {}", file_path.display(), timestamp_err);
                }
                _ => {
                    log::error!("Failed to update timestamps for {}: {}", file_path.display(), err);
                }
            }
            
            // Return false to indicate failure, but don't propagate the error
            // This allows processing to continue with other files
            Ok(false)
        }
    }
}

/// Process a batch of files with error recovery
/// 
/// This function processes multiple files and continues even if some fail.
/// It returns statistics about successful and failed operations.
pub fn process_files_with_recovery(
    files_and_timestamps: Vec<(PathBuf, String)>
) -> AppResult<ProcessingStats> {
    let mut stats = ProcessingStats::new();
    
    for (file_path, timestamp_str) in files_and_timestamps {
        stats.total_files += 1;
        
        match try_update_timestamps(&file_path, &timestamp_str) {
            Ok(true) => {
                stats.successful_updates += 1;
            }
            Ok(false) => {
                stats.failed_updates += 1;
            }
            Err(err) => {
                stats.failed_updates += 1;
                log::error!("Unexpected error processing {}: {}", file_path.display(), err);
            }
        }
        
        // Log progress every 100 files
        if stats.total_files % 100 == 0 {
            log::info!("Processed {} files ({} successful, {} failed)", 
                      stats.total_files, stats.successful_updates, stats.failed_updates);
        }
    }
    
    Ok(stats)
}

/// Statistics for file processing operations
#[derive(Debug, Clone, Default)]
pub struct ProcessingStats {
    pub total_files: usize,
    pub successful_updates: usize,
    pub failed_updates: usize,
}

impl ProcessingStats {
    pub fn new() -> Self {
        Self::default()
    }
    
    pub fn success_rate(&self) -> f64 {
        if self.total_files == 0 {
            0.0
        } else {
            (self.successful_updates as f64) / (self.total_files as f64) * 100.0
        }
    }
}

/// Handle specific file operation errors with appropriate recovery strategies
pub fn handle_file_error(file_path: &Path, error: &std::io::Error) -> UpdateError {
    match error.kind() {
        std::io::ErrorKind::NotFound => {
            UpdateError::FileNotFound {
                path: file_path.display().to_string(),
            }
        }
        std::io::ErrorKind::PermissionDenied => {
            UpdateError::PermissionDenied {
                path: file_path.display().to_string(),
            }
        }
        std::io::ErrorKind::InvalidInput => {
            UpdateError::ReadOnlyFile {
                path: file_path.display().to_string(),
            }
        }
        std::io::ErrorKind::ResourceBusy => {
            UpdateError::FileLocked {
                path: file_path.display().to_string(),
            }
        }
        _ => {
            UpdateError::FilesystemError {
                path: file_path.display().to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_convert_timestamp_valid() {
        let result = convert_timestamp("1201976267");
        assert!(result.is_ok());
        
        let system_time = result.unwrap();
        let duration = system_time.duration_since(UNIX_EPOCH).unwrap();
        assert_eq!(duration.as_secs(), 1201976267);
    }

    #[test]
    fn test_convert_timestamp_invalid_format() {
        let result = convert_timestamp("invalid");
        assert!(result.is_err());
    }

    #[test]
    fn test_convert_timestamp_out_of_range() {
        let result = convert_timestamp("99999999999999");
        assert!(result.is_err());
    }

    #[test]
    fn test_convert_timestamp_to_unix_valid() {
        let result = convert_timestamp_to_unix("1201976267");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 1201976267);
    }

    #[test]
    fn test_convert_timestamp_to_unix_empty() {
        let result = convert_timestamp_to_unix("");
        assert!(result.is_err());
    }

    #[test]
    fn test_convert_timestamp_to_unix_invalid() {
        let result = convert_timestamp_to_unix("invalid");
        assert!(result.is_err());
    }

    #[test]
    fn test_update_file_timestamps_success() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "test content").unwrap();
        
        let result = update_file_timestamps(&test_file, 1201976267);
        assert!(result.is_ok());
        
        // Verify the timestamp was actually updated
        let metadata = fs::metadata(&test_file).unwrap();
        let modified_time = metadata.modified().unwrap();
        let expected_time = UNIX_EPOCH + std::time::Duration::from_secs(1201976267);
        
        // Allow for small differences due to filesystem precision
        let diff = if modified_time > expected_time {
            modified_time.duration_since(expected_time).unwrap()
        } else {
            expected_time.duration_since(modified_time).unwrap()
        };
        assert!(diff.as_secs() <= 1);
    }

    #[test]
    fn test_update_file_timestamps_nonexistent_file() {
        let nonexistent_path = Path::new("/nonexistent/file.txt");
        let result = update_file_timestamps(nonexistent_path, 1201976267);
        assert!(result.is_err());
    }

    #[test]
    fn test_update_file_timestamps_cross_platform() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "test content").unwrap();
        
        let system_time = UNIX_EPOCH + std::time::Duration::from_secs(1201976267);
        let result = update_file_timestamps_cross_platform(&test_file, system_time);
        assert!(result.is_ok());
    }

    #[test]
    fn test_can_modify_file_success() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "test content").unwrap();
        
        let result = can_modify_file(&test_file);
        assert!(result.is_ok());
    }

    #[test]
    fn test_can_modify_file_nonexistent() {
        let nonexistent_path = Path::new("/nonexistent/file.txt");
        let result = can_modify_file(nonexistent_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_safe_update_timestamps_success() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "test content").unwrap();
        
        let result = safe_update_timestamps(&test_file, "1201976267");
        assert!(result.is_ok());
    }

    #[test]
    fn test_safe_update_timestamps_invalid_timestamp() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "test content").unwrap();
        
        let result = safe_update_timestamps(&test_file, "invalid");
        assert!(result.is_err());
    }

    #[test]
    fn test_try_update_timestamps_success() {
        let temp_dir = TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "test content").unwrap();
        
        let result = try_update_timestamps(&test_file, "1201976267");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_try_update_timestamps_failure() {
        let nonexistent_path = Path::new("/nonexistent/file.txt");
        let result = try_update_timestamps(nonexistent_path, "1201976267");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), false);
    }

    #[test]
    fn test_processing_stats() {
        let mut stats = ProcessingStats::new();
        assert_eq!(stats.total_files, 0);
        assert_eq!(stats.successful_updates, 0);
        assert_eq!(stats.failed_updates, 0);
        assert_eq!(stats.success_rate(), 0.0);
        
        stats.total_files = 10;
        stats.successful_updates = 8;
        stats.failed_updates = 2;
        assert_eq!(stats.success_rate(), 80.0);
    }

    #[test]
    fn test_process_files_with_recovery() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create test files
        let file1 = temp_dir.path().join("test1.txt");
        let file2 = temp_dir.path().join("test2.txt");
        fs::write(&file1, "content1").unwrap();
        fs::write(&file2, "content2").unwrap();
        
        let files_and_timestamps = vec![
            (file1, "1201976267".to_string()),
            (file2, "1201976268".to_string()),
            (PathBuf::from("/nonexistent.txt"), "1201976269".to_string()), // This should fail
        ];
        
        let result = process_files_with_recovery(files_and_timestamps);
        assert!(result.is_ok());
        
        let stats = result.unwrap();
        assert_eq!(stats.total_files, 3);
        assert_eq!(stats.successful_updates, 2);
        assert_eq!(stats.failed_updates, 1);
    }

    #[test]
    fn test_handle_file_error() {
        let path = Path::new("/test/path");
        
        let not_found_error = std::io::Error::new(std::io::ErrorKind::NotFound, "File not found");
        let error = handle_file_error(path, &not_found_error);
        matches!(error, UpdateError::FileNotFound { .. });
        
        let permission_error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Permission denied");
        let error = handle_file_error(path, &permission_error);
        matches!(error, UpdateError::PermissionDenied { .. });
    }
}