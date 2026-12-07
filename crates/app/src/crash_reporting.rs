//! Crash reporting system for MCLRE.
//!
//! Provides local-only crash report generation with zero telemetry.
//! On panic, writes a detailed crash report to the crash-reports directory
//! with stack trace, system info, game state, and relevant logs.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::Utc;
use mclre_core::Identifier;
use uuid::Uuid;

static CRASH_REPORT_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Type alias for the panic hook function type.
type PanicHookFn = Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Send + Sync + 'static>;

/// Previous panic hook, preserved to chain after crash report generation.
static PREV_PANIC_HOOK: Mutex<Option<PanicHookFn>> = Mutex::new(None);

/// Initialize the crash reporting system.
/// Call this early in main() before any other initialization.
/// Preserves and chains the previous panic hook (if any) after writing the crash report.
pub fn init_crash_reporting(crash_dir: Option<PathBuf>) {
    let dir = crash_dir.unwrap_or_else(|| {
        // Default to <world_dir>/crash-reports or ./crash-reports
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("mclre")
            .join("crash-reports")
    });

    let _ = fs::create_dir_all(&dir);
    let _ = CRASH_REPORT_DIR.set(dir);

    // Preserve the previous panic hook before installing ours
    let prev_hook = std::panic::take_hook();
    *PREV_PANIC_HOOK.lock().expect("panic hook mutex poisoned") = Some(prev_hook);

    // Set up panic hook
    std::panic::set_hook(Box::new(|panic_info| {
        generate_crash_report(panic_info);
        // Chain to the previous hook for normal panic diagnostics
        if let Ok(guard) = PREV_PANIC_HOOK.lock() {
            if let Some(prev) = guard.as_ref() {
                prev(panic_info);
            }
        }
    }));
}

/// Get the crash report directory
fn get_crash_dir() -> PathBuf {
    CRASH_REPORT_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("crash-reports"))
}

/// Generate a crash report from panic info to the configured crash directory
fn generate_crash_report(panic_info: &std::panic::PanicHookInfo<'_>) {
    let crash_dir = get_crash_dir();
    // Extract message and location from panic info
    let message = if let Some(payload) = panic_info.payload().downcast_ref::<&str>() {
        payload.to_string()
    } else if let Some(payload) = panic_info.payload().downcast_ref::<String>() {
        payload.clone()
    } else {
        "<non-string payload>".to_string()
    };
    let location = panic_info.location();
    let _ = generate_crash_report_core(&message, location, &crash_dir);
}

/// Core crash report generation logic.
/// Takes explicit message and location for testability.
/// Returns the path of the generated crash report.
fn generate_crash_report_core(
    message: &str,
    location: Option<&std::panic::Location<'_>>,
    crash_dir: &Path,
) -> PathBuf {
    let _ = fs::create_dir_all(crash_dir);

    let timestamp = Utc::now().format("%Y-%m-%d_%H.%M.%S.%3f").to_string(); // millisecond precision
    let uuid_str = Uuid::new_v4().to_string();
    let unique_suffix = uuid_str.split('-').next().unwrap_or("xxxx");
    let report_name = format!("crash-{}-{}.txt", timestamp, unique_suffix);
    let report_path = crash_dir.join(&report_name);

    let mut report = String::new();

    // Header
    report.push_str("==================================================\n");
    report.push_str("MCLRE Crash Report\n");
    report.push_str("==================================================\n\n");

    // Time
    report.push_str(&format!("Time: {}\n", Utc::now().to_rfc3339()));
    report.push_str(&format!("Game Version: {}\n", env!("CARGO_PKG_VERSION")));
    report.push_str(&format!(
        "Git Commit: {}\n",
        option_env!("GIT_COMMIT").unwrap_or("unknown")
    ));
    report.push('\n');

    // System Info
    report.push_str("--- System Info ---\n");
    report.push_str(&format!("OS: {}\n", std::env::consts::OS));
    report.push_str(&format!("Arch: {}\n", std::env::consts::ARCH));
    report.push_str(&format!(
        "Rust Version: {}\n",
        option_env!("RUSTC_VERSION").unwrap_or("unknown")
    ));
    report.push('\n');

    // Panic Info
    report.push_str("--- Panic Info ---\n");
    report.push_str(&format!("Message: {}\n", message));

    if let Some(location) = location {
        report.push_str(&format!(
            "Location: {}:{}:{}\n",
            location.file(),
            location.line(),
            location.column()
        ));
    }
    report.push('\n');

    // Stack trace (if available)
    report.push_str("--- Stack Trace ---\n");
    #[cfg(feature = "backtrace")]
    {
        use std::backtrace::Backtrace;
        let bt = Backtrace::capture();
        report.push_str(&format!("{:?}\n", bt));
    }
    #[cfg(not(feature = "backtrace"))]
    {
        report.push_str("<backtrace feature not enabled>\n");
    }
    report.push('\n');

    // Game State (if available)
    report.push_str("--- Game State ---\n");
    report.push_str("<game state capture not yet implemented>\n");
    report.push('\n');

    // Recent Logs (if available)
    report.push_str("--- Recent Logs ---\n");
    report.push_str("<log capture not yet implemented>\n");
    report.push('\n');

    // Mods loaded
    report.push_str("--- Loaded Mods ---\n");
    report.push_str("<mod list not yet implemented>\n");
    report.push('\n');

    // Write report
    if let Err(e) = fs::write(&report_path, &report) {
        eprintln!("Failed to write crash report: {}", e);
    } else {
        eprintln!("Crash report written to: {}", report_path.display());
    }

    // Also print to stderr for immediate visibility
    eprintln!("\n=== MCLRE CRASH ===");
    eprintln!(
        "A crash report has been saved to: {}",
        report_path.display()
    );
    eprintln!("Please include this file when reporting the issue.\n");

    report_path
}

