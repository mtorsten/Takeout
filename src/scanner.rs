//! File scanning and discovery module
//! 
//! This module provides functionality to recursively scan directories for Google Photos
//! metadata files and corresponding media files. It identifies orphaned media files
//! that don't have corresponding metadata.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use log::{info, warn, debug};
use crate::error::{AppResult, ScanError, ScanResult as ScanResultType, ResultExt};

/// Result of scanning a directory for metadata and media files
#[derive(Debug, Clone)]
pub struct ScanResult {
    /// List of found metadata files (.supplemental-metadata.json)
    pub metadata_files: Vec<PathBuf>,
    /// List of all media files found
    pub media_files: Vec<PathBuf>,
    /// List of media files without corresponding metadata
    pub orphaned_media: Vec<PathBuf>,
}

/// Recursively scan directory for metadata and media files
/// 
/// This function traverses the directory structure recursively to find:
/// - .supplemental-metadata.json files (metadata files)
/// - All other files (potential media files)
/// - Orphaned media files (media without corresponding metadata)
pub fn scan_directory(root_path: &Path) -> AppResult<ScanResult> {
    info!("Starting recursive directory scan of: {}", root_path.display());
    
    let mut metadata_files = Vec::new();
    let mut all_files = Vec::new();
    let mut total_entries = 0;
    let mut directories_scanned = 0;
    
    // Perform recursive directory traversal
    for entry in WalkDir::new(root_path)
        .follow_links(false)
        .into_iter()
    {
        let entry = entry.map_err(|err| {
            let scan_error = ScanError::from_walkdir_error(&err);
            warn!("Error during directory traversal: {}", scan_error);
            scan_error
        })?;
        
        total_entries += 1;
        
        // Count directories for progress reporting
        if entry.file_type().is_dir() {
            directories_scanned += 1;
            debug!("Scanning directory: {}", entry.path().display());
            continue;
        }
        
        let path = entry.path().to_path_buf();
        let path_str = path.to_string_lossy();
        
        // Collect metadata files
        if path_str.ends_with(".supplemental-metadata.json") {
            debug!("Found metadata file: {}", path.display());
            metadata_files.push(path);
        } else {
            // Collect all other files as potential media files
            all_files.push(path);
        }
        
        // Log progress for large directories
        if total_entries % 1000 == 0 {
            info!("Scanned {} entries, found {} metadata files so far", 
                  total_entries, metadata_files.len());
        }
    }
    
    info!("Directory scan completed: {} entries processed, {} directories scanned", 
          total_entries, directories_scanned);
    info!("Found {} metadata files and {} other files", 
          metadata_files.len(), all_files.len());
    
    // Check if we found any metadata files
    if metadata_files.is_empty() {
        warn!("No metadata files found in directory: {}", root_path.display());
        return Err(ScanError::NoMetadataFiles {
            path: root_path.display().to_string(),
        }.into());
    }
    
    // Filter media files (exclude system files, logs, etc.)
    let media_files = filter_media_files(all_files);
    
    // Identify orphaned media files
    info!("Analyzing files for orphaned media detection...");
    let orphaned_media = find_orphaned_media(&metadata_files, &media_files)?;
    
    // Log orphaned media files with detailed warnings
    log_orphaned_media_files(&orphaned_media);
    
    info!("Scan analysis complete: {} media files, {} orphaned media files", 
          media_files.len(), orphaned_media.len());
    
    let result = ScanResult {
        metadata_files,
        media_files,
        orphaned_media,
    };
    
    // Validate and log warnings about the scan results
    validate_scan_results(&result)?;
    
    Ok(result)
}

/// Find media files that don't have corresponding metadata files
/// 
/// This function compares all potential media files against the expected media files
/// derived from metadata files to identify orphaned media files.
fn find_orphaned_media(metadata_files: &[PathBuf], all_files: &[PathBuf]) -> AppResult<Vec<PathBuf>> {
    debug!("Analyzing {} metadata files to find expected media files", metadata_files.len());
    
    // Create a set of expected media file paths from metadata files
    let mut expected_media_paths = HashSet::new();
    let mut metadata_processing_errors = 0;
    
    for metadata_path in metadata_files {
        // Get corresponding media file path by removing the metadata suffix
        match crate::metadata::get_corresponding_media_file(metadata_path) {
            Ok(media_path) => {
                expected_media_paths.insert(media_path);
            }
            Err(e) => {
                warn!("Failed to determine media file path for metadata {}: {}", 
                      metadata_path.display(), e);
                metadata_processing_errors += 1;
            }
        }
    }
    
    if metadata_processing_errors > 0 {
        warn!("Encountered {} errors while processing metadata file paths", 
              metadata_processing_errors);
    }
    
    debug!("Expected {} media files based on metadata", expected_media_paths.len());
    
    // Find files that are potential media files but don't have metadata
    let orphaned: Vec<PathBuf> = all_files
        .iter()
        .filter(|file| {
            is_potential_media_file(file) && !expected_media_paths.contains(*file)
        })
        .cloned()
        .collect();
    
    if !orphaned.is_empty() {
        info!("Found {} orphaned media files (media files without corresponding metadata)", 
              orphaned.len());
        
        // Log first few orphaned files as examples
        for (i, orphaned_file) in orphaned.iter().take(5).enumerate() {
            warn!("Orphaned media file {}: {}", i + 1, orphaned_file.display());
        }
        
        if orphaned.len() > 5 {
            warn!("... and {} more orphaned media files", orphaned.len() - 5);
        }
    }
    
    Ok(orphaned)
}

