//! Metadata parsing and processing module
//! 
//! This module handles parsing of Google Photos supplemental metadata JSON files
//! and extracting timestamp information for file timestamp updates.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use serde::Deserialize;
use log::{debug, warn, error};
use crate::error::{AppResult, MetadataError, MetadataResult, PathValidationError, TimestampError, ResultExt};

/// Photo metadata structure from Google Photos export
/// 
/// This struct represents the complete structure of a Google Photos
/// supplemental metadata JSON file, with serde derives for automatic parsing.
#[derive(Debug, Deserialize, Clone)]
pub struct PhotoMetadata {
    /// The title/filename of the photo
    pub title: String,
    
    /// Optional description field
    #[serde(default)]
    pub description: Option<String>,
    
    /// Number of times the image has been viewed
    #[serde(rename = "imageViews", default)]
    pub image_views: Option<String>,
    
    /// When the photo was taken (primary timestamp)
    #[serde(rename = "photoTakenTime")]
    pub photo_taken_time: PhotoTakenTime,
    
    /// When the file was created/uploaded (fallback timestamp)
    #[serde(rename = "creationTime")]
    pub creation_time: Option<PhotoTakenTime>,
    
    /// Geographic data (optional)
    #[serde(rename = "geoData", default)]
    pub geo_data: Option<GeoData>,
    
    /// Original URL in Google Photos
    #[serde(default)]
    pub url: Option<String>,
}

/// Timestamp information from metadata
/// 
/// Contains both Unix timestamp and human-readable formatted time
#[derive(Debug, Deserialize, Clone)]
pub struct PhotoTakenTime {
    /// Unix timestamp as string (seconds since epoch)
    pub timestamp: String,
    /// Human-readable formatted timestamp
    pub formatted: String,
}

/// Geographic data from metadata (optional)
#[derive(Debug, Deserialize, Clone)]
pub struct GeoData {
    pub latitude: f64,
    pub longitude: f64,
    pub altitude: f64,
    #[serde(rename = "latitudeSpan")]
    pub latitude_span: f64,
    #[serde(rename = "longitudeSpan")]
    pub longitude_span: f64,
}

/// Parse metadata file and extract photo information
/// 
/// Reads and parses a Google Photos supplemental metadata JSON file,
/// performing comprehensive validation and error handling.
/// 
/// # Arguments
/// * `file_path` - Path to the .supplemental-metadata.json file
/// 
/// # Returns
/// * `Ok(PhotoMetadata)` - Successfully parsed metadata
/// * `Err(AppError)` - Various parsing or validation errors
/// 
/// # Requirements
/// Addresses requirements 3.1, 3.2, 3.3 for JSON parsing and error handling
pub fn parse_metadata_file(file_path: &Path) -> AppResult<PhotoMetadata> {
    debug!("Parsing metadata file: {}", file_path.display());
    
    // Validate file path format first
    validate_metadata_path(file_path)?;
    
    // Read file contents with detailed error handling
    let contents = fs::read_to_string(file_path)
        .map_err(|err| {
            error!("Failed to read metadata file {}: {}", file_path.display(), err);
            match err.kind() {
                std::io::ErrorKind::NotFound => MetadataError::CorruptedFile {
                    path: file_path.display().to_string(),
                },
                std::io::ErrorKind::PermissionDenied => MetadataError::CorruptedFile {
                    path: file_path.display().to_string(),
                },
                _ => MetadataError::CorruptedFile {
                    path: file_path.display().to_string(),
                },
            }
        })?;
    
    // Check for empty file
    if contents.trim().is_empty() {
        warn!("Empty metadata file: {}", file_path.display());
        return Err(MetadataError::EmptyFile {
            path: file_path.display().to_string(),
        }.into());
    }
    
    // Parse JSON with detailed error reporting
    let metadata: PhotoMetadata = serde_json::from_str(&contents)
        .map_err(|parse_err| {
            error!("JSON parsing failed for {}: {}", file_path.display(), parse_err);
            MetadataError::InvalidJson {
                path: file_path.display().to_string(),
            }
        })?;
    
    // Validate the parsed metadata
    validate_metadata(&metadata, file_path)?;
    
    debug!("Successfully parsed metadata for: {}", metadata.title);
    Ok(metadata)
}

