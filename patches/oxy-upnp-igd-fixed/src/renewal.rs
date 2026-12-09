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

//! Port mapping renewal handle

use std::{sync::Arc, time::Duration};

use async_channel::{Receiver, Sender};
use smol::{lock::RwLock, Executor};

use std::net::Ipv4Addr;

use crate::gateway::Gateway;
use crate::Error;

/// Type for exit callback invoked when renewal task stops
pub type ExitCallback = Box<dyn FnOnce() + Send + Sync>;

/// Active port mapping with renewal state
pub(super) struct ActiveMapping {
    internal_port: u16,
    external_port: u16,
    protocol: crate::client::Protocol,
    description: String,
    gateway: Option<Gateway>,
    lease_duration: u32,
}

/// Handle for a UPnP port mapping with automatic renewal.
///
/// When dropped, the renewal task stops. The port mapping itself will
/// expire on the router after the lease duration (default 1 hour).
///
/// The renewal task is resilient to network changes - if renewal fails,
/// it will re-discover the gateway and re-add the mapping.
///
/// # Example
/// ```rust,no_run
/// use oxy_upnp_igd::{discover_gateways, Protocol};
/// use smol::Executor;
/// use std::sync::Arc;
/// use std::time::Duration;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     smol::block_on(async {
///         let ex = Arc::new(Executor::new());
///         let gateways = discover_gateways(Duration::from_secs(3)).await?;
///         let gateway = &gateways[0];
///         let local_addr = "192.168.1.100".parse().unwrap();
///         let handle = gateway.add_port_mapping_with_renewal(
///             ex,
///             8080,
///             8080,
///             local_addr,
///             Protocol::TCP,
///             "My App",
///             3600,
///             Duration::from_secs(3),
///         ).await?;
///         // Mapping is now active and will auto-renew
///         // Even if you move to a different network, it will re-discover and re-add
///         // ...
///         drop(handle); // Stop renewal, mapping will expire after lease
///         Ok::<(), Box<dyn std::error::Error>>(())
///     })
/// }
/// ```
pub struct RenewalHandle {
    shutdown: Option<Sender<()>>, // When dropped, signals shutdown
    external_port: u16,
    external_ip: Arc<RwLock<Ipv4Addr>>,
    on_exit: Option<ExitCallback>, // Callback invoked when task exits
}

impl std::fmt::Debug for RenewalHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenewalHandle")
            .field("external_port", &self.external_port)
            .field("external_ip", &self.external_ip)
            .field("has_exit_callback", &self.on_exit.is_some())
            .finish()
    }
}

impl RenewalHandle {
    /// Create a new renewal task that maintains the port mapping.
    /// If a gateway is provided, it will try to renew the mapping periodically.
    /// If no gateway is provided, it will immediately try to discover one and
    /// keep retrying on failure.
    pub(crate) fn new(
        ex: Arc<Executor<'static>>,
        mapping: ActiveMapping,
        interval: Duration,
        discovery_timeout: Duration,
        shutdown_rx: Receiver<()>, // <-- New parameter
        on_exit: Option<ExitCallback>, // Callback to invoke when task exits
    ) -> Self {
        let external_port = mapping.external_port;
        let external_ip = Arc::new(RwLock::new(Ipv4Addr::UNSPECIFIED));

        {
            let external_ip = external_ip.clone();
            let task = ex.clone().spawn(async move {
                tracing::info!("[UPnP IGD] Renewal task started");
                let mut mapping = mapping;

                // If no gateway initially, try to discover one immediately
                if mapping.gateway.is_none() {
                    tracing::info!("[UPnP IGD] No gateway provided, attempting initial discovery...");
                    match Self::discover_gateway(discovery_timeout).await {
                        Ok(gateway) => {
                            tracing::info!("[UPnP IGD] Initial discovery successful, adding mapping...");
                            if let Err(_e) = Self::add_mapping(&gateway, &mapping).await {
                                tracing::warn!(
                                    "[UPnP IGD] Failed to add initial mapping (port {} {}), will retry later",
                                    mapping.external_port,
                                    mapping.protocol
                                );
                            } else {
                                // Fetch and store external IP
                                if let Ok(ip) = gateway.get_external_ip().await {
                                    *external_ip.write().await = ip;
                                }
                                mapping.gateway = Some(gateway);
                                tracing::info!(
                                    "[UPnP IGD] Initial mapping active: {}:{} -> {}:{}",
                                    mapping.internal_port,
                                    mapping.protocol,
                                    mapping.external_port,
                                    mapping.protocol
                                );
                            }
                        }
                        Err(_e) => {
                            tracing::warn!("[UPnP IGD] Initial discovery failed, will retry periodically");
                        }
                    }
                }

                // Renewal loop with shutdown support
                loop {
                    smol::Timer::after(interval).await;

                    // Check if we were shut down (channel closed or signal received)
                    match shutdown_rx.try_recv() {
                        Ok(_) => {
                            tracing::info!("[UPnP IGD] Shutdown signal received");
                            break;
                        }
                        Err(async_channel::TryRecvError::Closed) => {
                            tracing::info!("[UPnP IGD] Shutdown channel closed");
                            break;
                        }
                        Err(async_channel::TryRecvError::Empty) => {}
                    }

                    // Try to renew the mapping
                    let mut success = false;

                    // First, try with the existing gateway
                    if let Some(gateway) = &mapping.gateway {
                        if Self::renew_mapping(gateway, &mapping).await.is_err() {
                            // Renewal failed, maybe network changed - re-discover
                            tracing::debug!("[UPnP IGD] Renewal failed, re-discovering gateway...");
                        } else {
                            success = true;
                        }
                    }

                    // If no gateway or renewal failed, discover a new gateway
                    if !success {
                        if let Ok(new_gateway) = Self::discover_gateway(discovery_timeout).await {
                            tracing::info!("[UPnP IGD] Discovered new gateway, re-adding mapping...");

                            if Self::add_mapping(&new_gateway, &mapping).await.is_err()
                            {
                                tracing::warn!(
                                    "[UPnP IGD] Failed to add mapping on new gateway (port {} {})",
                                    mapping.external_port,
                                    mapping.protocol
                                );
                            } else {
                                // Fetch and update external IP
                                if let Ok(ip) = new_gateway.get_external_ip().await {
                                    *external_ip.write().await = ip;
                                }
                                mapping.gateway = Some(new_gateway);
                                tracing::info!(
                                    "[UPnP IGD] Mapping re-added on new gateway: {}:{} -> {}:{}",
                                    mapping.internal_port,
                                    mapping.protocol,
                                    mapping.external_port,
                                    mapping.protocol
                                );
                            }
                        } else {
                            tracing::warn!("[UPnP IGD] No gateway found, will retry later");
                        }
                    }
                }

                tracing::info!("[UPnP IGD] Renewal task stopped");

                // Invoke exit callback if provided
                if let Some(callback) = on_exit {
                    tracing::info!("[UPnP IGD] Invoking exit callback");
                    callback();
                }
            });

            // Detach the task so it runs in the background
            task.detach();
        }

        Self {
            shutdown: None, // Will be set in start()
            external_port,
            external_ip,
            on_exit: None, // Already moved into task
        }
    }

