//! Integration tests for the Google Photos Timestamp Updater
//! 
//! These tests verify the complete functionality of the application
//! using real file system operations and sample data.

use std::fs;
use std::path::Path;
use std::time::SystemTime;
use tempfile::TempDir;
use assert_cmd::Command;
use predicates::prelude::*;
use google_photos_timestamp_updater_rust::{cli, metadata, updater, scanner};

#[test]
fn test_end_to_end_processing() {
    // Create temporary directory structure
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create sample metadata file
    let metadata_content = r#"{
        "title": "test_photo.jpg",
        "description": "Test photo for integration testing",
        "imageViews": "1",
        "creationTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        },
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    let metadata_path = root_path.join("test_photo.jpg.supplemental-metadata.json");
    fs::write(&metadata_path, metadata_content).unwrap();
    
    // Create corresponding media file
    let media_path = root_path.join("test_photo.jpg");
    fs::write(&media_path, "fake image data").unwrap();
    
    // Test CLI validation
    let cli_result = cli::validate_path(&root_path.to_path_buf());
    assert!(cli_result.is_ok());
    
    // Test directory scanning
    let scan_result = scanner::scan_directory(root_path);
    assert!(scan_result.is_ok());
    
    let scan_results = scan_result.unwrap();
    assert_eq!(scan_results.metadata_files.len(), 1);
    assert_eq!(scan_results.media_files.len(), 1);
    assert_eq!(scan_results.orphaned_media.len(), 0);
    
    // Test metadata parsing
    let metadata_result = metadata::parse_metadata_file(&metadata_path);
    assert!(metadata_result.is_ok());
    
    let parsed_metadata = metadata_result.unwrap();
    assert_eq!(parsed_metadata.title, "test_photo.jpg");
    
    // Test timestamp extraction
    let timestamp_result = metadata::extract_timestamp(&parsed_metadata);
    assert!(timestamp_result.is_ok());
    
    // Test file timestamp update
    let update_result = updater::update_file_timestamps_cross_platform(&media_path, timestamp_result.unwrap());
    assert!(update_result.is_ok());
}

#[test]
fn test_orphaned_media_detection() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create metadata file
    let metadata_content = r#"{
        "title": "photo_with_metadata.jpg",
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    let metadata_path = root_path.join("photo_with_metadata.jpg.supplemental-metadata.json");
    fs::write(&metadata_path, metadata_content).unwrap();
    
    // Create corresponding media file
    let media_with_metadata = root_path.join("photo_with_metadata.jpg");
    fs::write(&media_with_metadata, "image data").unwrap();
    
    // Create orphaned media file (no corresponding metadata)
    let orphaned_media = root_path.join("orphaned_photo.jpg");
    fs::write(&orphaned_media, "orphaned image data").unwrap();
    
    // Scan directory
    let scan_result = scanner::scan_directory(root_path).unwrap();
    
    // Verify results
    assert_eq!(scan_result.metadata_files.len(), 1);
    assert_eq!(scan_result.media_files.len(), 2);
    assert_eq!(scan_result.orphaned_media.len(), 1);
    assert!(scan_result.orphaned_media.contains(&orphaned_media));
}

#[test]
fn test_error_recovery_with_mixed_files() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create valid metadata and media file
    let valid_metadata = r#"{
        "title": "valid_photo.jpg",
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    let valid_metadata_path = root_path.join("valid_photo.jpg.supplemental-metadata.json");
    fs::write(&valid_metadata_path, valid_metadata).unwrap();
    
    let valid_media_path = root_path.join("valid_photo.jpg");
    fs::write(&valid_media_path, "valid image").unwrap();
    
    // Create invalid metadata file
    let invalid_metadata = r#"{ "title": "invalid.jpg", "invalid": }"#;
    let invalid_metadata_path = root_path.join("invalid_photo.jpg.supplemental-metadata.json");
    fs::write(&invalid_metadata_path, invalid_metadata).unwrap();
    
    // Scan directory (should succeed despite invalid metadata)
    let scan_result = scanner::scan_directory(root_path);
    assert!(scan_result.is_ok());
    
    let scan_results = scan_result.unwrap();
    assert_eq!(scan_results.metadata_files.len(), 2);
    
    // Test processing valid metadata (should succeed)
    let valid_parse_result = metadata::parse_metadata_file(&valid_metadata_path);
    assert!(valid_parse_result.is_ok());
    
    // Test processing invalid metadata (should fail gracefully)
    let invalid_parse_result = metadata::parse_metadata_file(&invalid_metadata_path);
    assert!(invalid_parse_result.is_err());
}