/// Validate parsed metadata for required fields and data integrity
/// 
/// # Arguments
/// * `metadata` - The parsed metadata to validate
/// * `file_path` - Path to the source file (for error reporting)
/// 
/// # Returns
/// * `Ok(())` - Metadata is valid
/// * `Err(AppError)` - Validation failed
fn validate_metadata(metadata: &PhotoMetadata, file_path: &Path) -> AppResult<()> {
    // Validate that photoTakenTime timestamp is not empty
    if metadata.photo_taken_time.timestamp.trim().is_empty() {
        return Err(MetadataError::InvalidTimestamp {
            path: file_path.display().to_string(),
            timestamp: "empty".to_string(),
        }.into());
    }
    
    // Validate that timestamp is numeric
    if metadata.photo_taken_time.timestamp.parse::<i64>().is_err() {
        return Err(MetadataError::InvalidTimestamp {
            path: file_path.display().to_string(),
            timestamp: metadata.photo_taken_time.timestamp.clone(),
        }.into());
    }
    
    // Validate title is not empty
    if metadata.title.trim().is_empty() {
        warn!("Metadata file has empty title: {}", file_path.display());
    }
    
    Ok(())
}

/// Convert Unix timestamp string to SystemTime
/// 
/// Converts a Unix timestamp string (seconds since epoch) to SystemTime
/// with comprehensive validation and error handling.
/// 
/// # Arguments
/// * `timestamp_str` - Unix timestamp as string
/// 
/// # Returns
/// * `Ok(SystemTime)` - Successfully converted timestamp
/// * `Err(AppError)` - Conversion or validation failed
/// 
/// # Requirements
/// Addresses requirement 3.4 for timestamp conversion and validation
pub fn convert_timestamp(timestamp_str: &str) -> AppResult<SystemTime> {
    debug!("Converting timestamp: {}", timestamp_str);
    
    // Validate input is not empty
    if timestamp_str.trim().is_empty() {
        return Err(TimestampError::Empty.into());
    }
    
    // Parse timestamp string to integer
    let timestamp_secs = timestamp_str.trim().parse::<i64>()
        .map_err(|_| TimestampError::InvalidFormat {
            timestamp: timestamp_str.to_string(),
        })?;
    
    // Validate timestamp is within reasonable range
    validate_timestamp_range(timestamp_secs, timestamp_str)?;
    
    // Convert to SystemTime
    let system_time = if timestamp_secs >= 0 {
        UNIX_EPOCH + std::time::Duration::from_secs(timestamp_secs as u64)
    } else {
        // Handle negative timestamps (before 1970)
        UNIX_EPOCH - std::time::Duration::from_secs((-timestamp_secs) as u64)
    };
    
    debug!("Successfully converted timestamp {} to SystemTime", timestamp_str);
    Ok(system_time)
}

/// Validate timestamp is within reasonable range
/// 
/// Ensures the timestamp is within acceptable bounds for file system operations.
/// 
/// # Arguments
/// * `timestamp_secs` - Unix timestamp in seconds
/// * `timestamp_str` - Original string for error reporting
/// 
/// # Returns
/// * `Ok(())` - Timestamp is valid
/// * `Err(TimestampError)` - Timestamp is out of range
fn validate_timestamp_range(timestamp_secs: i64, timestamp_str: &str) -> Result<(), TimestampError> {
    // Define reasonable bounds for timestamps
    // January 1, 1900 (approximate lower bound)
    const MIN_TIMESTAMP: i64 = -2208988800;
    // January 1, 2100 (approximate upper bound)
    const MAX_TIMESTAMP: i64 = 4102444800;
    
    if timestamp_secs < MIN_TIMESTAMP || timestamp_secs > MAX_TIMESTAMP {
        warn!("Timestamp {} is outside reasonable range", timestamp_str);
        return Err(TimestampError::OutOfRange {
            timestamp: timestamp_str.to_string(),
        });
    }
    
    Ok(())
}

