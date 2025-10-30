//! Tests using the test fixtures to verify metadata parsing with various scenarios

use std::fs;
use std::path::Path;
use tempfile::TempDir;
use google_photos_timestamp_updater_rust::metadata;

#[test]
fn test_parse_sample_metadata_fixture() {
    let fixture_path = Path::new("test_fixtures/sample_metadata.json");
    
    // Copy fixture to temp location with proper suffix
    let temp_dir = TempDir::new().unwrap();
    let metadata_path = temp_dir.path().join("sample_photo.jpg.supplemental-metadata.json");
    
    let fixture_content = fs::read_to_string(fixture_path).unwrap();
    fs::write(&metadata_path, fixture_content).unwrap();
    
    let result = metadata::parse_metadata_file(&metadata_path);
    assert!(result.is_ok());
    
    let parsed_metadata = result.unwrap();
    assert_eq!(parsed_metadata.title, "sample_photo.jpg");
    assert_eq!(parsed_metadata.photo_taken_time.timestamp, "1571673729");
    assert_eq!(parsed_metadata.photo_taken_time.formatted, "Oct 21, 2019, 7:08:49 PM UTC");
}

#[test]
fn test_parse_corrupted_metadata_fixture() {
    let fixture_path = Path::new("test_fixtures/corrupted_metadata.json");
    
    // Copy fixture to temp location with proper suffix
    let temp_dir = TempDir::new().unwrap();
    let metadata_path = temp_dir.path().join("corrupted.jpg.supplemental-metadata.json");
    
    let fixture_content = fs::read_to_string(fixture_path).unwrap();
    fs::write(&metadata_path, fixture_content).unwrap();
    
    let result = metadata::parse_metadata_file(&metadata_path);
    assert!(result.is_err());
}

#[test]
fn test_parse_missing_photo_taken_time_fixture() {
    let fixture_path = Path::new("test_fixtures/invalid_metadata_missing_photo_taken_time.json");
    
    // Copy fixture to temp location with proper suffix
    let temp_dir = TempDir::new().unwrap();
    let metadata_path = temp_dir.path().join("missing_timestamp.jpg.supplemental-metadata.json");
    
    let fixture_content = fs::read_to_string(fixture_path).unwrap();
    fs::write(&metadata_path, fixture_content).unwrap();
    
    let result = metadata::parse_metadata_file(&metadata_path);
    assert!(result.is_err());
}

#[test]
fn test_parse_malformed_timestamp_fixture() {
    let fixture_path = Path::new("test_fixtures/invalid_metadata_malformed_timestamp.json");
    
    // Copy fixture to temp location with proper suffix
    let temp_dir = TempDir::new().unwrap();
    let metadata_path = temp_dir.path().join("malformed.jpg.supplemental-metadata.json");
    
    let fixture_content = fs::read_to_string(fixture_path).unwrap();
    fs::write(&metadata_path, fixture_content).unwrap();
    
    let result = metadata::parse_metadata_file(&metadata_path);
    assert!(result.is_err());
}

#[test]
fn test_parse_empty_metadata_fixture() {
    let temp_dir = TempDir::new().unwrap();
    let metadata_path = temp_dir.path().join("empty.jpg.supplemental-metadata.json");
    
    // Create empty file
    fs::write(&metadata_path, "").unwrap();
    
    let result = metadata::parse_metadata_file(&metadata_path);
    assert!(result.is_err());
}

#[test]
fn test_fallback_timestamp_extraction() {
    let temp_dir = TempDir::new().unwrap();
    let metadata_path = temp_dir.path().join("fallback.jpg.supplemental-metadata.json");
    
    let fixture_content = fs::read_to_string("test_fixtures/metadata_with_fallback.json").unwrap();
    fs::write(&metadata_path, fixture_content).unwrap();
    
    let result = metadata::parse_metadata_file(&metadata_path);
    // This should fail because photoTakenTime is invalid and validation checks for numeric timestamps
    assert!(result.is_err());
}

#[test]
fn test_corresponding_media_file_resolution() {
    let test_cases = vec![
        ("photo.jpg.supplemental-metadata.json", "photo.jpg"),
        ("IMG_1234.HEIC.supplemental-metadata.json", "IMG_1234.HEIC"),
        ("video.mp4.supplemental-metadata.json", "video.mp4"),
        ("nested/path/image.png.supplemental-metadata.json", "nested/path/image.png"),
    ];
    
    for (metadata_file, expected_media_file) in test_cases {
        let metadata_path = Path::new(metadata_file);
        let result = metadata::get_corresponding_media_file(metadata_path);
        
        assert!(result.is_ok());
        let media_path = result.unwrap();
        assert_eq!(media_path, Path::new(expected_media_file));
    }
}

#[test]
fn test_timestamp_conversion_edge_cases() {
    let test_cases = vec![
        ("0", true),           // Unix epoch
        ("1571673729", true),  // Valid timestamp from fixtures
        ("946684800", true),   // Year 2000
        ("-1", true),          // Negative timestamp (before 1970) - actually supported
        ("99999999999", false), // Far future timestamp
        ("", false),           // Empty string
        ("abc", false),        // Non-numeric
        ("123.456", false),    // Decimal number
    ];
    
    for (timestamp_str, should_succeed) in test_cases {
        let result = metadata::convert_timestamp(timestamp_str);
        
        if should_succeed {
            assert!(result.is_ok(), "Expected timestamp '{}' to succeed", timestamp_str);
        } else {
            assert!(result.is_err(), "Expected timestamp '{}' to fail", timestamp_str);
        }
    }
}