#[test]
fn test_nested_directory_structure() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create nested directory structure
    let nested_dir = root_path.join("Photos").join("2019").join("October");
    fs::create_dir_all(&nested_dir).unwrap();
    
    // Create metadata and media files in nested directory
    let metadata_content = r#"{
        "title": "nested_photo.jpg",
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    let nested_metadata_path = nested_dir.join("nested_photo.jpg.supplemental-metadata.json");
    fs::write(&nested_metadata_path, metadata_content).unwrap();
    
    let nested_media_path = nested_dir.join("nested_photo.jpg");
    fs::write(&nested_media_path, "nested image").unwrap();
    
    // Scan from root (should find nested files)
    let scan_result = scanner::scan_directory(root_path).unwrap();
    
    assert_eq!(scan_result.metadata_files.len(), 1);
    assert_eq!(scan_result.media_files.len(), 1);
    assert!(scan_result.metadata_files.contains(&nested_metadata_path));
    assert!(scan_result.media_files.contains(&nested_media_path));
}

// ============================================================================
// End-to-End CLI Tests using assert_cmd
// ============================================================================

#[test]
fn test_cli_success_with_valid_export_structure() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create realistic Google Photos export structure
    create_sample_google_photos_export(root_path);
    
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Processing completed successfully"))
        .stderr(predicate::str::is_empty());
}

#[test]
fn test_cli_error_missing_folder_argument() {
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Usage:"))
        .stderr(predicate::str::contains("FOLDER_PATH"));
}

#[test]
fn test_cli_error_nonexistent_directory() {
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg("/nonexistent/directory/path");
    
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("does not exist"));
}

#[test]
fn test_cli_error_file_instead_of_directory() {
    let temp_dir = TempDir::new().unwrap();
    let file_path = temp_dir.path().join("not_a_directory.txt");
    fs::write(&file_path, "test content").unwrap();
    
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(file_path.to_str().unwrap());
    
    cmd.assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("not a directory"));
}

#[test]
fn test_cli_with_complex_google_photos_structure() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create complex nested structure similar to real Google Photos export
    create_complex_google_photos_export(root_path);
    
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("metadata files"))
        .stdout(predicate::str::contains("Processing completed"));
}

#[test]
fn test_cli_with_corrupted_metadata_files() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create mix of valid and corrupted metadata files
    create_export_with_corrupted_metadata(root_path);
    
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    
    // Should complete with warnings but not fail completely
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Processing completed"));
}

#[test]
fn test_cli_with_missing_media_files() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create metadata files without corresponding media files
    create_export_with_missing_media(root_path);
    
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Processing completed"));
}

// ============================================================================
// File Timestamp Verification Tests
// ============================================================================

