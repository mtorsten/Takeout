#!/bin/bash

# Performance Benchmarking Script for Google Photos Timestamp Updater
# This script runs comprehensive benchmarks and generates performance reports

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"

echo "=== Google Photos Timestamp Updater - Performance Benchmarks ==="
echo "Project Directory: $PROJECT_DIR"
echo

# Function to check if a command exists
command_exists() {
    command -v "$1" >/dev/null 2>&1
}

# Check prerequisites
echo "Checking prerequisites..."

if ! command_exists cargo; then
    echo "❌ Error: cargo is not installed. Please install Rust."
    exit 1
fi

if ! command_exists python; then
    echo "❌ Error: python is not installed."
    exit 1
fi

echo "✅ Prerequisites check passed"
echo

# Build the project in release mode
echo "Building Rust project in release mode..."
cd "$PROJECT_DIR"

if ! cargo build --release; then
    echo "❌ Error: Failed to build Rust project"
    exit 1
fi

echo "✅ Rust project built successfully"
echo

# Run Criterion benchmarks
echo "Running Criterion benchmarks..."

if ! cargo bench; then
    echo "❌ Error: Criterion benchmarks failed"
    exit 1
fi

echo "✅ Criterion benchmarks completed"
echo

# Run Python performance comparison
echo "Running Python performance comparison..."

if [ -f "$SCRIPT_DIR/profile_performance.py" ]; then
    if ! python "$SCRIPT_DIR/profile_performance.py"; then
        echo "⚠️  Warning: Python performance comparison failed"
    else
        echo "✅ Python performance comparison completed"
    fi
else
    echo "⚠️  Warning: Python profiling script not found"
fi

echo

# Generate benchmark report
echo "Generating benchmark report..."

REPORT_DIR="$PROJECT_DIR/benchmark_reports"
mkdir -p "$REPORT_DIR"

TIMESTAMP=$(date +"%Y%m%d_%H%M%S")
REPORT_FILE="$REPORT_DIR/benchmark_report_$TIMESTAMP.md"

cat > "$REPORT_FILE" << EOF
# Performance Benchmark Report

Generated on: $(date)
Rust Version: $(rustc --version)
Python Version: $(python --version 2>&1)

## System Information

- OS: $(uname -s)
- Architecture: $(uname -m)
- CPU: $(grep -m1 "model name" /proc/cpuinfo 2>/dev/null | cut -d: -f2 | xargs || echo "Unknown")
- Memory: $(free -h 2>/dev/null | grep Mem | awk '{print $2}' || echo "Unknown")

## Benchmark Results

### Criterion Benchmarks

The detailed Criterion benchmark results are available in the \`target/criterion\` directory.
Open \`target/criterion/report/index.html\` in a web browser to view interactive charts.

### Key Performance Metrics

EOF

# Add Criterion results summary if available
if [ -d "$PROJECT_DIR/target/criterion" ]; then
    echo "- Criterion benchmarks completed successfully" >> "$REPORT_FILE"
    echo "- Results saved to: target/criterion/report/index.html" >> "$REPORT_FILE"
else
    echo "- Criterion benchmarks: Not available" >> "$REPORT_FILE"
fi

# Add Python comparison results if available
if [ -f "$PROJECT_DIR/performance_report.json" ]; then
    echo "- Python comparison: Completed (see performance_report.json)" >> "$REPORT_FILE"
else
    echo "- Python comparison: Not available" >> "$REPORT_FILE"
fi

cat >> "$REPORT_FILE" << EOF

## Optimization Recommendations

Based on the benchmark results:

1. **Hot Path Optimization**: Focus on optimizing JSON parsing and file I/O operations
2. **Memory Usage**: Monitor memory consumption for large datasets
3. **Parallel Processing**: Consider using rayon for parallel file processing
4. **I/O Optimization**: Batch file operations where possible

## Files Generated

- Criterion HTML Report: \`target/criterion/report/index.html\`
- Performance JSON Report: \`performance_report.json\` (if Python comparison ran)
- This Report: \`$REPORT_FILE\`

## Running Benchmarks

To run benchmarks manually:

\`\`\`bash
# Run Criterion benchmarks
cargo bench

# Run Python performance comparison
python scripts/profile_performance.py

# Run this script
./scripts/run_benchmarks.sh
\`\`\`

EOF

echo "✅ Benchmark report generated: $REPORT_FILE"
echo

# Open Criterion report if available
if [ -d "$PROJECT_DIR/target/criterion" ] && command_exists xdg-open; then
    echo "Opening Criterion HTML report..."
    xdg-open "$PROJECT_DIR/target/criterion/report/index.html" 2>/dev/null || true
elif [ -d "$PROJECT_DIR/target/criterion" ] && command_exists open; then
    echo "Opening Criterion HTML report..."
    open "$PROJECT_DIR/target/criterion/report/index.html" 2>/dev/null || true
fi

echo "=== Benchmark Summary ==="
echo "✅ Rust benchmarks: Completed"
echo "📊 Criterion report: target/criterion/report/index.html"
echo "📋 Summary report: $REPORT_FILE"

if [ -f "$PROJECT_DIR/performance_report.json" ]; then
    echo "🐍 Python comparison: performance_report.json"
fi

echo
echo "🎉 All benchmarks completed successfully!"
echo "Check the generated reports for detailed performance analysis."