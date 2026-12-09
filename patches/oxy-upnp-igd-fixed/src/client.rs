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

//! High-level UPnP client API

use crate::error::{Error, Result};
use crate::gateway::Gateway;
use crate::renewal::RenewalHandle;
use crate::ssdp::SsdpDiscovery;
use smol::Executor;
use std::sync::Arc;
use std::time::Duration;

/// Network protocol for port mapping
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protocol {
    TCP,
    UDP,
}

impl Protocol {
    /// Convert protocol to uppercase string for UPnP SOAP requests
    pub fn as_str(&self) -> &'static str {
        match self {
            Protocol::TCP => "TCP",
            Protocol::UDP => "UDP",
        }
    }
}

impl std::fmt::Display for Protocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Default discovery timeout for gateway search
pub const DEFAULT_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(3);

/// Default lease duration for port mappings (1 hour in seconds)
pub const DEFAULT_LEASE_DURATION: u32 = 3600;

/// Check if an error represents a port conflict (port already in use).
/// This handles both structured UPnP error codes and string-based errors.
pub fn is_port_conflict_error(error: &Error) -> bool {
    match error {
        // Check for structured UPnP error code 718 (PortInUse)
        Error::UpnpErrorCode { code, .. } => *code == 718,
        // Check for string-based errors containing port conflict indicators
        Error::PortMappingFailed(msg) | Error::GatewayError(msg) => {
            msg.contains("718")
                || msg.contains("PortInUse")
                || msg.contains("ConflictInMappingEntry")
                || msg.contains("PortMappingEntryExists")
        }
        _ => false,
    }
}

/// Get the local IP address that can reach the given gateway.
///
/// This uses a UDP socket connection to determine which local IP
/// the kernel would use to reach the gateway. This is more reliable
/// than iterating through all interfaces, especially when multiple
/// network interfaces are present (WiFi, Ethernet, VPN, etc.).
pub async fn get_local_ipv4_for_gateway(gateway: &Gateway) -> Result<std::net::Ipv4Addr> {
    use smol::net::UdpSocket;

    let control_url = gateway.control_url(); // Now returns &Url

    // Extract host from the already-parsed URL
    let host = control_url
        .host_str()
        .ok_or_else(|| Error::InvalidResponse("Gateway URL missing host".to_string()))?;

    // Include port in connect target if present
    let connect_target = if let Some(port) = control_url.port() {
        format!("{}:{}", host, port)
    } else {
        host.to_string()
    };

    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0").await {
        if socket.connect(&connect_target).await.is_ok() {
            if let Ok(local_addr) = socket.local_addr() {
                match local_addr.ip() {
                    std::net::IpAddr::V4(ipv4) if !ipv4.is_unspecified() => {
                        tracing::debug!("Determined local IP {} via UDP socket to gateway", ipv4);
                        return Ok(ipv4);
                    }
                    _ => {}
                }
            }
        }
    }

    let err_str = format!(
        "Failed to determine local IPv4 address for gateway {}",
        control_url
    );
    tracing::error!("{}", err_str);
    Err(Error::InvalidResponse(err_str))
}

/// Discover all working UPnP gateways with the given timeout.
///
/// This function:
/// 1. Uses SSDP to find all UPnP devices on the network
/// 2. Attempts to connect to each discovered gateway
/// 3. Verifies each gateway by testing external IP retrieval and port mapping
/// 4. Returns all verified, working gateways
///
/// Returns multiple gateways so the caller can choose which one to use.
/// Typically you would use the first one in the list.
///
/// # Parameters
/// * `timeout` - Discovery timeout (how long to wait for SSDP responses)
///
/// # Returns
/// Vector of verified, working gateways (empty if none found)
///
/// # Example
/// ```rust,no_run
/// # use oxy_upnp_igd::discover_gateways;
/// # use std::time::Duration;
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let gateways = discover_gateways(Duration::from_secs(3)).await?;
/// if let Some(gateway) = gateways.first() {
///     println!("Using gateway: {}", gateway.control_url());
/// }
/// # Ok(())
/// # }
/// ```
pub async fn discover_gateways(timeout: Duration) -> Result<Vec<Gateway>> {
    let discovery = SsdpDiscovery::new(timeout);
    let gateway_locations = discovery.search_gateways().await?;

    if gateway_locations.is_empty() {
        return Err(Error::NoGatewayFound);
    }

    tracing::info!(
        "Found {} potential gateway(s), verifying...",
        gateway_locations.len()
    );

    let mut verified_gateways = Vec::new();

    // Try each gateway and collect all working ones
    for location in gateway_locations {
        tracing::info!("Attempting to connect to gateway at: {}", location);
        match Gateway::new(&location).await {
            Ok(gateway) => {
                tracing::info!("Gateway connection established, verifying functionality...");
                // Test if the gateway is actually working by fetching external IP and testing port mapping
                if verify_gateway(&gateway).await {
                    let ip = gateway.get_external_ip().await?;
                    tracing::info!("Gateway verified! External IP: {}", ip);
                    verified_gateways.push(gateway);
                } else {
                    tracing::warn!("Gateway verification failed");
                }
            }
            Err(e) => {
                tracing::warn!("Failed to connect to gateway: {}", e);
            }
        }
    }

    if verified_gateways.is_empty() {
        tracing::error!("No working gateway found after trying all candidates");
        Err(Error::NoGatewayFound)
    } else {
        tracing::info!(
            "Successfully verified {} gateway(s)",
            verified_gateways.len()
        );
        Ok(verified_gateways)
    }
}

