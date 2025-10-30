# Performance Benchmarks

This document describes the performance benchmarking system for the Google Photos Timestamp Updater (Rust implementation).

## Overview

The benchmarking system provides comprehensive performance analysis including:

- **Processing Speed**: Files processed per second
- **Memory Usage**: Peak memory consumption during processing
- **Scalability**: Performance with different dataset sizes
- **Comparison**: Rust vs Python implementation performance
- **Hot Path Analysis**: Optimization opportunities in critical code paths

## Running Benchmarks

### Quick Start

**Windows:**
```batch
scripts\run_benchmarks.bat
```

**Linux/macOS:**
```bash
./scripts/run_benchmarks.sh
```

### Manual Benchmark Execution

#### 1. Criterion Benchmarks (Rust)

```bash
# Run all benchmarks
cargo bench

# Run specific benchmark group
cargo bench directory_scanning
cargo bench metadata_parsing
cargo bench timestamp_updates
cargo bench end_to_end_processing
cargo bench memory_usage
cargo bench python_comparison
cargo bench hot_path_optimizations
```

#### 2. Python Performance Comparison

```bash
python scripts/profile_performance.py
```

#### 3. Custom Benchmarks

```rust
use google_photos_timestamp_updater_rust::profiler::BenchmarkRunner;

let runner = BenchmarkRunner::new();
let (result, metrics) = runner.run_benchmark("my_benchmark", |profiler| {
    // Your code here
    profiler.record_success();
    42
});

println!("Throughput: {:.1} files/sec", metrics.throughput_files_per_second);
```

## Benchmark Categories

### 1. Directory Scanning
- **Purpose**: Measure recursive directory traversal performance
- **Datasets**: Small (10 files), Medium (100 files), Large (1000 files)
- **Metrics**: Files discovered per second, memory usage

### 2. Metadata Parsing
- **Purpose**: Measure JSON parsing and validation performance
- **Tests**: Single file parsing, batch parsing
- **Metrics**: Parse operations per second, memory allocation

### 3. Timestamp Updates
- **Purpose**: Measure file system timestamp modification performance
- **Tests**: Individual file updates, batch updates
- **Metrics**: Updates per second, error rates

### 4. End-to-End Processing
- **Purpose**: Measure complete workflow performance
- **Tests**: Full processing pipeline with different dataset sizes
- **Metrics**: Overall throughput, success rates

### 5. Memory Usage
- **Purpose**: Profile memory consumption patterns
- **Tests**: Large dataset processing, memory efficiency
- **Metrics**: Peak memory usage, memory growth patterns

### 6. Python Comparison
- **Purpose**: Compare Rust vs Python implementation performance
- **Tests**: Identical datasets processed by both implementations
- **Metrics**: Speedup ratios, throughput comparison

### 7. Hot Path Optimization
- **Purpose**: Identify optimization opportunities in critical code paths
- **Tests**: Individual operation benchmarks
- **Metrics**: Operation latency, CPU usage patterns

## Benchmark Results

### Interpreting Results

#### Criterion Output
- **Time**: Average execution time with confidence intervals
- **Throughput**: Operations per second
- **Change**: Performance change from previous runs
- **Outliers**: Statistical outliers in measurements

#### Performance Metrics
```rust
PerformanceMetrics {
    total_files_processed: 1000,
    successful_updates: 995,
    failed_updates: 5,
    total_processing_time: Duration::from_secs(10),
    average_file_processing_time: Duration::from_millis(10),
    throughput_files_per_second: 100.0,
    peak_memory_usage_bytes: Some(50_000_000), // 50 MB
}
```

#### Success Metrics
- **Success Rate**: Percentage of files processed successfully
- **Throughput**: Files processed per second
- **Memory Efficiency**: Peak memory usage relative to dataset size
- **Scalability**: Performance degradation with larger datasets

### Expected Performance Targets

#### Rust Implementation
- **Small Dataset (10 files)**: >1000 files/sec
- **Medium Dataset (100 files)**: >500 files/sec
- **Large Dataset (1000 files)**: >200 files/sec
- **Memory Usage**: <100 MB for 1000 files
- **Success Rate**: >99%

#### Rust vs Python Speedup
- **Expected Speedup**: 5-20x faster than Python
- **Memory Efficiency**: 2-5x less memory usage
- **Startup Time**: Comparable or faster

## Generated Reports

