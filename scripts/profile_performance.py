#!/usr/bin/env python3
"""
Performance profiling script for Google Photos Timestamp Updater

This script runs comprehensive performance tests comparing the Rust and Python implementations,
generates detailed reports, and identifies optimization opportunities.
"""

import os
import sys
import json
import time
import subprocess
import tempfile
import statistics
from pathlib import Path
from typing import Dict, List, Tuple, Optional
from dataclasses import dataclass, asdict


@dataclass
class BenchmarkResult:
    """Data class for storing benchmark results."""
    name: str
    implementation: str
    dataset_size: int
    execution_time: float
    memory_usage: Optional[float]
    files_processed: int
    success_rate: float
    throughput: float  # files per second


@dataclass
class PerformanceReport:
    """Data class for comprehensive performance report."""
    rust_results: List[BenchmarkResult]
    python_results: List[BenchmarkResult]
    comparison_summary: Dict[str, float]
    optimization_recommendations: List[str]


class PerformanceProfiler:
    """Main class for performance profiling and comparison."""
    
    def __init__(self, workspace_dir: Path):
        self.workspace_dir = workspace_dir
        # Handle Windows .exe extension
        binary_name = "google-photos-timestamp-updater-rust"
        if os.name == 'nt':  # Windows
            binary_name += ".exe"
        self.rust_binary = workspace_dir / "target" / "release" / binary_name
        self.python_script = workspace_dir / "google_photos_timestamp_updater.py"
        self.results: List[BenchmarkResult] = []
    
    def create_test_dataset(self, size: int, temp_dir: Path) -> Path:
        """Create a test dataset with the specified number of files."""
        dataset_dir = temp_dir / f"dataset_{size}"
        dataset_dir.mkdir(exist_ok=True)
        
        # Create nested directory structure
        for level in range(3):
            level_dir = dataset_dir / f"level_{level}"
            level_dir.mkdir(exist_ok=True)
            
            files_per_level = size // 3
            for i in range(files_per_level):
                # Create metadata file
                metadata_content = {
                    "title": f"IMG_{i:04d}.jpg",
                    "photoTakenTime": {
                        "timestamp": str(1672574400 + i),
                        "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
                    },
                    "creationTime": {
                        "timestamp": str(1672574400 + i),
                        "formatted": "Jan 1, 2023, 12:00:00 PM UTC"
                    }
                }
                
                metadata_path = level_dir / f"IMG_{i:04d}.jpg.supplemental-metadata.json"
                with open(metadata_path, 'w') as f:
                    json.dump(metadata_content, f, indent=2)
                
                # Create corresponding media file
                media_path = level_dir / f"IMG_{i:04d}.jpg"
                with open(media_path, 'wb') as f:
                    f.write(b"fake image data" * 100)  # Make files a bit larger
        
        return dataset_dir
    
    def build_rust_binary(self) -> bool:
        """Build the Rust binary in release mode."""
        print("Building Rust binary in release mode...")
        try:
            result = subprocess.run(
                ["cargo", "build", "--release"],
                cwd=self.workspace_dir,
                capture_output=True,
                text=True,
                timeout=300  # 5 minute timeout
            )
            
            if result.returncode == 0:
                print("✓ Rust binary built successfully")
                return True
            else:
                print(f"✗ Failed to build Rust binary: {result.stderr}")
                return False
        except subprocess.TimeoutExpired:
            print("✗ Rust build timed out")
            return False
        except Exception as e:
            print(f"✗ Error building Rust binary: {e}")
            return False
    
    def run_rust_benchmark(self, dataset_path: Path, dataset_size: int) -> Optional[BenchmarkResult]:
        """Run benchmark with the Rust implementation."""
        if not self.rust_binary.exists():
            print(f"✗ Rust binary not found at {self.rust_binary}")
            return None
        
        print(f"Running Rust benchmark with {dataset_size} files...")
        
        try:
            start_time = time.time()
            
            # Run the Rust implementation
            result = subprocess.run(
                [str(self.rust_binary), str(dataset_path)],
                capture_output=True,
                text=True,
                timeout=300  # 5 minute timeout
            )
            
            execution_time = time.time() - start_time
            
            if result.returncode == 0:
                # Parse output to get processing statistics
                files_processed = self._parse_rust_output(result.stdout)
                success_rate = 100.0  # Assume 100% if no errors
                throughput = files_processed / execution_time if execution_time > 0 else 0
                
                return BenchmarkResult(
                    name=f"rust_dataset_{dataset_size}",
                    implementation="rust",
                    dataset_size=dataset_size,
                    execution_time=execution_time,
                    memory_usage=None,  # TODO: Add memory profiling
                    files_processed=files_processed,
                    success_rate=success_rate,
                    throughput=throughput
                )
            else:
                print(f"✗ Rust implementation failed: {result.stderr}")
                return None
                
        except subprocess.TimeoutExpired:
            print("✗ Rust benchmark timed out")
            return None
        except Exception as e:
            print(f"✗ Error running Rust benchmark: {e}")
            return None
    
    def run_python_benchmark(self, dataset_path: Path, dataset_size: int) -> Optional[BenchmarkResult]:
        """Run benchmark with the Python implementation."""
        if not self.python_script.exists():
            print(f"✗ Python script not found at {self.python_script}")
            return None
        
        print(f"Running Python benchmark with {dataset_size} files...")
        
        try:
            start_time = time.time()
            
            # Run the Python implementation
            result = subprocess.run(
                ["python", str(self.python_script), str(dataset_path)],
                capture_output=True,
                text=True,
                timeout=600  # 10 minute timeout for Python
            )
            
            execution_time = time.time() - start_time
            
            if result.returncode == 0:
                # Parse output to get processing statistics
                files_processed = self._parse_python_output(result.stdout)
                success_rate = 100.0  # Assume 100% if no errors
                throughput = files_processed / execution_time if execution_time > 0 else 0
                
                return BenchmarkResult(
                    name=f"python_dataset_{dataset_size}",
                    implementation="python",
                    dataset_size=dataset_size,
                    execution_time=execution_time,
                    memory_usage=None,  # TODO: Add memory profiling
                    files_processed=files_processed,
                    success_rate=success_rate,
                    throughput=throughput
                )
            else:
                print(f"✗ Python implementation failed: {result.stderr}")
                return None
                
        except subprocess.TimeoutExpired:
            print("✗ Python benchmark timed out")
            return None
        except Exception as e:
            print(f"✗ Error running Python benchmark: {e}")
            return None
    
    def _parse_rust_output(self, output: str) -> int:
        """Parse Rust output to extract number of files processed."""
        # Look for patterns in the output that indicate files processed
        lines = output.split('\n')
        for line in lines:
            if "Total metadata files found:" in line:
                # Extract number from line like "Total metadata files found: 1"
                parts = line.split(':')
                if len(parts) > 1:
                    try:
                        return int(parts[1].strip())
                    except ValueError:
                        pass
            elif "Processing" in line and "metadata files" in line:
                # Extract from line like "Processing 1 metadata files..."
                words = line.split()
                for i, word in enumerate(words):
                    if word == "Processing" and i + 1 < len(words):
                        try:
                            return int(words[i + 1])
                        except ValueError:
                            pass
        return 0
    
    def _parse_python_output(self, output: str) -> int:
        """Parse Python output to extract number of files processed."""
        # Look for patterns in the output that indicate files processed
        lines = output.split('\n')
        for line in lines:
            if "Total metadata files processed:" in line:
                # Extract number from line like "Total metadata files processed: 100"
                parts = line.split(':')
                if len(parts) > 1:
                    try:
                        return int(parts[1].strip())
                    except ValueError:
                        pass
        return 0
    
    def run_comprehensive_benchmarks(self) -> PerformanceReport:
        """Run comprehensive benchmarks comparing Rust and Python implementations."""
        print("=" * 60)
        print("COMPREHENSIVE PERFORMANCE BENCHMARKS")
        print("=" * 60)
        
        # Build Rust binary first
        if not self.build_rust_binary():
            print("Cannot proceed without Rust binary")
            sys.exit(1)
        
        rust_results = []
        python_results = []
        
        # Test with different dataset sizes
        dataset_sizes = [10, 50, 100, 500]
        
        with tempfile.TemporaryDirectory() as temp_dir:
            temp_path = Path(temp_dir)
            
            for size in dataset_sizes:
                print(f"\n--- Testing with {size} files ---")
                
                # Create test dataset
                dataset_path = self.create_test_dataset(size, temp_path)
                
                # Run Rust benchmark
                rust_result = self.run_rust_benchmark(dataset_path, size)
                if rust_result:
                    rust_results.append(rust_result)
                    print(f"✓ Rust: {rust_result.execution_time:.2f}s, {rust_result.throughput:.1f} files/sec")
                
                # Run Python benchmark
                python_result = self.run_python_benchmark(dataset_path, size)
                if python_result:
                    python_results.append(python_result)
                    print(f"✓ Python: {python_result.execution_time:.2f}s, {python_result.throughput:.1f} files/sec")
                
                # Calculate speedup
                if rust_result and python_result:
                    speedup = python_result.execution_time / rust_result.execution_time
                    print(f"📈 Rust is {speedup:.1f}x faster than Python")
        
        # Generate comparison summary
        comparison_summary = self._generate_comparison_summary(rust_results, python_results)
        
        # Generate optimization recommendations
        optimization_recommendations = self._generate_optimization_recommendations(rust_results, python_results)
        
        return PerformanceReport(
            rust_results=rust_results,
            python_results=python_results,
            comparison_summary=comparison_summary,
            optimization_recommendations=optimization_recommendations
        )
    
    def _generate_comparison_summary(self, rust_results: List[BenchmarkResult], python_results: List[BenchmarkResult]) -> Dict[str, float]:
        """Generate summary statistics comparing implementations."""
        summary = {}
        
        if rust_results and python_results:
            # Calculate average speedup
            speedups = []
            for rust_result in rust_results:
                for python_result in python_results:
                    if rust_result.dataset_size == python_result.dataset_size:
                        speedup = python_result.execution_time / rust_result.execution_time
                        speedups.append(speedup)
            
            if speedups:
                summary["average_speedup"] = statistics.mean(speedups)
                summary["min_speedup"] = min(speedups)
                summary["max_speedup"] = max(speedups)
            
            # Calculate throughput comparison
            rust_throughputs = [r.throughput for r in rust_results]
            python_throughputs = [r.throughput for r in python_results]
            
            if rust_throughputs and python_throughputs:
                summary["rust_avg_throughput"] = statistics.mean(rust_throughputs)
                summary["python_avg_throughput"] = statistics.mean(python_throughputs)
                summary["throughput_improvement"] = summary["rust_avg_throughput"] / summary["python_avg_throughput"]
        
        return summary
    
    def _generate_optimization_recommendations(self, rust_results: List[BenchmarkResult], python_results: List[BenchmarkResult]) -> List[str]:
        """Generate optimization recommendations based on benchmark results."""
        recommendations = []
        
        if rust_results:
            # Analyze Rust performance patterns
            throughputs = [r.throughput for r in rust_results]
            if throughputs:
                avg_throughput = statistics.mean(throughputs)
                
                if avg_throughput < 100:  # files per second
                    recommendations.append("Consider parallel processing with rayon crate for improved throughput")
                
                if any(r.execution_time > 10 for r in rust_results):
                    recommendations.append("Investigate I/O bottlenecks for large datasets")
                
                # Check for performance degradation with larger datasets
                if len(throughputs) > 1:
                    throughput_trend = throughputs[-1] / throughputs[0]
                    if throughput_trend < 0.8:  # 20% degradation
                        recommendations.append("Performance degrades with larger datasets - investigate memory usage")
        
        if not recommendations:
            recommendations.append("Performance is already well-optimized")
        
        return recommendations
    
    def save_report(self, report: PerformanceReport, output_path: Path):
        """Save the performance report to a JSON file."""
        report_data = {
            "rust_results": [asdict(r) for r in report.rust_results],
            "python_results": [asdict(r) for r in report.python_results],
            "comparison_summary": report.comparison_summary,
            "optimization_recommendations": report.optimization_recommendations,
            "generated_at": time.strftime("%Y-%m-%d %H:%M:%S")
        }
        
        with open(output_path, 'w') as f:
            json.dump(report_data, f, indent=2)
        
        print(f"\n📊 Performance report saved to: {output_path}")
    
    def print_report(self, report: PerformanceReport):
        """Print a formatted performance report to the console."""
        print("\n" + "=" * 60)
        print("PERFORMANCE REPORT SUMMARY")
        print("=" * 60)
        
        # Print comparison summary
        if report.comparison_summary:
            print("\n📈 Performance Comparison:")
            for key, value in report.comparison_summary.items():
                if "speedup" in key or "improvement" in key:
                    print(f"  {key.replace('_', ' ').title()}: {value:.2f}x")
                else:
                    print(f"  {key.replace('_', ' ').title()}: {value:.1f}")
        
        # Print optimization recommendations
        if report.optimization_recommendations:
            print("\n🔧 Optimization Recommendations:")
            for i, recommendation in enumerate(report.optimization_recommendations, 1):
                print(f"  {i}. {recommendation}")
        
        # Print detailed results
        print("\n📊 Detailed Results:")
        print("\nRust Implementation:")
        for result in report.rust_results:
            print(f"  Dataset {result.dataset_size}: {result.execution_time:.2f}s, {result.throughput:.1f} files/sec")
        
        print("\nPython Implementation:")
        for result in report.python_results:
            print(f"  Dataset {result.dataset_size}: {result.execution_time:.2f}s, {result.throughput:.1f} files/sec")


def main():
    """Main entry point for the performance profiling script."""
    workspace_dir = Path(__file__).parent.parent
    
    print("Google Photos Timestamp Updater - Performance Profiler")
    print(f"Workspace: {workspace_dir}")
    
    profiler = PerformanceProfiler(workspace_dir)
    
    try:
        # Run comprehensive benchmarks
        report = profiler.run_comprehensive_benchmarks()
        
        # Print report to console
        profiler.print_report(report)
        
        # Save report to file
        report_path = workspace_dir / "performance_report.json"
        profiler.save_report(report, report_path)
        
        print("\n✅ Performance profiling completed successfully!")
        
    except KeyboardInterrupt:
        print("\n❌ Performance profiling interrupted by user")
        sys.exit(1)
    except Exception as e:
        print(f"\n❌ Error during performance profiling: {e}")
        sys.exit(1)


if __name__ == "__main__":
    main()