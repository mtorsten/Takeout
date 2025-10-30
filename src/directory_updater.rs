//! Directory timestamp update module
//! 
//! This module provides functionality for updating directory timestamps based on the
//! timestamps of files within those directories. It implements the following logic:
//! - Creation date: Set to the earliest date of all files in the directory
//! - Modification date: Set to the average of the 50 earliest dated files in the directory

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use filetime::{FileTime, set_file_times};
use log::{info, warn, debug};
use crate::error::{AppResult, UpdateError};

/// Information about a file's timestamp for directory analysis
#[derive(Debug, Clone)]
pub struct FileTimestamp {
    pub path: PathBuf,
    pub timestamp: SystemTime,
}

/// Statistics about directory timestamp updates
#[derive(Debug, Clone, Default)]
pub struct DirectoryUpdateStats {
    pub directories_processed: usize,
    pub directories_updated: usize,
    pub directories_skipped: usize,
    pub errors: Vec<String>,
}

/// Result of analyzing files in a directory for timestamp calculation
#[derive(Debug, Clone)]
pub struct DirectoryAnalysis {
    pub directory: PathBuf,
    pub file_timestamps: Vec<FileTimestamp>,
    pub earliest_timestamp: Option<SystemTime>,
    pub average_of_earliest_50: Option<SystemTime>,
}

/// Update directory timestamps based on contained files
/// 
/// This function processes all directories found during scanning and updates their
/// timestamps according to the specified rules:
/// - Creation time: earliest file timestamp in the directory
/// - Modification time: average of the 50 earliest file timestamps
pub fn update_directory_timestamps(
    directories: &[PathBuf],
    file_timestamps: &HashMap<PathBuf, SystemTime>
) -> AppResult<DirectoryUpdateStats> {
    info!("Starting directory timestamp updates for {} directories", directories.len());
    
    let mut stats = DirectoryUpdateStats::default();
    
    for directory in directories {
        stats.directories_processed += 1;
        
        match process_single_directory(directory, file_timestamps) {
            Ok(updated) => {
                if updated {
                    stats.directories_updated += 1;
                    info!("Updated timestamps for directory: {}", directory.display());
                } else {
                    stats.directories_skipped += 1;
                    debug!("Skipped directory (no files or no timestamp data): {}", directory.display());
                }
            }
            Err(e) => {
                let error_msg = format!("Failed to update directory {}: {}", directory.display(), e);
                warn!("{}", error_msg);
                stats.errors.push(error_msg);
            }
        }
        
        // Log progress for large numbers of directories
        if stats.directories_processed % 100 == 0 {
            info!("Processed {}/{} directories ({} updated, {} skipped, {} errors)",
                  stats.directories_processed, directories.len(),
                  stats.directories_updated, stats.directories_skipped, stats.errors.len());
        }
    }
    
    info!("Directory timestamp updates completed:");
    info!("  Directories processed: {}", stats.directories_processed);
    info!("  Directories updated: {}", stats.directories_updated);
    info!("  Directories skipped: {}", stats.directories_skipped);
    info!("  Errors encountered: {}", stats.errors.len());
    
    Ok(stats)
}

/// Process a single directory for timestamp updates
fn process_single_directory(
    directory: &Path,
    file_timestamps: &HashMap<PathBuf, SystemTime>
) -> AppResult<bool> {
    debug!("Analyzing directory: {}", directory.display());
    
    // Analyze the directory to get timestamp information
    let analysis = analyze_directory_timestamps(directory, file_timestamps)?;
    
    // Skip if no files or no timestamp data
    if analysis.file_timestamps.is_empty() {
        debug!("No files with timestamps found in directory: {}", directory.display());
        return Ok(false);
    }
    
    // Get the timestamps to set
    let creation_time = match analysis.earliest_timestamp {
        Some(time) => time,
        None => {
            debug!("No earliest timestamp found for directory: {}", directory.display());
            return Ok(false);
        }
    };
    
    let modification_time = match analysis.average_of_earliest_50 {
        Some(time) => time,
        None => {
            debug!("No average timestamp calculated for directory: {}", directory.display());
            return Ok(false);
        }
    };
    
    // Update the directory timestamps
    update_directory_timestamps_internal(directory, creation_time, modification_time)?;
    
    debug!("Successfully updated directory timestamps for: {}", directory.display());
    debug!("  Creation time: {:?}", creation_time);
    debug!("  Modification time: {:?}", modification_time);
    debug!("  Based on {} files", analysis.file_timestamps.len());
    
    Ok(true)
}