#[test]
fn test_actual_timestamp_modification() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create test files with known timestamps
    let test_timestamp = "1571673729"; // Oct 21, 2019, 7:08:49 PM UTC
    let expected_time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1571673729);
    
    let metadata_content = format!(r#"{{
        "title": "timestamp_test.jpg",
        "photoTakenTime": {{
            "timestamp": "{}",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }}
    }}"#, test_timestamp);
    
    let metadata_path = root_path.join("timestamp_test.jpg.supplemental-metadata.json");
    let media_path = root_path.join("timestamp_test.jpg");
    
    fs::write(&metadata_path, metadata_content).unwrap();
    fs::write(&media_path, "test image data").unwrap();
    
    // Run the CLI tool
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    cmd.assert().success();
    
    // Verify the file timestamps were actually updated
    let file_metadata = fs::metadata(&media_path).unwrap();
    let modified_time = file_metadata.modified().unwrap();
    
    // Allow for small differences due to filesystem precision
    let time_diff = if modified_time > expected_time {
        modified_time.duration_since(expected_time).unwrap()
    } else {
        expected_time.duration_since(modified_time).unwrap()
    };
    
    assert!(time_diff.as_secs() <= 1, "Timestamp difference too large: {:?}", time_diff);
}

#[test]
fn test_multiple_files_timestamp_updates() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create multiple test files with different timestamps
    let test_cases = vec![
        ("photo1.jpg", "1571673729", "Oct 21, 2019"),
        ("photo2.jpg", "1609459200", "Jan 1, 2021"),
        ("photo3.jpg", "1640995200", "Jan 1, 2022"),
    ];
    
    for (filename, timestamp, _date_str) in &test_cases {
        let metadata_content = format!(r#"{{
            "title": "{}",
            "photoTakenTime": {{
                "timestamp": "{}",
                "formatted": "{} 12:00:00 AM UTC"
            }}
        }}"#, filename, timestamp, _date_str);
        
        let metadata_path = root_path.join(format!("{}.supplemental-metadata.json", filename));
        let media_path = root_path.join(filename);
        
        fs::write(&metadata_path, metadata_content).unwrap();
        fs::write(&media_path, format!("test data for {}", filename)).unwrap();
    }
    
    // Run the CLI tool
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    cmd.assert().success();
    
    // Verify all files were processed
    for (filename, timestamp_str, _) in &test_cases {
        let media_path = root_path.join(filename);
        let file_metadata = fs::metadata(&media_path).unwrap();
        let modified_time = file_metadata.modified().unwrap();
        
        let expected_timestamp: u64 = timestamp_str.parse().unwrap();
        let expected_time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(expected_timestamp);
        
        let time_diff = if modified_time > expected_time {
            modified_time.duration_since(expected_time).unwrap()
        } else {
            expected_time.duration_since(modified_time).unwrap()
        };
        
        assert!(time_diff.as_secs() <= 1, "File {} timestamp not updated correctly", filename);
    }
}

// ============================================================================
// Error Scenario Tests
// ============================================================================

#[test]
fn test_permission_denied_scenario() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create a directory structure
    create_sample_google_photos_export(root_path);
    
    // On Unix systems, we could test permission scenarios
    // For cross-platform compatibility, we'll test with read-only files
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        
        let media_path = root_path.join("test_photo.jpg");
        if media_path.exists() {
            let mut perms = fs::metadata(&media_path).unwrap().permissions();
            perms.set_mode(0o444); // Read-only
            fs::set_permissions(&media_path, perms).unwrap();
            
            let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
            cmd.arg(root_path.to_str().unwrap());
            
            // Should complete but with warnings about permission issues
            cmd.assert()
                .success(); // The tool should handle permission errors gracefully
        }
    }
}

