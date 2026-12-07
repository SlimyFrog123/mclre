//! Test binary for panic hook integration testing.
//! This binary initializes crash reporting with a provided directory and then panics.

use std::env;
use std::path::PathBuf;

mod crash_reporting;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <crash-report-dir>", args[0]);
        std::process::exit(1);
    }

    let crash_dir = PathBuf::from(&args[1]);
    crash_reporting::init_crash_reporting(Some(crash_dir));

    // Give a moment for initialization
    std::thread::sleep(std::time::Duration::from_millis(100));

    // Panic with a distinctive message
    panic!("MCLRE_INTEGRATION_TEST_PANIC: This is a controlled panic for integration testing");
}