### 1. Criterion HTML Report
- **Location**: `target/criterion/report/index.html`
- **Content**: Interactive charts, statistical analysis, historical trends
- **Usage**: Open in web browser for detailed analysis

### 2. Performance JSON Report
- **Location**: `performance_report.json`
- **Content**: Structured performance data, comparison results
- **Usage**: Programmatic analysis, CI/CD integration

### 3. Benchmark Summary Report
- **Location**: `benchmark_reports/benchmark_report_YYYYMMDD_HHMMSS.md`
- **Content**: Human-readable summary, optimization recommendations
- **Usage**: Documentation, performance reviews

## Optimization Guidelines

### Performance Targets
1. **Throughput**: Aim for >100 files/second on typical hardware
2. **Memory**: Keep peak usage under 100 MB for 1000 files
3. **Scalability**: Linear performance degradation with dataset size
4. **Reliability**: >99% success rate across all scenarios

### Optimization Strategies

#### Hot Path Optimization
```rust
// Optimize JSON parsing
use serde_json::from_slice; // Faster than from_str
use std::fs::read; // Read entire file at once

// Optimize file operations
use std::fs::OpenOptions; // Reuse file handles
use filetime::set_file_mtime; // Direct timestamp updates
```

#### Memory Optimization
```rust
// Process files in batches
const BATCH_SIZE: usize = 100;
for batch in metadata_files.chunks(BATCH_SIZE) {
    process_batch(batch)?;
    // Memory is freed between batches
}
```

#### Parallel Processing
```rust
use rayon::prelude::*;

metadata_files
    .par_iter()
    .map(|file| process_metadata_file(file))
    .collect::<Result<Vec<_>, _>>()?;
```

### Performance Monitoring

#### Continuous Integration
```yaml
# .github/workflows/benchmarks.yml
- name: Run Benchmarks
  run: cargo bench
  
- name: Upload Results
  uses: benchmark-action/github-action-benchmark@v1
  with:
    tool: 'cargo'
    output-file-path: target/criterion/report/index.html
```

#### Regression Detection
- Monitor for >10% performance degradation
- Alert on memory usage increases >20%
- Track success rate drops below 99%

## Troubleshooting

### Common Issues

#### Benchmark Failures
```bash
# Clean and rebuild
cargo clean
cargo build --release
cargo bench
```

#### Memory Profiling Issues
```bash
# Linux: Install valgrind
sudo apt-get install valgrind
valgrind --tool=massif target/release/google-photos-timestamp-updater-rust

# Windows: Use built-in profiler
# Memory tracking is simplified on Windows
```

#### Python Comparison Failures
```bash
# Ensure Python script is available
ls -la google_photos_timestamp_updater.py

# Check Python dependencies
python -c "import json, os, sys, argparse, tempfile, datetime"
```

### Performance Debugging

#### Profiling Tools
```bash
# CPU profiling with perf (Linux)
perf record --call-graph=dwarf cargo bench
perf report

# Memory profiling with heaptrack (Linux)
heaptrack target/release/google-photos-timestamp-updater-rust

# Windows Performance Toolkit
# Use Windows Performance Analyzer for detailed profiling
```

#### Custom Profiling
```rust
use std::time::Instant;

let start = Instant::now();
let result = expensive_operation();
let duration = start.elapsed();
println!("Operation took: {:?}", duration);
```

## Contributing

### Adding New Benchmarks

1. **Create benchmark function**:
```rust
fn bench_new_feature(c: &mut Criterion) {
    let mut group = c.benchmark_group("new_feature");
    
    group.bench_function("test_case", |b| {
        b.iter(|| {
            black_box(your_function(black_box(input)))
        })
    });
    
    group.finish();
}
```

2. **Add to criterion_group!**:
```rust
criterion_group!(
    benches,
    bench_new_feature, // Add here
    // ... existing benchmarks
);
```

3. **Update documentation**:
- Add description to this README
- Document expected performance targets
- Include optimization recommendations

### Performance Review Process

1. **Run benchmarks** before and after changes
2. **Compare results** using Criterion's comparison features
3. **Document changes** in performance characteristics
4. **Update targets** if performance improvements are achieved
5. **Investigate regressions** and optimize if necessary

## References

- [Criterion.rs Documentation](https://bheisler.github.io/criterion.rs/book/)
- [Rust Performance Book](https://nnethercote.github.io/perf-book/)
- [Profiling Rust Applications](https://doc.rust-lang.org/book/ch12-06-writing-to-stderr-instead-of-stdout.html)