/// Extract timestamp from PhotoMetadata with fallback logic
/// 
/// Attempts to extract the best available timestamp from metadata,
/// using photoTakenTime as primary and creationTime as fallback.
/// 
/// # Arguments
/// * `metadata` - The parsed metadata
/// 
/// # Returns
/// * `Ok(SystemTime)` - Successfully extracted and converted timestamp
/// * `Err(AppError)` - No valid timestamp found
pub fn extract_timestamp(metadata: &PhotoMetadata) -> AppResult<SystemTime> {
    debug!("Extracting timestamp from metadata for: {}", metadata.title);
    
    // Try photoTakenTime first (primary timestamp)
    match convert_timestamp(&metadata.photo_taken_time.timestamp) {
        Ok(system_time) => {
            debug!("Using photoTakenTime: {}", metadata.photo_taken_time.formatted);
            return Ok(system_time);
        }
        Err(e) => {
            warn!("photoTakenTime conversion failed: {}", e);
        }
    }
    
    // Fallback to creationTime if available
    if let Some(ref creation_time) = metadata.creation_time {
        match convert_timestamp(&creation_time.timestamp) {
            Ok(system_time) => {
                warn!("Using creationTime as fallback: {}", creation_time.formatted);
                return Ok(system_time);
            }
            Err(e) => {
                warn!("creationTime conversion also failed: {}", e);
            }
        }
    }
    
    // No valid timestamp found
    error!("No valid timestamp found in metadata for: {}", metadata.title);
    Err(TimestampError::ConversionFailed {
        timestamp: metadata.photo_taken_time.timestamp.clone(),
    }.into())
}

/// Validate timezone considerations and provide UTC handling
/// 
/// Google Photos timestamps are typically in UTC, but this function
/// provides a place to handle timezone conversions if needed in the future.
/// 
/// # Arguments
/// * `system_time` - The converted SystemTime
/// * `formatted_time` - Human-readable time string for reference
/// 
/// # Returns
/// * `Ok(SystemTime)` - Validated timestamp (currently just passes through)
/// * `Err(AppError)` - Timezone validation failed
pub fn handle_timezone(system_time: SystemTime, formatted_time: &str) -> AppResult<SystemTime> {
    debug!("Handling timezone for: {}", formatted_time);
    
    // Google Photos timestamps are in UTC, so no conversion needed currently
    // This function provides a place for future timezone handling if needed
    
    // Validate the timestamp makes sense (basic sanity check)
    match system_time.duration_since(UNIX_EPOCH) {
        Ok(_) => {
            debug!("Timestamp validation passed");
            Ok(system_time)
        }
        Err(_) => {
            // This is a pre-1970 timestamp, which is valid but less common
            debug!("Pre-1970 timestamp detected: {}", formatted_time);
            Ok(system_time)
        }
    }
}

/// Get the corresponding media file path from a metadata file path
/// 
/// Generates the corresponding media file path by removing the metadata suffix
/// and validates the resulting path structure.
/// 
/// # Arguments
/// * `metadata_path` - Path to the .supplemental-metadata.json file
/// 
/// # Returns
/// * `Ok(PathBuf)` - Path to the corresponding media file
/// * `Err(AppError)` - Path manipulation or validation failed
/// 
/// # Requirements
/// Addresses requirements 4.1, 4.3 for media file path resolution
pub fn get_corresponding_media_file(metadata_path: &Path) -> AppResult<PathBuf> {
    debug!("Resolving media file path for: {}", metadata_path.display());
    
    let path_str = metadata_path.to_string_lossy();
    
    // Check if the path ends with the expected suffix
    if !path_str.ends_with(".supplemental-metadata.json") {
        return Err(PathValidationError::InvalidFormat {
            path: path_str.to_string(),
        }.into());
    }
    
    // Remove the suffix to get the media file path
    let media_path_str = path_str.strip_suffix(".supplemental-metadata.json")
        .ok_or_else(|| PathValidationError::InvalidFormat {
            path: path_str.to_string(),
        })?;
    
    let media_path = PathBuf::from(media_path_str);
    
    // Validate that the resulting path is reasonable
    if media_path.as_os_str().is_empty() {
        return Err(PathValidationError::InvalidFormat {
            path: media_path.display().to_string(),
        }.into());
    }
    
    // Additional validation for path manipulation edge cases
    validate_media_file_path(&media_path)?;
    
    debug!("Resolved media file path: {}", media_path.display());
    Ok(media_path)
}

