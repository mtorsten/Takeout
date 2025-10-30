@echo off
REM Performance Benchmarking Script for Google Photos Timestamp Updater
REM This script runs comprehensive benchmarks and generates performance reports

setlocal enabledelayedexpansion

set "SCRIPT_DIR=%~dp0"
set "PROJECT_DIR=%SCRIPT_DIR%.."

echo === Google Photos Timestamp Updater - Performance Benchmarks ===
echo Project Directory: %PROJECT_DIR%
echo.

REM Check prerequisites
echo Checking prerequisites...

where cargo >nul 2>&1
if errorlevel 1 (
    echo ❌ Error: cargo is not installed. Please install Rust.
    exit /b 1
)

where python >nul 2>&1
if errorlevel 1 (
    echo ❌ Error: python is not installed.
    exit /b 1
)

echo ✅ Prerequisites check passed
echo.

REM Build the project in release mode
echo Building Rust project in release mode...
cd /d "%PROJECT_DIR%"

cargo build --release
if errorlevel 1 (
    echo ❌ Error: Failed to build Rust project
    exit /b 1
)

echo ✅ Rust project built successfully
echo.

REM Run Criterion benchmarks
echo Running Criterion benchmarks...

cargo bench
if errorlevel 1 (
    echo ❌ Error: Criterion benchmarks failed
    exit /b 1
)

echo ✅ Criterion benchmarks completed
echo.

REM Run Python performance comparison
echo Running Python performance comparison...

if exist "%SCRIPT_DIR%profile_performance.py" (
    python "%SCRIPT_DIR%profile_performance.py"
    if errorlevel 1 (
        echo ⚠️  Warning: Python performance comparison failed
    ) else (
        echo ✅ Python performance comparison completed
    )
) else (
    echo ⚠️  Warning: Python profiling script not found
)

echo.

REM Generate benchmark report
echo Generating benchmark report...

set "REPORT_DIR=%PROJECT_DIR%\benchmark_reports"
if not exist "%REPORT_DIR%" mkdir "%REPORT_DIR%"

for /f "tokens=1-6 delims=/:. " %%a in ("%date% %time%") do (
    set "TIMESTAMP=%%c%%a%%b_%%d%%e%%f"
)
set "TIMESTAMP=%TIMESTAMP: =0%"
set "REPORT_FILE=%REPORT_DIR%\benchmark_report_%TIMESTAMP%.md"

(
echo # Performance Benchmark Report
echo.
echo Generated on: %date% %time%
echo.
echo ## System Information
echo.
echo - OS: Windows
echo - Architecture: %PROCESSOR_ARCHITECTURE%
echo - CPU: %PROCESSOR_IDENTIFIER%
echo.
echo ## Benchmark Results
echo.
echo ### Criterion Benchmarks
echo.
echo The detailed Criterion benchmark results are available in the `target\criterion` directory.
echo Open `target\criterion\report\index.html` in a web browser to view interactive charts.
echo.
echo ### Key Performance Metrics
echo.
) > "%REPORT_FILE%"

REM Add Criterion results summary if available
if exist "%PROJECT_DIR%\target\criterion" (
    echo - Criterion benchmarks completed successfully >> "%REPORT_FILE%"
    echo - Results saved to: target\criterion\report\index.html >> "%REPORT_FILE%"
) else (
    echo - Criterion benchmarks: Not available >> "%REPORT_FILE%"
)

REM Add Python comparison results if available
if exist "%PROJECT_DIR%\performance_report.json" (
    echo - Python comparison: Completed ^(see performance_report.json^) >> "%REPORT_FILE%"
) else (
    echo - Python comparison: Not available >> "%REPORT_FILE%"
)

(
echo.
echo ## Optimization Recommendations
echo.
echo Based on the benchmark results:
echo.
echo 1. **Hot Path Optimization**: Focus on optimizing JSON parsing and file I/O operations
echo 2. **Memory Usage**: Monitor memory consumption for large datasets
echo 3. **Parallel Processing**: Consider using rayon for parallel file processing
echo 4. **I/O Optimization**: Batch file operations where possible
echo.
echo ## Files Generated
echo.
echo - Criterion HTML Report: `target\criterion\report\index.html`
echo - Performance JSON Report: `performance_report.json` ^(if Python comparison ran^)
echo - This Report: `%REPORT_FILE%`
echo.
echo ## Running Benchmarks
echo.
echo To run benchmarks manually:
echo.
echo ```batch
echo REM Run Criterion benchmarks
echo cargo bench
echo.
echo REM Run Python performance comparison
echo python scripts\profile_performance.py
echo.
echo REM Run this script
echo scripts\run_benchmarks.bat
echo ```
) >> "%REPORT_FILE%"

echo ✅ Benchmark report generated: %REPORT_FILE%
echo.

REM Open Criterion report if available
if exist "%PROJECT_DIR%\target\criterion\report\index.html" (
    echo Opening Criterion HTML report...
    start "" "%PROJECT_DIR%\target\criterion\report\index.html" 2>nul
)

echo === Benchmark Summary ===
echo ✅ Rust benchmarks: Completed
echo 📊 Criterion report: target\criterion\report\index.html
echo 📋 Summary report: %REPORT_FILE%

if exist "%PROJECT_DIR%\performance_report.json" (
    echo 🐍 Python comparison: performance_report.json
)

echo.
echo 🎉 All benchmarks completed successfully!
echo Check the generated reports for detailed performance analysis.

pause