#[test]
fn test_malformed_json_recovery() {
    let temp_dir = TempDir::new().unwrap();
    let root_path = temp_dir.path();
    
    // Create valid file
    let valid_metadata = r#"{
        "title": "valid_photo.jpg",
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    fs::write(root_path.join("valid_photo.jpg.supplemental-metadata.json"), valid_metadata).unwrap();
    fs::write(root_path.join("valid_photo.jpg"), "valid image").unwrap();
    
    // Create malformed JSON files
    let malformed_cases = vec![
        ("incomplete.jpg.supplemental-metadata.json", r#"{ "title": "incomplete.jpg""#),
        ("invalid_syntax.jpg.supplemental-metadata.json", r#"{ "title": "invalid", }"#),
        ("missing_timestamp.jpg.supplemental-metadata.json", r#"{ "title": "missing.jpg" }"#),
        ("empty.jpg.supplemental-metadata.json", ""),
    ];
    
    for (filename, content) in malformed_cases {
        fs::write(root_path.join(filename), content).unwrap();
    }
    
    let mut cmd = Command::cargo_bin("google-photos-timestamp-updater-rust").unwrap();
    cmd.arg(root_path.to_str().unwrap());
    
    // Should complete successfully despite malformed files
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Processing completed"));
}

// ============================================================================
// Helper Functions for Test Data Creation
// ============================================================================

fn create_sample_google_photos_export(root_path: &Path) {
    let metadata_content = r#"{
        "title": "test_photo.jpg",
        "description": "Sample photo for testing",
        "imageViews": "1",
        "creationTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        },
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        },
        "geoData": {
            "latitude": 37.7749,
            "longitude": -122.4194,
            "altitude": 0.0,
            "latitudeSpan": 0.0,
            "longitudeSpan": 0.0
        }
    }"#;
    
    fs::write(root_path.join("test_photo.jpg.supplemental-metadata.json"), metadata_content).unwrap();
    fs::write(root_path.join("test_photo.jpg"), "fake image data").unwrap();
}

fn create_complex_google_photos_export(root_path: &Path) {
    // Create nested directory structure like real Google Photos export
    let albums_dir = root_path.join("Albums").join("Family Photos");
    let photos_dir = root_path.join("Photos from 2019");
    let takeout_dir = root_path.join("Takeout").join("Google Photos");
    
    fs::create_dir_all(&albums_dir).unwrap();
    fs::create_dir_all(&photos_dir).unwrap();
    fs::create_dir_all(&takeout_dir).unwrap();
    
    // Create files in different directories
    let test_files = vec![
        (albums_dir.join("family_photo.jpg"), "1571673729"),
        (photos_dir.join("vacation_pic.jpg"), "1577836800"),
        (takeout_dir.join("screenshot.png"), "1609459200"),
    ];
    
    for (media_path, timestamp) in test_files {
        let metadata_content = format!(r#"{{
            "title": "{}",
            "photoTakenTime": {{
                "timestamp": "{}",
                "formatted": "Test Date"
            }}
        }}"#, media_path.file_name().unwrap().to_str().unwrap(), timestamp);
        
        let metadata_path = media_path.with_extension("jpg.supplemental-metadata.json");
        
        fs::write(&metadata_path, metadata_content).unwrap();
        fs::write(&media_path, "test image data").unwrap();
    }
}

fn create_export_with_corrupted_metadata(root_path: &Path) {
    // Create one valid file
    let valid_metadata = r#"{
        "title": "valid.jpg",
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    fs::write(root_path.join("valid.jpg.supplemental-metadata.json"), valid_metadata).unwrap();
    fs::write(root_path.join("valid.jpg"), "valid image").unwrap();
    
    // Create corrupted files
    fs::write(root_path.join("corrupted1.jpg.supplemental-metadata.json"), "not json").unwrap();
    fs::write(root_path.join("corrupted2.jpg.supplemental-metadata.json"), r#"{"incomplete":"#).unwrap();
    fs::write(root_path.join("corrupted3.jpg.supplemental-metadata.json"), "").unwrap();
}

fn create_export_with_missing_media(root_path: &Path) {
    // Create metadata files without corresponding media files
    let metadata_content = r#"{
        "title": "missing_media.jpg",
        "photoTakenTime": {
            "timestamp": "1571673729",
            "formatted": "Oct 21, 2019, 7:08:49 PM UTC"
        }
    }"#;
    
    fs::write(root_path.join("missing_media.jpg.supplemental-metadata.json"), metadata_content).unwrap();
    // Intentionally not creating the corresponding .jpg file
    
    // Create another metadata file with media file
    fs::write(root_path.join("existing_media.jpg.supplemental-metadata.json"), metadata_content).unwrap();
    fs::write(root_path.join("existing_media.jpg"), "image data").unwrap();
}