/// Filter files to include only potential media files
fn filter_media_files(files: Vec<PathBuf>) -> Vec<PathBuf> {
    files
        .into_iter()
        .filter(|file| is_potential_media_file(file))
        .collect()
}

/// Check if a file is potentially a media file based on its extension
/// 
/// This function identifies common photo and video file extensions that are
/// typically found in Google Photos exports.
fn is_potential_media_file(path: &Path) -> bool {
    if let Some(extension) = path.extension() {
        let ext = extension.to_string_lossy().to_lowercase();
        matches!(
            ext.as_str(),
            // Common photo formats
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" |
            "webp" | "svg" |
            // Video formats
            "mp4" | "mov" | "avi" | "mkv" | "wmv" | "flv" | "webm" |
            "m4v" | "3gp" | "ogv" |
            // High-end photo formats
            "heic" | "heif" | "avif" |
            // RAW photo formats
            "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "orf" |
            "rw2" | "pef" | "srw" | "raf" | "3fr" | "fff" | "iiq" |
            "k25" | "kdc" | "mef" | "mos" | "mrw" | "nrw" | "ptx" |
            "r3d" | "rwl" | "rwz" | "x3f"
        )
    } else {
        // Files without extensions are not considered media files
        false
    }
}

/// Validate scan results and provide warnings for common issues
/// 
/// This function performs validation on the scan results and logs appropriate
/// warnings for orphaned media files and other potential issues.
pub fn validate_scan_results(results: &ScanResult) -> ScanResultType<()> {
    if results.metadata_files.is_empty() {
        return Err(ScanError::NoMetadataFiles {
            path: "scan results".to_string(),
        });
    }
    
    // Log detailed information about orphaned media files
    if !results.orphaned_media.is_empty() {
        warn!(
            "Found {} media files without corresponding metadata files",
            results.orphaned_media.len()
        );
        
        // Group orphaned files by extension for better reporting
        let mut extension_counts = std::collections::HashMap::new();
        for orphaned_file in &results.orphaned_media {
            if let Some(ext) = orphaned_file.extension() {
                let ext_str = ext.to_string_lossy().to_lowercase();
                *extension_counts.entry(ext_str).or_insert(0) += 1;
            } else {
                *extension_counts.entry("no_extension".to_string()).or_insert(0) += 1;
            }
        }
        
        // Log extension breakdown
        info!("Orphaned media files by extension:");
        for (ext, count) in extension_counts {
            info!("  .{}: {} files", ext, count);
        }
        
        // Log specific orphaned files for debugging (limit to avoid spam)
        debug!("First 10 orphaned media files:");
        for (i, orphaned_file) in results.orphaned_media.iter().take(10).enumerate() {
            debug!("  {}: {}", i + 1, orphaned_file.display());
        }
    } else {
        info!("All media files have corresponding metadata files");
    }
    
    // Log summary statistics
    info!("Scan validation summary:");
    info!("  Metadata files: {}", results.metadata_files.len());
    info!("  Media files: {}", results.media_files.len());
    info!("  Orphaned media files: {}", results.orphaned_media.len());
    
    // Calculate coverage percentage
    let total_media = results.media_files.len();
    let orphaned_count = results.orphaned_media.len();
    if total_media > 0 {
        let coverage_percentage = ((total_media - orphaned_count) as f64 / total_media as f64) * 100.0;
        info!("  Metadata coverage: {:.1}%", coverage_percentage);
        
        if coverage_percentage < 90.0 {
            warn!("Low metadata coverage detected - many media files may be missing metadata");
        }
    }
    
    Ok(())
}

/// Get detailed statistics about the scan results
/// 
/// This function provides detailed statistics that can be used for reporting
/// and analysis of the scan results.
pub fn get_scan_statistics(results: &ScanResult) -> ScanStatistics {
    let mut extension_stats = std::collections::HashMap::new();
    
    // Count media files by extension
    for media_file in &results.media_files {
        if let Some(ext) = media_file.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            let entry = extension_stats.entry(ext_str).or_insert(ExtensionStats::default());
            entry.total_count += 1;
        }
    }
    
    // Count orphaned files by extension
    for orphaned_file in &results.orphaned_media {
        if let Some(ext) = orphaned_file.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            let entry = extension_stats.entry(ext_str).or_insert(ExtensionStats::default());
            entry.orphaned_count += 1;
        }
    }
    
    ScanStatistics {
        total_metadata_files: results.metadata_files.len(),
        total_media_files: results.media_files.len(),
        total_orphaned_files: results.orphaned_media.len(),
        extension_stats,
    }
}