/// Validate media file path for edge cases and security
/// 
/// Performs additional validation on the resolved media file path
/// to handle edge cases and prevent path traversal issues.
/// 
/// # Arguments
/// * `media_path` - The resolved media file path
/// 
/// # Returns
/// * `Ok(())` - Path is valid
/// * `Err(PathValidationError)` - Path validation failed
fn validate_media_file_path(media_path: &Path) -> Result<(), PathValidationError> {
    let path_str = media_path.to_string_lossy();
    
    // Check for path traversal attempts
    if path_str.contains("..") {
        warn!("Potential path traversal detected: {}", path_str);
        return Err(PathValidationError::InvalidFormat {
            path: path_str.to_string(),
        });
    }
    
    // Validate path length is reasonable
    if path_str.len() > 4096 {
        return Err(PathValidationError::TooLong {
            path: path_str.to_string(),
        });
    }
    
    // Check for valid file extension (basic validation)
    if let Some(extension) = media_path.extension() {
        let ext_str = extension.to_string_lossy().to_lowercase();
        if !is_supported_media_extension(&ext_str) {
            warn!("Unusual file extension detected: {}", ext_str);
            // Don't fail here, just warn - Google Photos might have various formats
        }
    }
    
    Ok(())
}

/// Check if file extension is a commonly supported media format
/// 
/// # Arguments
/// * `extension` - File extension (lowercase)
/// 
/// # Returns
/// * `bool` - True if extension is commonly supported
fn is_supported_media_extension(extension: &str) -> bool {
    matches!(extension, 
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" |
        "webp" | "heic" | "heif" | "raw" | "cr2" | "nef" | "arw" |
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" | "3gp" |
        "wmv" | "flv" | "mpg" | "mpeg" | "m2v" | "mts" | "m2ts"
    )
}

/// Validate media file existence before processing
/// 
/// Checks if the corresponding media file exists and is accessible
/// before attempting to update its timestamps.
/// 
/// # Arguments
/// * `media_path` - Path to the media file
/// 
/// # Returns
/// * `Ok(())` - Media file exists and is accessible
/// * `Err(AppError)` - Media file validation failed
pub fn validate_media_file_exists(media_path: &Path) -> AppResult<()> {
    debug!("Validating media file existence: {}", media_path.display());
    
    // Check if file exists
    if !media_path.exists() {
        warn!("Media file not found: {}", media_path.display());
        return Err(crate::error::UpdateError::FileNotFound {
            path: media_path.display().to_string(),
        }.into());
    }
    
    // Check if it's actually a file (not a directory)
    if !media_path.is_file() {
        warn!("Media path is not a file: {}", media_path.display());
        return Err(PathValidationError::InvalidFormat {
            path: media_path.display().to_string(),
        }.into());
    }
    
    // Check basic read access
    match fs::metadata(media_path) {
        Ok(metadata) => {
            debug!("Media file validated - size: {} bytes", metadata.len());
            Ok(())
        }
        Err(err) => {
            error!("Cannot access media file {}: {}", media_path.display(), err);
            match err.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    Err(crate::error::UpdateError::PermissionDenied {
                        path: media_path.display().to_string(),
                    }.into())
                }
                _ => {
                    Err(crate::error::UpdateError::FilesystemError {
                        path: media_path.display().to_string(),
                    }.into())
                }
            }
        }
    }
}

/// Resolve and validate complete media file processing
/// 
/// Combines path resolution and validation into a single operation
/// for convenient use in the main processing workflow.
/// 
/// # Arguments
/// * `metadata_path` - Path to the metadata file
/// 
/// # Returns
/// * `Ok(PathBuf)` - Validated media file path ready for processing
/// * `Err(AppError)` - Resolution or validation failed
pub fn resolve_and_validate_media_file(metadata_path: &Path) -> AppResult<PathBuf> {
    debug!("Resolving and validating media file for: {}", metadata_path.display());
    
    // Get the corresponding media file path
    let media_path = get_corresponding_media_file(metadata_path)?;
    
    // Validate the media file exists and is accessible
    validate_media_file_exists(&media_path)?;
    
    debug!("Successfully resolved and validated media file: {}", media_path.display());
    Ok(media_path)
}

