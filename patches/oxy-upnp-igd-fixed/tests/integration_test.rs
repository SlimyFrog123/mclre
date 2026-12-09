/* This file is part of oxy-upnp-igd
 *
 * Copyright (C) 2026 Gioacchino Mazzurco <gio@polymathes.cc>
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU Affero General Public License for more details.
 *
 * You should have received a copy of the GNU Affero General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */

//! UPnP integration tests that call the bash test script
//! because of dependencies and reliance on local network topology it is
//! ignored by default and run only on specific request.
//!
//! Run with:
//!   cargo test --package oxy_upnp_igd --test integration_test -- --ignored
//!
//! Or directly:
//!   bash oxy-upnp-igd/tests/upnp-test.sh

use std::{process::Command, time::Duration};
use smol::{block_on, Executor};

/// Simple test to verify async_channel behavior: dropping sender causes try_recv to return Closed.
#[test]
fn test_async_channel_closed_on_sender_drop() {
    block_on(async {
        use async_channel::{bounded, TryRecvError};

        let (tx, rx) = bounded::<()>(1);

        // Initially, channel is empty
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));

        // Drop the sender
        drop(tx);

        // Now try_recv should return Closed
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Closed)));

        println!("✓ async_channel works correctly: dropping sender closes channel");
    })
}

#[test]
#[ignore]
fn test_upnp_integration() {
    // Run the UPnP integration test script
    // The script will automatically detect if a gateway is available
    // and run either happy path tests or error handling tests
    let test_script = format!("{}/tests/upnp-test.sh", env!("CARGO_MANIFEST_DIR"));
    let status = Command::new("bash")
        .arg(&test_script)
        .status()
        .expect("Failed to execute test script");

    assert!(status.success(), "UPnP integration test failed");
}

/// Test that the background renewal task stops when the handle is dropped.
///
/// This test verifies that:
/// 1. The background task is started when the handle is created
/// 2. The task exits when the handle (and its shutdown sender) is dropped
/// 3. The exit callback is invoked when the task stops
///
/// This is important for preventing memory leaks and ensuring proper cleanup.
///
/// This test works regardless of whether a gateway is available - it only
/// tests that the background task properly exits when the handle is dropped.
#[test]
fn test_renewal_task_stops_when_handle_dropped() {
    use oxy_upnp_igd::{Protocol, RenewalConfig};
    use std::sync::Arc;

    block_on(async {
        // Create a new executor
        let ex = Arc::new(Executor::new());

        // Create a channel to detect when the task exits
        let (exit_tx, exit_rx) = async_channel::bounded::<()>(1);

        // Create a handle with an exit callback
        let config = RenewalConfig {
            internal_port: 0, // Let the router choose an available port
            external_port: 0,
            protocol: Protocol::TCP,
            description: "test_renewal_task_cleanup".to_string(),
            gateway: None, // Will try to discover
            lease_duration: 3600,
        };

        // Use a very short interval to make the test faster
        let handle = oxy_upnp_igd::RenewalHandle::start_with_callback(
            ex.clone(),
            config,
            Duration::from_millis(100), // Short interval for faster testing
            Duration::from_millis(100), // Short discovery timeout
            Some(Box::new(move || {
                // Send a signal when the task exits
                println!("DEBUG: Exit callback invoked!");
                let _ = exit_tx.try_send(());
            })),
        );

        // Give the task time to start and complete initial discovery (if any)
        ex.run(async {
            // Run a few ticks to let the renewal task start
            for _ in 0..10 {
                smol::Timer::after(Duration::from_millis(50)).await;
            }
        })
        .await;

        println!("DEBUG: About to drop handle");
        // Drop the handle - this should signal the task to stop
        drop(handle);
        println!("DEBUG: Handle dropped");

        // Run the executor a bit more to let the task process the shutdown
        // and wait for the exit callback
        ex.run(async {
            // Give the task time to notice the shutdown and invoke callback
            let mut received = false;
            for _ in 0..50 {
                smol::Timer::after(Duration::from_millis(50)).await;
                if exit_rx.try_recv().is_ok() {
                    received = true;
                    break;
                }
            }
            assert!(received, "Background task did not stop when handle was dropped");
        })
        .await;

        // If we got here without timeout, the callback was invoked
        println!("✓ Background task stopped cleanly when handle was dropped");
    });
}
