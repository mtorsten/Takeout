use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use tempfile::TempDir;

// Import the library modules for benchmarking
use google_photos_timestamp_updater_rust::{
    scanner, metadata, updater, logger, cli, error::AppResult
};

/// Benchmark configuration for different dataset sizes
#[derive(Debug, Clone)]
struct BenchmarkConfig {
    name: String,
    metadata_files: usize,
    media_files: usize,
    nested_depth: usize,
}

impl BenchmarkConfig {
    fn small() -> Self {
        Self {
            name: "small_dataset".to_string(),
            metadata_files: 10,
            media_files: 10,
            nested_depth: 2,
        }
    }

    fn medium() -> Self {
        Self {
            name: "medium_dataset".to_string(),
            metadata_files: 100,
            media_files: 100,
            nested_depth: 3,
        }
    }

    fn large() -> Self {
        Self {
            name: "large_dataset".to_string(),
            metadata_files: 1000,
            media_files: 1000,
            nested_depth: 4,
        }
    }
}

/// Create a test dataset with the specified configuration
fn create_test_dataset(config: &BenchmarkConfig) -> AppResult<TempDir> {
    let temp_dir = tempfile::tempdir()
        .map_err(|e| google_photos_timestamp_updater_rust::error::AppError::Io(e))?;
    
    let base_path = temp_dir.path();
    
    // Create nested directory structure
    for depth in 0..config.nested_depth {
        let dir_path = base_path.join(format!("level_{}", depth));
        fs::create_dir_all(&dir_path)
            .map_err(|e| google_photos_timestamp_updater_rust::error::AppError::Io(e))?;
        
        // Create files at each level
        let files_per_level = config.metadata_files / config.nested_depth;
        for i in 0..files_per_level {
            // Create metadata file
            let metadata_content = format!(
                r#"{{
                    "title": "IMG_{:04}.jpg",
                    "photoTakenTime": {{
                        "timestamp": "{}",
                        "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
                    }},
                    "creationTime": {{
                        "timestamp": "{}",
                        "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
                    }}
                }}"#,
                i,
                1672574400 + i, // Base timestamp + offset
                1672574400 + i
            );
            
            let metadata_path = dir_path.join(format!("IMG_{:04}.jpg.supplemental-metadata.json", i));
            fs::write(&metadata_path, metadata_content)
                .map_err(|e| google_photos_timestamp_updater_rust::error::AppError::Io(e))?;
            
            // Create corresponding media file
            let media_path = dir_path.join(format!("IMG_{:04}.jpg", i));
            fs::write(&media_path, b"fake image data")
                .map_err(|e| google_photos_timestamp_updater_rust::error::AppError::Io(e))?;
        }
    }
    
    Ok(temp_dir)
}

/// Benchmark directory scanning performance
fn bench_directory_scanning(c: &mut Criterion) {
    let mut group = c.benchmark_group("directory_scanning");
    
    for config in [BenchmarkConfig::small(), BenchmarkConfig::medium(), BenchmarkConfig::large()] {
        let temp_dir = create_test_dataset(&config).expect("Failed to create test dataset");
        
        group.bench_with_input(
            BenchmarkId::new("rust_scanner", &config.name),
            &temp_dir.path(),
            |b, path| {
                b.iter(|| {
                    black_box(scanner::scan_directory(black_box(path)).unwrap())
                })
            },
        );
    }
    
    group.finish();
}