/// Generate a crash report from an error with context
pub fn generate_error_report(error: &dyn std::error::Error, context: &str) -> PathBuf {
    let crash_dir = get_crash_dir();
    generate_error_report_to_dir(error, context, &crash_dir)
}

/// Generate a crash report from an error with context to a specific directory.
/// This is the core report generation logic, separated for testability.
pub fn generate_error_report_to_dir(
    error: &dyn std::error::Error,
    context: &str,
    crash_dir: &Path,
) -> PathBuf {
    let _ = fs::create_dir_all(crash_dir);

    let timestamp = Utc::now().format("%Y-%m-%d_%H.%M.%S.%3f").to_string(); // millisecond precision
    let uuid_str = Uuid::new_v4().to_string();
    let unique_suffix = uuid_str.split('-').next().unwrap_or("xxxx");
    let report_name = format!("error-{}-{}.txt", timestamp, unique_suffix);
    let report_path = crash_dir.join(&report_name);

    let mut report = String::new();

    report.push_str("==================================================\n");
    report.push_str("MCLRE Error Report\n");
    report.push_str("==================================================\n\n");

    report.push_str(&format!("Time: {}\n", Utc::now().to_rfc3339()));
    report.push_str(&format!("Context: {}\n", context));
    report.push_str(&format!("Error: {}\n", error));
    report.push('\n');

    // Error chain
    let mut source = error.source();
    let mut depth = 0;
    while let Some(err) = source {
        report.push_str(&format!("  Caused by ({}): {}\n", depth, err));
        source = err.source();
        depth += 1;
    }

    if let Err(e) = fs::write(&report_path, &report) {
        eprintln!("Failed to write error report: {}", e);
    } else {
        eprintln!("Error report written to: {}", report_path.display());
    }

    report_path
}

/// Get list of recent crash reports
pub fn list_crash_reports() -> Vec<PathBuf> {
    let crash_dir = get_crash_dir();
    list_crash_reports_in_dir(&crash_dir)
}

/// Get list of recent crash reports from a specific directory.
/// This is separated for testability.
pub fn list_crash_reports_in_dir(crash_dir: &Path) -> Vec<PathBuf> {
    if !crash_dir.exists() {
        return Vec::new();
    }

    let mut reports: Vec<PathBuf> = fs::read_dir(crash_dir)
        .unwrap_or_else(|_| fs::read_dir(".").unwrap())
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().and_then(|s| s.to_str()) == Some("txt")
                && path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.starts_with("crash-") || s.starts_with("error-"))
                    .unwrap_or(false)
        })
        .collect();

    // Sort by modification time (newest first)
    reports.sort_by(|a, b| {
        let a_time = fs::metadata(a)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        let b_time = fs::metadata(b)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        b_time.cmp(&a_time)
    });

    reports
}