    async fn discover_gateway(timeout: Duration) -> Result<Gateway, Error> {
        let gateways = crate::client::discover_gateways(timeout).await?;
        // Return the first verified gateway
        gateways.into_iter().next().ok_or(Error::NoGatewayFound)
    }

    async fn renew_mapping(gateway: &Gateway, mapping: &ActiveMapping) -> Result<(), Error> {
        let local_addr = crate::get_local_ipv4_for_gateway(gateway).await?;

        gateway
            .add_port_mapping(
                mapping.internal_port,
                mapping.external_port,
                local_addr,
                mapping.protocol,
                &mapping.description,
                mapping.lease_duration,
            )
            .await
    }

    async fn add_mapping(gateway: &Gateway, mapping: &ActiveMapping) -> Result<(), Error> {
        Self::renew_mapping(gateway, mapping).await
    }

    /// Get the external port for this port mapping.
    /// This is the port on the gateway that maps to the internal port.
    pub fn external_port(&self) -> u16 {
        self.external_port
    }

    /// Get the external IPv4 address of the gateway.
    /// Returns Ipv4Addr::UNSPECIFIED (0.0.0.0) if the gateway hasn't been discovered yet
    /// or if getting the IP failed.
    pub async fn external_ip(&self) -> Ipv4Addr {
        *self.external_ip.read().await
    }
}

impl Clone for RenewalHandle {
    fn clone(&self) -> Self {
        Self {
            shutdown: self.shutdown.clone(), // Clone the sender
            external_port: self.external_port,
            external_ip: self.external_ip.clone(),
            on_exit: None, // Don't clone the callback - only the original handle has it
        }
    }
}

impl Drop for RenewalHandle {
    fn drop(&mut self) {
        // When ALL handles are dropped, all senders are dropped
        // Task's receiver will return Err(RecvError)
        drop(self.shutdown.take());
    }
}

// Public interface for creating a RenewalHandle
pub struct RenewalConfig {
    pub internal_port: u16,
    pub external_port: u16,
    pub protocol: crate::client::Protocol,
    pub description: String,
    pub gateway: Option<Gateway>,
    /// Lease duration in seconds (default: 3600 = 1 hour)
    pub lease_duration: u32,
}

impl RenewalHandle {
    /// Create a new renewal handle with the given configuration.
    ///
    /// The renewal task will immediately attempt to discover a gateway and
    /// add the port mapping if `gateway` is `None`. It will keep retrying
    /// every `interval` duration if initial attempts fail.
    pub fn start(
        ex: Arc<Executor<'static>>,
        config: RenewalConfig,
        interval: Duration,
        discovery_timeout: Duration,
    ) -> Self {
        Self::start_with_callback(ex, config, interval, discovery_timeout, None)
    }

    /// Create a new renewal handle with the given configuration and an exit callback.
    ///
    /// Like `start()`, but also accepts a callback that will be invoked when the
    /// renewal task exits. This is useful for testing or monitoring.
    pub fn start_with_callback(
        ex: Arc<Executor<'static>>,
        config: RenewalConfig,
        interval: Duration,
        discovery_timeout: Duration,
        on_exit: Option<ExitCallback>,
    ) -> Self {
        let (shutdown_tx, shutdown_rx) = async_channel::bounded::<()>(1);

        let mapping = ActiveMapping {
            internal_port: config.internal_port,
            external_port: config.external_port,
            protocol: config.protocol,
            description: config.description,
            gateway: config.gateway,
            lease_duration: config.lease_duration,
        };

        let mut handle = Self::new(ex, mapping, interval, discovery_timeout, shutdown_rx, on_exit);
        handle.shutdown = Some(shutdown_tx);

        handle
    }
}