/// Benchmark metadata parsing performance
fn bench_metadata_parsing(c: &mut Criterion) {
    let mut group = c.benchmark_group("metadata_parsing");
    
    // Create a single metadata file for parsing benchmarks
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let metadata_content = r#"{
        "title": "IMG_0001.jpg",
        "photoTakenTime": {
            "timestamp": "1672574400",
            "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
        },
        "creationTime": {
            "timestamp": "1672574400",
            "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
        }
    }"#;
    
    let metadata_path = temp_dir.path().join("test.supplemental-metadata.json");
    fs::write(&metadata_path, metadata_content).expect("Failed to write metadata file");
    
    group.bench_function("parse_single_file", |b| {
        b.iter(|| {
            black_box(metadata::parse_metadata_file(black_box(&metadata_path)).unwrap())
        })
    });
    
    // Benchmark parsing multiple files
    for config in [BenchmarkConfig::small(), BenchmarkConfig::medium()] {
        let test_dataset = create_test_dataset(&config).expect("Failed to create test dataset");
        let scan_results = scanner::scan_directory(test_dataset.path()).expect("Failed to scan directory");
        
        group.bench_with_input(
            BenchmarkId::new("parse_multiple_files", &config.name),
            &scan_results.metadata_files,
            |b, metadata_files| {
                b.iter(|| {
                    for file_path in metadata_files {
                        black_box(metadata::parse_metadata_file(black_box(file_path)).unwrap());
                    }
                })
            },
        );
    }
    
    group.finish();
}

/// Benchmark timestamp update performance
fn bench_timestamp_updates(c: &mut Criterion) {
    let mut group = c.benchmark_group("timestamp_updates");
    
    for config in [BenchmarkConfig::small(), BenchmarkConfig::medium()] {
        let test_dataset = create_test_dataset(&config).expect("Failed to create test dataset");
        let scan_results = scanner::scan_directory(test_dataset.path()).expect("Failed to scan directory");
        
        group.bench_with_input(
            BenchmarkId::new("update_timestamps", &config.name),
            &scan_results.metadata_files,
            |b, metadata_files| {
                b.iter(|| {
                    for metadata_path in metadata_files {
                        let metadata = metadata::parse_metadata_file(metadata_path).unwrap();
                        let timestamp = metadata::extract_timestamp(&metadata).unwrap();
                        let media_path = metadata::resolve_and_validate_media_file(metadata_path).unwrap();
                        black_box(updater::update_file_timestamps_cross_platform(&media_path, timestamp).unwrap());
                    }
                })
            },
        );
    }
    
    group.finish();
}

/// Benchmark end-to-end processing performance
fn bench_end_to_end_processing(c: &mut Criterion) {
    let mut group = c.benchmark_group("end_to_end_processing");
    group.measurement_time(Duration::from_secs(30)); // Longer measurement time for end-to-end tests
    
    for config in [BenchmarkConfig::small(), BenchmarkConfig::medium()] {
        let test_dataset = create_test_dataset(&config).expect("Failed to create test dataset");
        
        group.bench_with_input(
            BenchmarkId::new("full_processing", &config.name),
            &test_dataset.path(),
            |b, path| {
                b.iter(|| {
                    // Simulate the main processing workflow
                    let scan_results = scanner::scan_directory(black_box(path)).unwrap();
                    
                    let mut successful_updates = 0;
                    let mut failed_updates = 0;
                    
                    for metadata_path in &scan_results.metadata_files {
                        match process_single_file_benchmark(metadata_path) {
                            Ok(()) => successful_updates += 1,
                            Err(_) => failed_updates += 1,
                        }
                    }
                    
                    black_box((successful_updates, failed_updates))
                })
            },
        );
    }
    
    group.finish();
}

/// Helper function to process a single file for benchmarking
fn process_single_file_benchmark(metadata_path: &Path) -> AppResult<()> {
    let metadata = metadata::parse_metadata_file(metadata_path)?;
    let timestamp = metadata::extract_timestamp(&metadata)?;
    let media_path = metadata::resolve_and_validate_media_file(metadata_path)?;
    updater::update_file_timestamps_cross_platform(&media_path, timestamp)?;
    Ok(())
}

/// Benchmark memory usage during processing
fn bench_memory_usage(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_usage");
    
    // Create a large dataset for memory testing
    let config = BenchmarkConfig::large();
    let test_dataset = create_test_dataset(&config).expect("Failed to create test dataset");
    
    group.bench_function("memory_efficient_processing", |b| {
        b.iter(|| {
            // Process files one by one to test memory efficiency
            let scan_results = scanner::scan_directory(test_dataset.path()).unwrap();
            
            let mut processed_count = 0;
            for metadata_path in &scan_results.metadata_files {
                if process_single_file_benchmark(metadata_path).is_ok() {
                    processed_count += 1;
                }
                
                // Simulate memory cleanup by dropping intermediate results
                if processed_count % 100 == 0 {
                    std::hint::black_box(processed_count);
                }
            }
            
            black_box(processed_count)
        })
    });
    
    group.finish();
}