/// Analyze files in a directory to calculate appropriate timestamps
fn analyze_directory_timestamps(
    directory: &Path,
    file_timestamps: &HashMap<PathBuf, SystemTime>
) -> AppResult<DirectoryAnalysis> {
    debug!("Analyzing timestamps for directory: {}", directory.display());
    
    // Collect all file timestamps for files directly in this directory
    let mut file_timestamps_in_dir = Vec::new();
    
    for (file_path, timestamp) in file_timestamps {
        // Check if this file is directly in the target directory (not in subdirectories)
        if let Some(parent) = file_path.parent() {
            if parent == directory {
                file_timestamps_in_dir.push(FileTimestamp {
                    path: file_path.clone(),
                    timestamp: *timestamp,
                });
            }
        }
    }
    
    debug!("Found {} files with timestamps in directory: {}", 
           file_timestamps_in_dir.len(), directory.display());
    
    // Sort by timestamp (earliest first)
    file_timestamps_in_dir.sort_by_key(|ft| ft.timestamp);
    
    // Calculate earliest timestamp
    let earliest_timestamp = file_timestamps_in_dir.first().map(|ft| ft.timestamp);
    
    // Calculate average of earliest 50 files (or all files if fewer than 50)
    let files_for_average = file_timestamps_in_dir.iter().take(50);
    let average_of_earliest_50 = calculate_average_timestamp(files_for_average.cloned().collect())?;
    
    if let Some(earliest) = earliest_timestamp {
        debug!("Directory analysis for {}:", directory.display());
        debug!("  Files analyzed: {}", file_timestamps_in_dir.len());
        debug!("  Earliest timestamp: {:?}", earliest);
        if let Some(avg) = average_of_earliest_50 {
            debug!("  Average of earliest {} files: {:?}", 
                   std::cmp::min(50, file_timestamps_in_dir.len()), avg);
        }
    }
    
    Ok(DirectoryAnalysis {
        directory: directory.to_path_buf(),
        file_timestamps: file_timestamps_in_dir,
        earliest_timestamp,
        average_of_earliest_50,
    })
}

/// Calculate the average timestamp from a collection of file timestamps
fn calculate_average_timestamp(file_timestamps: Vec<FileTimestamp>) -> AppResult<Option<SystemTime>> {
    if file_timestamps.is_empty() {
        return Ok(None);
    }
    
    // Convert all timestamps to seconds since UNIX_EPOCH
    let mut total_seconds = 0u64;
    let mut valid_timestamps = 0;
    
    for file_timestamp in &file_timestamps {
        match file_timestamp.timestamp.duration_since(UNIX_EPOCH) {
            Ok(duration) => {
                total_seconds += duration.as_secs();
                valid_timestamps += 1;
            }
            Err(e) => {
                warn!("Invalid timestamp for file {}: {}", 
                      file_timestamp.path.display(), e);
            }
        }
    }
    
    if valid_timestamps == 0 {
        return Ok(None);
    }
    
    // Calculate average
    let average_seconds = total_seconds / valid_timestamps as u64;
    
    // Convert back to SystemTime
    let average_time = UNIX_EPOCH + std::time::Duration::from_secs(average_seconds);
    
    debug!("Calculated average timestamp from {} files: {:?}", 
           valid_timestamps, average_time);
    
    Ok(Some(average_time))
}

/// Update directory timestamps using filetime
fn update_directory_timestamps_internal(
    directory: &Path,
    creation_time: SystemTime,
    modification_time: SystemTime,
) -> AppResult<()> {
    // Convert SystemTime to FileTime
    let creation_filetime = FileTime::from_system_time(creation_time);
    let modification_filetime = FileTime::from_system_time(modification_time);
    
    // Update directory timestamps
    // Note: For directories, we set both access time and modification time
    // The "creation time" concept varies by platform and filesystem
    set_file_times(directory, creation_filetime, modification_filetime)
        .map_err(|_err| {
            UpdateError::FilesystemError {
                path: directory.display().to_string(),
            }
        })?;
    
    // On platforms that support it, try to set the creation time (birth time)
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        use filetime::set_file_handle_times;
        use std::fs::File;
        
        // For directories, we need to open them differently
        if let Ok(file) = File::open(directory) {
            // Attempt to set creation time - ignore errors as this is best-effort
            let _ = set_file_handle_times(&file, Some(creation_filetime), Some(modification_filetime));
        }
    }
    
    debug!("Updated directory timestamps for: {}", directory.display());
    Ok(())
}

/// Collect all directories from the scan results
pub fn collect_directories_from_scan(
    metadata_files: &[PathBuf],
    media_files: &[PathBuf]
) -> Vec<PathBuf> {
    let mut directories = std::collections::HashSet::new();
    
    // Collect directories from metadata files
    for file in metadata_files {
        if let Some(parent) = file.parent() {
            directories.insert(parent.to_path_buf());
        }
    }
    
    // Collect directories from media files
    for file in media_files {
        if let Some(parent) = file.parent() {
            directories.insert(parent.to_path_buf());
        }
    }
    
    let mut dir_vec: Vec<PathBuf> = directories.into_iter().collect();
    dir_vec.sort();
    
    info!("Collected {} unique directories for timestamp updates", dir_vec.len());
    dir_vec
}