/// Verify that a gateway is functional by testing both external IP retrieval and port mapping capability.
async fn verify_gateway(gateway: &Gateway) -> bool {
    // First test: Get external IP
    match gateway.get_external_ip().await {
        Ok(ip) => {
            tracing::debug!("Gateway external IP: {}", ip);
        }
        Err(e) => {
            tracing::debug!("Gateway verification failed (get_external_ip): {}", e);
            return false;
        }
    };

    // Second test: Try to add a test port mapping with a very short lease
    // Use a high port number that's unlikely to be in use
    let test_port = 65000; // High port number less likely to conflict
    let local_addr = match get_local_ipv4_for_gateway(gateway).await {
        Ok(addr) => addr,
        Err(e) => {
            tracing::debug!("Gateway verification failed (get_local_ip): {}", e);
            return false;
        }
    };

    // Try to add the test mapping with a very short lease (10 seconds)
    let test_result = gateway
        .add_port_mapping(
            test_port,
            test_port,
            local_addr,
            Protocol::TCP,
            "oxy-upnp-igd-test",
            10, // 10 second lease
        )
        .await;

    match test_result {
        Ok(()) => {
            tracing::debug!("Gateway port mapping test successful");
            // Clean up: delete the test mapping
            let _ = gateway.delete_port_mapping(test_port, Protocol::TCP).await;
            true
        }
        Err(e) => {
            // Check if it's a port conflict error using the proper error detection function
            if is_port_conflict_error(&e) {
                tracing::debug!("Test port {} in use, gateway is functional", test_port);
                true // Gateway works, just the port was in use
            } else {
                tracing::debug!("Gateway verification failed (port mapping): {}", e);
                false
            }
        }
    }
}

/// Add a port mapping with lazy gateway discovery (non-blocking).
///
/// This function does NOT require an immediate gateway discovery. It creates
/// a RenewalHandle that will automatically discover the gateway and add the
/// mapping when one becomes available.
///
/// This is useful for non-blocking startup: you can request port mappings
/// immediately during application initialization, and the handles will complete
/// them when a UPnP gateway appears on the network.
///
/// # Arguments
/// * `executor` - Smol executor for spawning the renewal task
/// * `internal_port` - Internal port to map
/// * `protocol` - Network protocol (TCP or UDP)
/// * `description` - Description for the port mapping
/// * `lease_duration` - Lease duration in seconds (default: 3600)
/// * `discovery_timeout` - Gateway discovery timeout (default: 3 seconds)
///
/// # Returns
/// * `RenewalHandle` - The handle for managing the port mapping renewal.
///   External port is available via `handle.external_port()` once discovery succeeds.
///
/// # Example
/// ```rust,no_run
/// use oxy_upnp_igd::{add_port_mapping_lazy, Protocol};
/// use smol::Executor;
/// use std::sync::Arc;
/// use std::time::Duration;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     smol::block_on(async {
///         let ex = Arc::new(Executor::new());
///
///         // Request mapping immediately, don't wait for gateway
///         let handle = add_port_mapping_lazy(
///             ex,
///             8080,
///             Protocol::TCP,
///             "My App",
///             3600,  // lease duration
///             Duration::from_secs(3),  // discovery timeout
///         ).await?;
///
///         // Handle will auto-discover gateway and create mapping
///         // Port is available via handle.external_port() once discovered
///         // ...
///         drop(handle);
///         Ok::<(), Box<dyn std::error::Error>>(())
///     })
/// }
/// ```
pub async fn add_port_mapping_lazy(
    executor: Arc<Executor<'static>>,
    internal_port: u16,
    protocol: Protocol,
    description: &str,
    lease_duration: u32,
    discovery_timeout: Duration,
) -> Result<RenewalHandle> {
    use crate::renewal::RenewalConfig;

    // Create renewal config WITHOUT a gateway
    let config = RenewalConfig {
        internal_port,
        external_port: internal_port, // Will try this port first
        protocol,
        description: description.to_string(),
        gateway: None, // LAZY: No gateway initially
        lease_duration,
    };

    // Renewal interval: half of lease duration
    let renewal_interval = Duration::from_secs(lease_duration as u64 / 2);

    // Start renewal task with gateway: None
    let handle = RenewalHandle::start(executor, config, renewal_interval, discovery_timeout);

    // Return the handle (port will be available via handle.external_port() once discovered)
    Ok(handle)
}