/// Statistics about file extensions found during scanning
#[derive(Debug, Default, Clone)]
pub struct ExtensionStats {
    pub total_count: usize,
    pub orphaned_count: usize,
}

/// Comprehensive statistics about the scan results
#[derive(Debug, Clone)]
pub struct ScanStatistics {
    pub total_metadata_files: usize,
    pub total_media_files: usize,
    pub total_orphaned_files: usize,
    pub extension_stats: std::collections::HashMap<String, ExtensionStats>,
}
//
/// Log orphaned media files with appropriate warnings
/// 
/// This function provides detailed logging for orphaned media files,
/// which are media files that don't have corresponding metadata files.
/// This satisfies requirement 6.4 for logging orphaned files.
pub fn log_orphaned_media_files(orphaned_files: &[PathBuf]) {
    if orphaned_files.is_empty() {
        info!("No orphaned media files found - all media files have corresponding metadata");
        return;
    }
    
    warn!("Found {} orphaned media files (media without metadata):", orphaned_files.len());
    
    // Group by directory for better organization
    let mut dir_groups = std::collections::HashMap::new();
    for file in orphaned_files {
        if let Some(parent) = file.parent() {
            dir_groups.entry(parent.to_path_buf()).or_insert_with(Vec::new).push(file);
        } else {
            dir_groups.entry(PathBuf::from(".")).or_insert_with(Vec::new).push(file);
        }
    }
    
    // Log orphaned files grouped by directory
    for (dir, files) in dir_groups {
        warn!("  Directory: {}", dir.display());
        for file in files.iter().take(5) { // Limit to 5 files per directory to avoid spam
            warn!("    - {}", file.file_name().unwrap_or_default().to_string_lossy());
        }
        if files.len() > 5 {
            warn!("    ... and {} more files in this directory", files.len() - 5);
        }
    }
    
    // Provide guidance on what this means
    info!("Orphaned media files are files that exist but don't have corresponding .supplemental-metadata.json files");
    info!("These files will not have their timestamps updated by this tool");
    info!("This may be normal if some files were added manually or are not from Google Photos exports");
}

/// Compare media files against metadata files to identify orphans
/// 
/// This is a more explicit implementation of the orphaned media detection
/// that can be called separately for analysis purposes.
pub fn compare_media_against_metadata(
    metadata_files: &[PathBuf], 
    media_files: &[PathBuf]
) -> AppResult<OrphanedMediaAnalysis> {
    info!("Comparing {} media files against {} metadata files", 
          media_files.len(), metadata_files.len());
    
    // Build set of expected media files from metadata
    let mut expected_media = HashSet::new();
    let mut metadata_errors = Vec::new();
    
    for metadata_file in metadata_files {
        match crate::metadata::get_corresponding_media_file(metadata_file) {
            Ok(media_path) => {
                expected_media.insert(media_path);
            }
            Err(e) => {
                metadata_errors.push(format!("Error processing {}: {}", 
                                           metadata_file.display(), e));
            }
        }
    }
    
    // Find orphaned media files
    let orphaned_media: Vec<PathBuf> = media_files
        .iter()
        .filter(|media_file| !expected_media.contains(*media_file))
        .cloned()
        .collect();
    
    // Find metadata files without corresponding media
    let mut missing_media = Vec::new();
    for expected_path in &expected_media {
        if !media_files.contains(expected_path) {
            missing_media.push(expected_path.clone());
        }
    }
    
    let analysis = OrphanedMediaAnalysis {
        orphaned_media,
        missing_media,
        metadata_errors,
        total_metadata_files: metadata_files.len(),
        total_media_files: media_files.len(),
        expected_media_files: expected_media.len(),
    };
    
    // Log the analysis results
    info!("Orphaned media analysis complete:");
    info!("  Expected media files from metadata: {}", analysis.expected_media_files);
    info!("  Actual media files found: {}", analysis.total_media_files);
    info!("  Orphaned media files: {}", analysis.orphaned_media.len());
    info!("  Missing media files: {}", analysis.missing_media.len());
    
    if !analysis.metadata_errors.is_empty() {
        warn!("  Metadata processing errors: {}", analysis.metadata_errors.len());
    }
    
    Ok(analysis)
}

/// Results of orphaned media analysis
#[derive(Debug, Clone)]
pub struct OrphanedMediaAnalysis {
    /// Media files that don't have corresponding metadata
    pub orphaned_media: Vec<PathBuf>,
    /// Expected media files (from metadata) that don't exist
    pub missing_media: Vec<PathBuf>,
    /// Errors encountered while processing metadata files
    pub metadata_errors: Vec<String>,
    /// Total number of metadata files processed
    pub total_metadata_files: usize,
    /// Total number of media files found
    pub total_media_files: usize,
    /// Number of media files expected based on metadata
    pub expected_media_files: usize,
}