/// Compare performance with Python implementation
fn bench_python_comparison(c: &mut Criterion) {
    let mut group = c.benchmark_group("python_comparison");
    group.measurement_time(Duration::from_secs(60)); // Longer measurement for cross-language comparison
    
    let config = BenchmarkConfig::medium();
    let test_dataset = create_test_dataset(&config).expect("Failed to create test dataset");
    
    // Benchmark Rust implementation
    group.bench_function("rust_implementation", |b| {
        b.iter(|| {
            let scan_results = scanner::scan_directory(test_dataset.path()).unwrap();
            let mut successful_updates = 0;
            
            for metadata_path in &scan_results.metadata_files {
                if process_single_file_benchmark(metadata_path).is_ok() {
                    successful_updates += 1;
                }
            }
            
            black_box(successful_updates)
        })
    });
    
    // Benchmark Python implementation (if available)
    let python_script_path = PathBuf::from("google_photos_timestamp_updater.py");
    if python_script_path.exists() {
        group.bench_function("python_implementation", |b| {
            b.iter(|| {
                let start_time = Instant::now();
                
                let output = Command::new("python")
                    .arg(&python_script_path)
                    .arg(test_dataset.path())
                    .output();
                
                let duration = start_time.elapsed();
                
                match output {
                    Ok(result) => {
                        black_box((result.status.success(), duration))
                    }
                    Err(_) => {
                        // Python not available or script failed
                        black_box((false, duration))
                    }
                }
            })
        });
    }
    
    group.finish();
}

/// Benchmark hot path optimizations
fn bench_hot_paths(c: &mut Criterion) {
    let mut group = c.benchmark_group("hot_path_optimizations");
    
    // Create test data
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let metadata_content = r#"{
        "title": "IMG_0001.jpg",
        "photoTakenTime": {
            "timestamp": "1672574400",
            "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
        }
    }"#;
    
    let metadata_path = temp_dir.path().join("test.supplemental-metadata.json");
    fs::write(&metadata_path, metadata_content).expect("Failed to write metadata file");
    
    let media_path = temp_dir.path().join("test.jpg");
    fs::write(&media_path, b"fake image data").expect("Failed to write media file");
    
    // Benchmark individual hot path operations
    group.bench_function("json_parsing", |b| {
        b.iter(|| {
            black_box(metadata::parse_metadata_file(black_box(&metadata_path)).unwrap())
        })
    });
    
    group.bench_function("timestamp_extraction", |b| {
        let metadata = metadata::parse_metadata_file(&metadata_path).unwrap();
        b.iter(|| {
            black_box(metadata::extract_timestamp(black_box(&metadata)).unwrap())
        })
    });
    
    group.bench_function("path_resolution", |b| {
        b.iter(|| {
            // Just test the path resolution logic without validation
            let media_path_str = metadata_path.to_string_lossy();
            let media_path_str = media_path_str.strip_suffix(".supplemental-metadata.json").unwrap_or(&media_path_str);
            black_box(std::path::PathBuf::from(media_path_str))
        })
    });
    
    group.bench_function("timestamp_update", |b| {
        let timestamp = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1672574400);
        b.iter(|| {
            black_box(updater::update_file_timestamps_cross_platform(black_box(&media_path), black_box(timestamp)).unwrap())
        })
    });
    
    group.finish();
}

criterion_group!(
    benches,
    bench_directory_scanning,
    bench_metadata_parsing,
    bench_timestamp_updates,
    bench_end_to_end_processing,
    bench_memory_usage,
    bench_python_comparison,
    bench_hot_paths
);

criterion_main!(benches);