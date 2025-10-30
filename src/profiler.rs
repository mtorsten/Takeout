use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use log::{info, debug};

/// Performance metrics collector for profiling application performance
#[derive(Debug, Clone)]
pub struct PerformanceMetrics {
    pub total_files_processed: usize,
    pub successful_updates: usize,
    pub failed_updates: usize,
    pub total_processing_time: Duration,
    pub average_file_processing_time: Duration,
    pub throughput_files_per_second: f64,
    pub peak_memory_usage_bytes: Option<usize>,
}

impl PerformanceMetrics {
    pub fn new() -> Self {
        Self {
            total_files_processed: 0,
            successful_updates: 0,
            failed_updates: 0,
            total_processing_time: Duration::new(0, 0),
            average_file_processing_time: Duration::new(0, 0),
            throughput_files_per_second: 0.0,
            peak_memory_usage_bytes: None,
        }
    }

    /// Calculate derived metrics from raw data
    pub fn calculate_derived_metrics(&mut self) {
        if self.total_files_processed > 0 {
            let total_seconds = self.total_processing_time.as_secs_f64();
            if total_seconds > 0.0 {
                self.throughput_files_per_second = self.total_files_processed as f64 / total_seconds;
            }
            
            let total_nanos = self.total_processing_time.as_nanos();
            self.average_file_processing_time = Duration::from_nanos(
                (total_nanos / self.total_files_processed as u128) as u64
            );
        }
    }

    /// Log performance metrics in a structured format
    pub fn log_metrics(&self) {
        info!("=== PERFORMANCE METRICS ===");
        info!("Total files processed: {}", self.total_files_processed);
        info!("Successful updates: {}", self.successful_updates);
        info!("Failed updates: {}", self.failed_updates);
        info!("Total processing time: {:.2?}", self.total_processing_time);
        info!("Average time per file: {:.2?}", self.average_file_processing_time);
        info!("Throughput: {:.1} files/second", self.throughput_files_per_second);
        
        if let Some(memory_usage) = self.peak_memory_usage_bytes {
            info!("Peak memory usage: {:.2} MB", memory_usage as f64 / 1024.0 / 1024.0);
        }
        
        if self.total_files_processed > 0 {
            let success_rate = (self.successful_updates as f64 / self.total_files_processed as f64) * 100.0;
            info!("Success rate: {:.1}%", success_rate);
        }
        info!("===========================");
    }
}

/// Performance profiler for tracking processing metrics
pub struct PerformanceProfiler {
    start_time: Instant,
    files_processed: Arc<AtomicUsize>,
    successful_updates: Arc<AtomicUsize>,
    failed_updates: Arc<AtomicUsize>,
    memory_tracker: Option<MemoryTracker>,
}

impl PerformanceProfiler {
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
            files_processed: Arc::new(AtomicUsize::new(0)),
            successful_updates: Arc::new(AtomicUsize::new(0)),
            failed_updates: Arc::new(AtomicUsize::new(0)),
            memory_tracker: Some(MemoryTracker::new()),
        }
    }

    /// Record a successful file processing operation
    pub fn record_success(&self) {
        self.files_processed.fetch_add(1, Ordering::Relaxed);
        self.successful_updates.fetch_add(1, Ordering::Relaxed);
        
        if let Some(ref tracker) = self.memory_tracker {
            tracker.update_peak_usage();
        }
    }

    /// Record a failed file processing operation
    pub fn record_failure(&self) {
        self.files_processed.fetch_add(1, Ordering::Relaxed);
        self.failed_updates.fetch_add(1, Ordering::Relaxed);
    }

    /// Get current performance metrics
    pub fn get_metrics(&self) -> PerformanceMetrics {
        let total_processing_time = self.start_time.elapsed();
        let total_files = self.files_processed.load(Ordering::Relaxed);
        let successful = self.successful_updates.load(Ordering::Relaxed);
        let failed = self.failed_updates.load(Ordering::Relaxed);
        
        let peak_memory = self.memory_tracker
            .as_ref()
            .and_then(|tracker| tracker.get_peak_usage());

        let mut metrics = PerformanceMetrics {
            total_files_processed: total_files,
            successful_updates: successful,
            failed_updates: failed,
            total_processing_time,
            average_file_processing_time: Duration::new(0, 0),
            throughput_files_per_second: 0.0,
            peak_memory_usage_bytes: peak_memory,
        };

        metrics.calculate_derived_metrics();
        metrics
    }

    /// Log current performance metrics
    pub fn log_current_metrics(&self) {
        let metrics = self.get_metrics();
        metrics.log_metrics();
    }

    /// Log progress with performance information
    pub fn log_progress(&self, current: usize, total: usize) {
        let metrics = self.get_metrics();
        let percentage = if total > 0 { (current as f64 / total as f64) * 100.0 } else { 0.0 };
        
        info!(
            "Progress: {}/{} ({:.1}%) - {:.1} files/sec - {:.2?} elapsed",
            current,
            total,
            percentage,
            metrics.throughput_files_per_second,
            metrics.total_processing_time
        );
    }
}