/// Validate metadata file path format
pub fn validate_metadata_path(path: &Path) -> MetadataResult<()> {
    let path_str = path.to_string_lossy();
    
    if !path_str.ends_with(".supplemental-metadata.json") {
        return Err(MetadataError::UnsupportedVersion {
            path: path_str.to_string(),
        });
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_parse_valid_metadata() {
        let temp_dir = TempDir::new().unwrap();
        let metadata_path = temp_dir.path().join("test.jpg.supplemental-metadata.json");
        
        let metadata_content = r#"{
            "title": "test.jpg",
            "description": "Test photo",
            "imageViews": "5",
            "creationTime": {
                "timestamp": "1202652029",
                "formatted": "Feb 10, 2008, 2:00:29 PM UTC"
            },
            "photoTakenTime": {
                "timestamp": "1201976267",
                "formatted": "Feb 2, 2008, 6:17:47 PM UTC"
            }
        }"#;
        
        fs::write(&metadata_path, metadata_content).unwrap();
        
        let result = parse_metadata_file(&metadata_path);
        assert!(result.is_ok());
        
        let metadata = result.unwrap();
        assert_eq!(metadata.title, "test.jpg");
        assert_eq!(metadata.photo_taken_time.timestamp, "1201976267");
    }

    #[test]
    fn test_parse_invalid_json() {
        let temp_dir = TempDir::new().unwrap();
        let metadata_path = temp_dir.path().join("invalid.jpg.supplemental-metadata.json");
        
        let invalid_json = r#"{ "title": "test.jpg", "invalid": }"#;
        fs::write(&metadata_path, invalid_json).unwrap();
        
        let result = parse_metadata_file(&metadata_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_empty_file() {
        let temp_dir = TempDir::new().unwrap();
        let metadata_path = temp_dir.path().join("empty.jpg.supplemental-metadata.json");
        
        fs::write(&metadata_path, "").unwrap();
        
        let result = parse_metadata_file(&metadata_path);
        assert!(result.is_err());
    }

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
    fn test_convert_timestamp_empty() {
        let result = convert_timestamp("");
        assert!(result.is_err());
    }

    #[test]
    fn test_convert_timestamp_out_of_range() {
        // Test with timestamp far in the future
        let result = convert_timestamp("9999999999999");
        assert!(result.is_err());
    }

    #[test]
    fn test_get_corresponding_media_file() {
        let metadata_path = Path::new("test.jpg.supplemental-metadata.json");
        let result = get_corresponding_media_file(metadata_path);
        assert!(result.is_ok());
        
        let media_path = result.unwrap();
        assert_eq!(media_path, Path::new("test.jpg"));
    }

    #[test]
    fn test_get_corresponding_media_file_invalid_suffix() {
        let metadata_path = Path::new("test.jpg");
        let result = get_corresponding_media_file(metadata_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_timestamp_with_photo_taken_time() {
        let metadata = PhotoMetadata {
            title: "test.jpg".to_string(),
            description: None,
            image_views: None,
            photo_taken_time: PhotoTakenTime {
                timestamp: "1201976267".to_string(),
                formatted: "Feb 2, 2008, 6:17:47 PM UTC".to_string(),
            },
            creation_time: None,
            geo_data: None,
            url: None,
        };
        
        let result = extract_timestamp(&metadata);
        assert!(result.is_ok());
    }

    #[test]
    fn test_extract_timestamp_with_fallback() {
        let metadata = PhotoMetadata {
            title: "test.jpg".to_string(),
            description: None,
            image_views: None,
            photo_taken_time: PhotoTakenTime {
                timestamp: "invalid".to_string(),
                formatted: "Invalid".to_string(),
            },
            creation_time: Some(PhotoTakenTime {
                timestamp: "1201976267".to_string(),
                formatted: "Feb 2, 2008, 6:17:47 PM UTC".to_string(),
            }),
            geo_data: None,
            url: None,
        };
        
        let result = extract_timestamp(&metadata);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_metadata_path_valid() {
        let path = Path::new("test.jpg.supplemental-metadata.json");
        let result = validate_metadata_path(path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_validate_metadata_path_invalid() {
        let path = Path::new("test.jpg");
        let result = validate_metadata_path(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_media_file_exists_nonexistent() {
        let path = Path::new("/nonexistent/file.jpg");
        let result = validate_media_file_exists(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_is_supported_media_extension() {
        assert!(is_supported_media_extension("jpg"));
        assert!(is_supported_media_extension("png"));
        assert!(is_supported_media_extension("mp4"));
        assert!(!is_supported_media_extension("txt"));
        assert!(!is_supported_media_extension("exe"));
    }
}