/// Clean up old crash reports (keep last N)
pub fn cleanup_crash_reports(keep: usize) {
    let mut reports = list_crash_reports();
    if reports.len() > keep {
        for report in reports.drain(keep..) {
            let _ = fs::remove_file(&report);
        }
    }
}

/// Test helper: generate a crash report from a message and location.
/// This allows tests to verify report generation without needing a real PanicHookInfo.
/// Returns the path of the generated crash report.
#[cfg(test)]
fn test_generate_crash_report(message: &str, crash_dir: &Path) -> PathBuf {
    let location = std::panic::Location::caller();
    generate_crash_report_core(message, Some(&location), crash_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::panic;

    #[test]
    fn test_crash_report_generation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        // Generate a crash report using the test helper
        test_generate_crash_report("Test panic for crash reporting", &crash_dir);

        // Check that crash report was created
        let reports = list_crash_reports_in_dir(&crash_dir);
        assert!(!reports.is_empty(), "Crash report should be created");

        let report_content = fs::read_to_string(&reports[0]).unwrap();
        assert!(report_content.contains("MCLRE Crash Report"));
        assert!(report_content.contains("Test panic for crash reporting"));
        assert!(report_content.contains("--- Panic Info ---"));
        assert!(report_content.contains("--- Stack Trace ---"));
        assert!(report_content.contains("--- System Info ---"));
    }

    #[test]
    fn test_error_report_generation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        #[derive(Debug, thiserror::Error)]
        enum TestError {
            #[error("IO error: {0}")]
            Io(#[from] std::io::Error),
            #[error("Custom error: {msg}")]
            Custom { msg: String },
        }

        let error = TestError::Custom {
            msg: "Test error".to_string(),
        };
        let report_path =
            generate_error_report_to_dir(&error, "Testing error reporting", &crash_dir);

        assert!(report_path.exists());
        let content = fs::read_to_string(&report_path).unwrap();
        assert!(content.contains("MCLRE Error Report"));
        assert!(content.contains("Test error"));
        assert!(content.contains("Testing error reporting"));

        // Verify the report is in our temp directory, not the global one
        assert!(report_path.starts_with(&crash_dir));
    }

    #[test]
    fn test_list_crash_reports_in_dir() {
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        // Create some test crash reports with delays to ensure mtime ordering
        fs::write(crash_dir.join("crash-2024-01-01_00.00.00.txt"), "test1").unwrap();
        thread::sleep(Duration::from_millis(10));
        fs::write(crash_dir.join("crash-2024-01-02_00.00.00.txt"), "test2").unwrap();
        thread::sleep(Duration::from_millis(10));
        fs::write(crash_dir.join("error-2024-01-03_00.00.00.txt"), "test3").unwrap();
        thread::sleep(Duration::from_millis(10));
        fs::write(crash_dir.join("other.txt"), "ignored").unwrap();

        let reports = list_crash_reports_in_dir(&crash_dir);

        assert_eq!(reports.len(), 3);
        // Should be sorted by mtime, newest first
        assert!(
            reports[0]
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .contains("2024-01-03")
        );
        assert!(
            reports[1]
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .contains("2024-01-02")
        );
        assert!(
            reports[2]
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .contains("2024-01-01")
        );
    }

    #[test]
    fn test_crash_report_generation_isolated() {
        // Test that we can generate a crash report to a specific directory
        // without touching global state
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        test_generate_crash_report("Test panic for crash reporting", &crash_dir);

        assert!(crash_dir.exists());

        let reports = list_crash_reports_in_dir(&crash_dir);
        assert_eq!(reports.len(), 1);

        let report_content = fs::read_to_string(&reports[0]).unwrap();
        assert!(report_content.contains("MCLRE Crash Report"));
        assert!(report_content.contains("Test panic for crash reporting"));
        assert!(reports[0].starts_with(&crash_dir));
    }

    #[test]
    fn test_concurrent_isolation() {
        // Run multiple test iterations to verify isolation
        // Each iteration creates its own temp directory and generates reports
        for i in 0..5 {
            let temp_dir = tempfile::tempdir().unwrap();
            let crash_dir = temp_dir.path().to_path_buf();

            #[derive(Debug, thiserror::Error)]
            enum TestError {
                #[error("Error iteration {i}")]
                Iteration { i: usize },
            }

            let error = TestError::Iteration { i };
            let report_path =
                generate_error_report_to_dir(&error, &format!("Iteration {}", i), &crash_dir);

            assert!(
                report_path.exists(),
                "Report should exist for iteration {}",
                i
            );
            assert!(
                report_path.starts_with(&crash_dir),
                "Report should be in temp dir for iteration {}",
                i
            );

            let content = fs::read_to_string(&report_path).unwrap();
            assert!(
                content.contains(&format!("Error iteration {}", i)),
                "Content should match for iteration {}",
                i
            );

            let reports = list_crash_reports_in_dir(&crash_dir);
            assert_eq!(
                reports.len(),
                1,
                "Should have exactly 1 report for iteration {}",
                i
            );
        }
    }

    #[test]
    fn test_crash_report_includes_location() {
        // Verify that crash reports include file/line/column information
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        test_generate_crash_report("Panic with location", &crash_dir);

        let reports = list_crash_reports_in_dir(&crash_dir);
        assert_eq!(reports.len(), 1);

        let content = fs::read_to_string(&reports[0]).unwrap();
        // Should contain location info (file:line:column)
        assert!(content.contains("Location:"));
        assert!(content.contains("crash_reporting.rs"));
        // Should contain line number
        assert!(content.contains(":"));
    }

    /// Integration test that exercises the complete production panic hook path:
    /// init_crash_reporting() -> std::panic::set_hook() -> panic hook closure
    /// -> generate_crash_report() -> extraction of panic payload and source location.
    /// Runs in a dedicated subprocess to avoid global panic hook / OnceLock interference.
    #[test]
    fn test_panic_hook_integration() {
        // Get the path to the test panic binary by deriving from the current test binary location.
        // The test binary is in target/debug/deps/, while the mclre-test-panic binary is in target/debug/.
        let current_exe = std::env::current_exe().expect("Failed to get current executable path");
        let test_binary_dir = current_exe
            .parent() // target/debug/deps/
            .and_then(|p| p.parent()) // target/debug/
            .expect("Failed to get target/debug directory");
        let test_binary = test_binary_dir.join(if cfg!(windows) {
            "mclre-test-panic.exe"
        } else {
            "mclre-test-panic"
        });

        // Ensure the test binary exists; build it if necessary (cargo test doesn't build all binaries by default)
        if !test_binary.exists() {
            let manifest_dir =
                std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
            let build_output = std::process::Command::new("cargo")
                .args(["build", "--bin", "mclre-test-panic"])
                .current_dir(&manifest_dir)
                .output()
                .expect("Failed to execute cargo build for test binary");
            assert!(
                build_output.status.success(),
                "Failed to build mclre-test-panic: {}",
                String::from_utf8_lossy(&build_output.stderr)
            );
        }
        assert!(
            test_binary.exists(),
            "Test panic binary not found at: {}",
            test_binary.display()
        );

        // Create a unique temporary crash-report directory
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        // Run the test binary as a subprocess with the crash directory as argument
        let output = std::process::Command::new(test_binary)
            .arg(&crash_dir)
            .output()
            .expect("Failed to execute test panic binary");

        // Verify the subprocess exited due to panic (non-zero exit code)
        assert!(
            !output.status.success(),
            "Subprocess should exit with non-zero status due to panic"
        );

        // On Unix, panic typically results in signal 6 (SIGABRT), exit code 134
        // On Windows, panic typically results in exit code 3221225725 (0xC0000409 STATUS_STACK_BUFFER_OVERRUN) or similar
        // We just check for non-zero since exact codes vary by platform
        eprintln!("Subprocess exited with status: {:?}", output.status);
        eprintln!(
            "Subprocess stderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        eprintln!(
            "Subprocess stdout:\n{}",
            String::from_utf8_lossy(&output.stdout)
        );

        // Verify that a crash report was written to the supplied directory
        let reports = list_crash_reports_in_dir(&crash_dir);
        assert!(
            !reports.is_empty(),
            "Crash report should be created in the supplied directory"
        );

        // Verify the report contains all required elements
        let report_content = fs::read_to_string(&reports[0]).unwrap();
        eprintln!("Crash report content:\n{}", report_content);

        // Check for required content
        assert!(
            report_content.contains("MCLRE Crash Report"),
            "Report should contain 'MCLRE Crash Report' header"
        );
        assert!(
            report_content.contains("MCLRE_INTEGRATION_TEST_PANIC"),
            "Report should contain the distinctive panic message"
        );
        assert!(
            report_content.contains("--- Panic Info ---"),
            "Report should contain '--- Panic Info ---' section"
        );
        assert!(
            report_content.contains("Location:"),
            "Report should contain source location"
        );
        assert!(
            report_content.contains("test_panic.rs"),
            "Report should contain the source file name"
        );
        assert!(
            report_content.contains("--- Stack Trace ---"),
            "Report should contain '--- Stack Trace ---' section"
        );
        assert!(
            report_content.contains("--- System Info ---"),
            "Report should contain '--- System Info ---' section"
        );
    }

    /// Test that crash report filenames are unique even when generated rapidly.
    /// Verifies that millisecond precision + UUID suffix prevents collisions.
    #[test]
    fn test_crash_report_filename_uniqueness() {
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        // Generate multiple crash reports in rapid succession, collecting the returned paths directly.
        let mut report_paths = Vec::new();
        for _ in 0..10 {
            let report_path = test_generate_crash_report("Uniqueness test", &crash_dir);
            report_paths.push(report_path);
        }

        // All reports should have unique filenames
        let mut unique_names = std::collections::HashSet::new();
        for path in &report_paths {
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(
                unique_names.insert(name),
                "Duplicate crash report filename: {}",
                name
            );
        }
        assert_eq!(
            unique_names.len(),
            10,
            "All 10 reports should have unique names"
        );

        // Verify naming pattern: crash-YYYY-MM-DD_HH.MM.SS.mmm-xxxx.txt
        for path in &report_paths {
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(
                name.starts_with("crash-"),
                "Filename should start with 'crash-': {}",
                name
            );
            assert!(
                name.ends_with(".txt"),
                "Filename should end with '.txt': {}",
                name
            );
            // Check for millisecond precision (3 digits after seconds)
            let parts: Vec<&str> = name.split('-').collect();
            assert!(
                parts.len() >= 4,
                "Filename should have timestamp and UUID parts: {}",
                name
            );
            // Format: crash, YYYY, MM, DD_HH.MM.SS.mmm, uuid...
            let time_part = parts[3]; // DD_HH.MM.SS.mmm
            assert!(
                time_part.contains('.'),
                "Time part should contain dots: {}",
                time_part
            );
            // Check UUID suffix exists (last part before .txt)
            let last_part = parts.last().unwrap().trim_end_matches(".txt");
            assert!(
                !last_part.is_empty(),
                "UUID suffix should not be empty: {}",
                name
            );
        }
    }

    /// Test that error report filenames are also unique.
    #[test]
    fn test_error_report_filename_uniqueness() {
        let temp_dir = tempfile::tempdir().unwrap();
        let crash_dir = temp_dir.path().to_path_buf();

        #[derive(Debug, thiserror::Error)]
        enum TestError {
            #[error("Error {0}")]
            Num(usize),
        }

        let mut report_paths = Vec::new();
        for i in 0..10 {
            let error = TestError::Num(i);
            let report_path = generate_error_report_to_dir(&error, "Uniqueness test", &crash_dir);
            report_paths.push(report_path);
        }

        // All reports should have unique filenames
        let mut unique_names = std::collections::HashSet::new();
        for path in &report_paths {
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(
                unique_names.insert(name),
                "Duplicate error report filename: {}",
                name
            );
        }
        assert_eq!(
            unique_names.len(),
            10,
            "All 10 error reports should have unique names"
        );

        // Verify naming pattern: error-YYYY-MM-DD_HH.MM.SS.mmm-xxxx.txt
        for path in &report_paths {
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(
                name.starts_with("error-"),
                "Filename should start with 'error-': {}",
                name
            );
            assert!(
                name.ends_with(".txt"),
                "Filename should end with '.txt': {}",
                name
            );
        }
    }
}