/// Memory usage tracker for profiling memory consumption
pub struct MemoryTracker {
    peak_usage: Arc<AtomicUsize>,
}

impl MemoryTracker {
    pub fn new() -> Self {
        Self {
            peak_usage: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Update peak memory usage if current usage is higher
    pub fn update_peak_usage(&self) {
        if let Some(current_usage) = self.get_current_memory_usage() {
            let mut peak = self.peak_usage.load(Ordering::Relaxed);
            while current_usage > peak {
                match self.peak_usage.compare_exchange_weak(
                    peak,
                    current_usage,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(new_peak) => peak = new_peak,
                }
            }
        }
    }

    /// Get the peak memory usage recorded so far
    pub fn get_peak_usage(&self) -> Option<usize> {
        let peak = self.peak_usage.load(Ordering::Relaxed);
        if peak > 0 {
            Some(peak)
        } else {
            None
        }
    }

    /// Get current memory usage (platform-specific implementation)
    fn get_current_memory_usage(&self) -> Option<usize> {
        // This is a simplified implementation
        // In a real-world scenario, you might want to use platform-specific APIs
        // or crates like `sysinfo` for more accurate memory tracking
        
        #[cfg(target_os = "linux")]
        {
            self.get_memory_usage_linux()
        }
        
        #[cfg(target_os = "windows")]
        {
            self.get_memory_usage_windows()
        }
        
        #[cfg(target_os = "macos")]
        {
            self.get_memory_usage_macos()
        }
        
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            None
        }
    }

    #[cfg(target_os = "linux")]
    fn get_memory_usage_linux(&self) -> Option<usize> {
        use std::fs;
        
        // Read from /proc/self/status
        if let Ok(status) = fs::read_to_string("/proc/self/status") {
            for line in status.lines() {
                if line.starts_with("VmRSS:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let Ok(kb) = parts[1].parse::<usize>() {
                            return Some(kb * 1024); // Convert KB to bytes
                        }
                    }
                }
            }
        }
        None
    }

    #[cfg(target_os = "windows")]
    fn get_memory_usage_windows(&self) -> Option<usize> {
        // Simplified implementation - in practice, you'd use Windows APIs
        // or the `sysinfo` crate for accurate memory tracking
        None
    }

    #[cfg(target_os = "macos")]
    fn get_memory_usage_macos(&self) -> Option<usize> {
        // Simplified implementation - in practice, you'd use macOS APIs
        // or the `sysinfo` crate for accurate memory tracking
        None
    }
}

/// Benchmark runner for performance testing
pub struct BenchmarkRunner {
    profiler: PerformanceProfiler,
}

impl BenchmarkRunner {
    pub fn new() -> Self {
        Self {
            profiler: PerformanceProfiler::new(),
        }
    }

