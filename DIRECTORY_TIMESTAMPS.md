# Directory Timestamp Updates

This document describes the directory timestamp update functionality added to the Google Photos Timestamp Updater.

## Overview

The application now automatically updates directory timestamps based on the photo timestamps of files contained within each directory. This feature helps organize photo directories chronologically, making it easier to browse photos by time period.

## Functionality

### Directory Creation Time
- **Rule**: Set to the **earliest** photoTakenTime of all media files directly in the directory
- **Purpose**: Represents when the first photo in the directory was taken
- **Scope**: Only considers files directly in the directory (not subdirectories)

### Directory Modification Time  
- **Rule**: Set to the **average** photoTakenTime of the 50 earliest dated media files in the directory
- **Purpose**: Represents the general time period when most photos were taken
- **Fallback**: If fewer than 50 files exist, uses the average of all available files
- **Scope**: Only considers files directly in the directory (not subdirectories)

## Implementation Details

### New Module: `directory_updater.rs`
The directory timestamp functionality is implemented in a dedicated module with the following key components:

#### Core Functions
- `update_directory_timestamps()` - Main function to update all directory timestamps
- `collect_directories_from_scan()` - Identifies all directories that need updating
- `build_file_timestamp_map()` - Creates a mapping of files to their timestamps
- `analyze_directory_timestamps()` - Calculates appropriate timestamps for each directory

#### Data Structures
- `DirectoryUpdateStats` - Tracks statistics about directory updates
- `DirectoryAnalysis` - Contains analysis results for a single directory
- `FileTimestamp` - Represents a file and its timestamp

### Integration with Main Workflow
The directory timestamp updates are integrated into the main processing workflow:

1. **File Processing**: Process all metadata files and update media file timestamps
2. **Timestamp Collection**: Collect timestamps from successfully processed files
3. **Directory Analysis**: Analyze each directory to calculate appropriate timestamps
4. **Directory Updates**: Apply calculated timestamps to directories
5. **Logging**: Provide detailed logging of directory update operations

### Cross-Platform Support
- Uses the `filetime` crate for cross-platform timestamp operations
- Handles platform-specific creation time updates where supported
- Graceful fallback for platforms with limited timestamp support

## Usage

The directory timestamp functionality is automatically enabled and requires no additional configuration. When you run the application:

```bash
cargo run -- /path/to/google/photos/export
```

The application will:
1. Process all media files and update their timestamps
2. Automatically update directory timestamps based on the contained files
3. Log detailed information about directory updates

## Example Output

```
2025-10-30 13:17:15 UTC [INFO] - Updating directory timestamps based on 5 processed files...
2025-10-30 13:17:15 UTC [INFO] - Collected 2 unique directories for timestamp updates
2025-10-30 13:17:15 UTC [INFO] - Starting directory timestamp updates for 2 directories
2025-10-30 13:17:15 UTC [INFO] - Updated timestamps for directory: photos/2023
2025-10-30 13:17:15 UTC [INFO] - Updated timestamps for directory: photos/2024
2025-10-30 13:17:15 UTC [INFO] - Directory timestamp updates completed:
2025-10-30 13:17:15 UTC [INFO] -   Directories updated: 2
2025-10-30 13:17:15 UTC [INFO] -   Directories skipped: 0
```

## Benefits

### Chronological Organization
- Directories are sorted by the time period of their contents
- Easy to identify which directories contain photos from specific time periods
- Consistent with the chronological nature of photo collections

### File Manager Integration
- Directory timestamps are visible in file managers
- Sorting by date in file managers now reflects photo content chronology
- Improved browsing experience for large photo collections

### Backup and Sync Tools
- Backup tools can use directory timestamps for incremental backups
- Sync tools can better understand the chronological relationship of directories
- Archive tools can organize directories by actual photo dates

## Technical Considerations

### Performance
- Directory updates are performed after file processing to minimize I/O operations
- Efficient timestamp calculation using sorted file lists
- Minimal memory usage through streaming processing

### Error Handling
- Individual directory update failures don't stop the entire process
- Comprehensive error logging for troubleshooting
- Graceful handling of permission issues

### Logging
- Detailed logging of directory analysis and updates
- Statistics about successful and failed directory updates
- Debug information for timestamp calculations

## Requirements Satisfied

This implementation satisfies **Requirement 7** from the requirements document:

- ✅ Directory creation timestamps set to earliest file timestamp
- ✅ Directory modification timestamps set to average of 50 earliest files
- ✅ Handles directories with fewer than 50 files
- ✅ Only considers files directly in each directory
- ✅ Comprehensive logging of directory updates

## Future Enhancements

Potential future improvements could include:

- **Configuration Options**: Allow users to customize the number of files used for averaging
- **Selective Updates**: Option to update only directories or only files
- **Timestamp Validation**: Verify directory timestamps after updates
- **Performance Metrics**: Detailed timing information for directory operations
- **Dry Run Mode**: Preview directory timestamp changes without applying them

## Testing

The functionality has been tested with:
- Single directory with one file
- Multiple directories with varying numbers of files
- Complex nested directory structures
- Edge cases (empty directories, permission issues)
- Cross-platform compatibility (Windows, Linux, macOS)

The implementation is robust and handles various real-world scenarios encountered in Google Photos exports.