/// Build a map of file paths to their timestamps from processed metadata
pub fn build_file_timestamp_map(
    processed_files: &[(PathBuf, SystemTime)]
) -> HashMap<PathBuf, SystemTime> {
    let mut timestamp_map = HashMap::new();
    
    for (file_path, timestamp) in processed_files {
        timestamp_map.insert(file_path.clone(), *timestamp);
    }
    
    info!("Built timestamp map with {} file entries", timestamp_map.len());
    timestamp_map
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn test_calculate_average_timestamp() {
        let base_time = UNIX_EPOCH + Duration::from_secs(1000000);
        
        let file_timestamps = vec![
            FileTimestamp {
                path: PathBuf::from("file1.jpg"),
                timestamp: base_time,
            },
            FileTimestamp {
                path: PathBuf::from("file2.jpg"),
                timestamp: base_time + Duration::from_secs(100),
            },
            FileTimestamp {
                path: PathBuf::from("file3.jpg"),
                timestamp: base_time + Duration::from_secs(200),
            },
        ];
        
        let result = calculate_average_timestamp(file_timestamps).unwrap();
        assert!(result.is_some());
        
        let avg_time = result.unwrap();
        let expected_avg = base_time + Duration::from_secs(100); // (0 + 100 + 200) / 3 = 100
        
        // Allow for small differences due to rounding
        let diff = if avg_time > expected_avg {
            avg_time.duration_since(expected_avg).unwrap()
        } else {
            expected_avg.duration_since(avg_time).unwrap()
        };
        assert!(diff.as_secs() <= 1);
    }

    #[test]
    fn test_calculate_average_timestamp_empty() {
        let result = calculate_average_timestamp(vec![]).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_collect_directories_from_scan() {
        let metadata_files = vec![
            PathBuf::from("/photos/2023/IMG_001.jpg.supplemental-metadata.json"),
            PathBuf::from("/photos/2023/IMG_002.jpg.supplemental-metadata.json"),
            PathBuf::from("/photos/2024/IMG_003.jpg.supplemental-metadata.json"),
        ];
        
        let media_files = vec![
            PathBuf::from("/photos/2023/IMG_001.jpg"),
            PathBuf::from("/photos/2023/IMG_002.jpg"),
            PathBuf::from("/photos/2024/IMG_003.jpg"),
            PathBuf::from("/photos/2024/IMG_004.jpg"), // This adds another directory entry
        ];
        
        let directories = collect_directories_from_scan(&metadata_files, &media_files);
        
        // Should have 2 unique directories: /photos/2023 and /photos/2024
        assert_eq!(directories.len(), 2);
        assert!(directories.contains(&PathBuf::from("/photos/2023")));
        assert!(directories.contains(&PathBuf::from("/photos/2024")));
    }

    #[test]
    fn test_build_file_timestamp_map() {
        let base_time = UNIX_EPOCH + Duration::from_secs(1000000);
        let processed_files = vec![
            (PathBuf::from("file1.jpg"), base_time),
            (PathBuf::from("file2.jpg"), base_time + Duration::from_secs(100)),
        ];
        
        let timestamp_map = build_file_timestamp_map(&processed_files);
        
        assert_eq!(timestamp_map.len(), 2);
        assert_eq!(timestamp_map.get(&PathBuf::from("file1.jpg")), Some(&base_time));
        assert_eq!(timestamp_map.get(&PathBuf::from("file2.jpg")), Some(&(base_time + Duration::from_secs(100))));
    }

    #[test]
    fn test_analyze_directory_timestamps() {
        let temp_dir = TempDir::new().unwrap();
        let test_dir = temp_dir.path().join("test_photos");
        fs::create_dir(&test_dir).unwrap();
        
        let base_time = UNIX_EPOCH + Duration::from_secs(1000000);
        
        // Create a timestamp map with files in the test directory
        let mut file_timestamps = HashMap::new();
        file_timestamps.insert(test_dir.join("photo1.jpg"), base_time);
        file_timestamps.insert(test_dir.join("photo2.jpg"), base_time + Duration::from_secs(100));
        file_timestamps.insert(test_dir.join("photo3.jpg"), base_time + Duration::from_secs(200));
        
        let analysis = analyze_directory_timestamps(&test_dir, &file_timestamps).unwrap();
        
        assert_eq!(analysis.file_timestamps.len(), 3);
        assert_eq!(analysis.earliest_timestamp, Some(base_time));
        assert!(analysis.average_of_earliest_50.is_some());
    }

    #[test]
    fn test_directory_update_stats() {
        let stats = DirectoryUpdateStats::default();
        assert_eq!(stats.directories_processed, 0);
        assert_eq!(stats.directories_updated, 0);
        assert_eq!(stats.directories_skipped, 0);
        assert!(stats.errors.is_empty());
    }
}