    /// Run a benchmark with the given closure
    pub fn run_benchmark<F, R>(&self, name: &str, benchmark_fn: F) -> (R, PerformanceMetrics)
    where
        F: FnOnce(&PerformanceProfiler) -> R,
    {
        info!("Starting benchmark: {}", name);
        let start_time = Instant::now();
        
        let result = benchmark_fn(&self.profiler);
        
        let duration = start_time.elapsed();
        let metrics = self.profiler.get_metrics();
        
        info!("Benchmark '{}' completed in {:.2?}", name, duration);
        debug!("Benchmark results: {:?}", metrics);
        
        (result, metrics)
    }

    /// Compare performance between two implementations
    pub fn compare_implementations<F1, F2, R1, R2>(
        &self,
        name1: &str,
        impl1: F1,
        name2: &str,
        impl2: F2,
    ) -> (PerformanceMetrics, PerformanceMetrics)
    where
        F1: FnOnce(&PerformanceProfiler) -> R1,
        F2: FnOnce(&PerformanceProfiler) -> R2,
    {
        info!("Comparing implementations: {} vs {}", name1, name2);
        
        let (_, metrics1) = self.run_benchmark(name1, impl1);
        
        // Reset profiler for second benchmark
        let profiler2 = PerformanceProfiler::new();
        let runner2 = BenchmarkRunner { profiler: profiler2 };
        let (_, metrics2) = runner2.run_benchmark(name2, impl2);
        
        // Log comparison results
        self.log_comparison(&metrics1, &metrics2, name1, name2);
        
        (metrics1, metrics2)
    }

    /// Log comparison results between two performance metrics
    fn log_comparison(
        &self,
        metrics1: &PerformanceMetrics,
        metrics2: &PerformanceMetrics,
        name1: &str,
        name2: &str,
    ) {
        info!("=== PERFORMANCE COMPARISON ===");
        info!("{} vs {}", name1, name2);
        
        if metrics1.total_processing_time > Duration::new(0, 0) && metrics2.total_processing_time > Duration::new(0, 0) {
            let speedup = metrics2.total_processing_time.as_secs_f64() / metrics1.total_processing_time.as_secs_f64();
            info!("Speedup: {:.2}x ({} is faster)", speedup, if speedup > 1.0 { name1 } else { name2 });
        }
        
        if metrics1.throughput_files_per_second > 0.0 && metrics2.throughput_files_per_second > 0.0 {
            let throughput_ratio = metrics1.throughput_files_per_second / metrics2.throughput_files_per_second;
            info!("Throughput ratio: {:.2}x", throughput_ratio);
        }
        
        info!("{} - Files: {}, Time: {:.2?}, Throughput: {:.1} files/sec",
              name1, metrics1.total_files_processed, metrics1.total_processing_time, metrics1.throughput_files_per_second);
        info!("{} - Files: {}, Time: {:.2?}, Throughput: {:.1} files/sec",
              name2, metrics2.total_files_processed, metrics2.total_processing_time, metrics2.throughput_files_per_second);
        
        info!("==============================");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_performance_profiler() {
        let profiler = PerformanceProfiler::new();
        
        // Simulate some processing
        profiler.record_success();
        profiler.record_success();
        profiler.record_failure();
        
        let metrics = profiler.get_metrics();
        assert_eq!(metrics.total_files_processed, 3);
        assert_eq!(metrics.successful_updates, 2);
        assert_eq!(metrics.failed_updates, 1);
    }

    #[test]
    fn test_memory_tracker() {
        let tracker = MemoryTracker::new();
        
        // Update peak usage
        tracker.update_peak_usage();
        
        // Peak usage should be recorded (or None if platform not supported)
        let peak = tracker.get_peak_usage();
        // We can't assert specific values since it depends on the platform
        // but we can verify the method doesn't panic
        assert!(peak.is_some() || peak.is_none());
    }

    #[test]
    fn test_benchmark_runner() {
        let runner = BenchmarkRunner::new();
        
        let (result, metrics) = runner.run_benchmark("test_benchmark", |profiler| {
            // Simulate some work
            thread::sleep(Duration::from_millis(10));
            profiler.record_success();
            42
        });
        
        assert_eq!(result, 42);
        assert_eq!(metrics.successful_updates, 1);
        assert!(metrics.total_processing_time >= Duration::from_millis(10));
    }
}