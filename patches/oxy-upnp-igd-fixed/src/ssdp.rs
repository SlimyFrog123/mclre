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

//! SSDP (Simple Service Discovery Protocol) implementation
//! Finds UPnP gateways on the local network

use crate::error::Result;
use futures::stream::{FuturesUnordered, StreamExt};
use smol::{future::race, net::UdpSocket, Timer};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

const SSDP_MULTICAST_ADDR: &str = "239.255.255.250:1900";
const SSDP_SEARCH_REQUEST: &[u8] = b"\
M-SEARCH * HTTP/1.1\r\n\
HOST: 239.255.255.250:1900\r\n\
MAN: \"ssdp:discover\"\r\n\
MX: 3\r\n\
ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n";

pub struct SsdpDiscovery {
    timeout: Duration,
}

impl SsdpDiscovery {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }

    /// Process an SSDP response and add the gateway location if valid and not duplicate.
    /// Returns true if a new gateway was found, false otherwise.
    fn process_response(response: &str, gateways: &mut Vec<String>) -> bool {
        tracing::debug!("Received SSDP response ({} bytes)", response.len());

        if let Some(location) = Self::parse_location(response) {
            if !gateways.contains(&location) {
                tracing::info!("Found UPnP gateway!");
                tracing::info!("    Location URL: {}", location);
                gateways.push(location);
                return true;
            } else {
                tracing::debug!("Duplicate gateway: {}", location);
            }
        } else {
            tracing::warn!("Received SSDP response without valid location header");
        }
        false
    }

    pub async fn search_gateways(&self) -> Result<Vec<String>> {
        tracing::info!(
            "Starting SSDP gateway discovery (timeout: {:?})",
            self.timeout
        );

        // Get all local IPv4 addresses
        let local_ips = Self::get_local_ipv4_addrs();

        if local_ips.is_empty() {
            tracing::warn!("No local IPv4 interfaces found, falling back to default (0.0.0.0)");
            let socket = UdpSocket::bind("0.0.0.0:0").await?;
            tracing::info!("Sending M-SEARCH from 0.0.0.0 to {}", SSDP_MULTICAST_ADDR);
            socket
                .send_to(SSDP_SEARCH_REQUEST, SSDP_MULTICAST_ADDR)
                .await?;
            tracing::info!("M-SEARCH sent, waiting for responses...");
            return self.receive_responses(socket).await;
        }

        tracing::info!("Found {} local network interface(s):", local_ips.len());
        for (i, ip) in local_ips.iter().enumerate() {
            tracing::info!("  [{}]: {}", i + 1, ip);
        }

        // Create a socket for each local interface
        let mut sockets = Vec::new();
        for ip in &local_ips {
            match self.create_interface_socket(*ip).await {
                Ok(socket) => {
                    sockets.push(socket);
                    tracing::info!("Created SSDP socket on interface {}", ip);
                }
                Err(e) => {
                    tracing::warn!("Failed to create socket on {}: {}", ip, e);
                }
            }
        }

        if sockets.is_empty() {
            tracing::error!("Failed to create any socket!");
            return Err(crate::error::Error::NoGatewayFound);
        }

        tracing::info!(
            "Successfully created {} socket(s), listening for UPnP responses...",
            sockets.len()
        );

        // Receive responses from all sockets
        self.receive_from_all_sockets(sockets).await
    }

    fn get_local_ipv4_addrs() -> Vec<Ipv4Addr> {
        use getifaddrs::getifaddrs;

        let mut addrs = Vec::new();

        // Get all network interfaces
        if let Ok(ifaddrs) = getifaddrs() {
            for ifaddr in ifaddrs {
                if let Some(std::net::IpAddr::V4(ipv4)) = ifaddr.address.ip_addr() {
                    // Skip loopback and multicast
                    if !ipv4.is_loopback() && !ipv4.is_multicast() {
                        tracing::debug!("Found interface: {} ({})", ipv4, ifaddr.name);
                        addrs.push(ipv4);
                    }
                }
            }
        }

        addrs
    }

    async fn create_interface_socket(&self, ip: Ipv4Addr) -> Result<UdpSocket> {
        // Bind to the specific interface IP
        let bind_addr = format!("{}:0", ip);
        let socket = UdpSocket::bind(&bind_addr).await?;

        // Send M-SEARCH on this interface
        tracing::debug!("Sending M-SEARCH from {} to {}", ip, SSDP_MULTICAST_ADDR);
        socket
            .send_to(SSDP_SEARCH_REQUEST, SSDP_MULTICAST_ADDR)
            .await?;
        tracing::debug!("M-SEARCH sent successfully from {}", ip);

        Ok(socket)
    }

    async fn receive_from_all_sockets(&self, sockets: Vec<UdpSocket>) -> Result<Vec<String>> {
        let mut gateways = Vec::new();
        let deadline = std::time::Instant::now() + self.timeout;

        // Wrap sockets in Arc so we can share them between futures
        let socket_refs: Vec<Arc<UdpSocket>> = sockets.into_iter().map(Arc::new).collect();

        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                tracing::info!("Discovery timeout expired");
                break;
            }

            tracing::debug!(
                "Waiting for responses ({}ms remaining)",
                remaining.as_millis()
            );

            // Create receive futures for all sockets - each returns Option<Vec<u8>>
            let mut recv_stream = FuturesUnordered::new();
            for socket in &socket_refs {
                let socket = Arc::clone(socket);
                recv_stream.push(async move {
                    let mut buf = [0u8; 2048];
                    match socket.recv_from(&mut buf).await {
                        Ok((n, _addr)) => Some(buf[..n].to_vec()),
                        Err(_) => None,
                    }
                });
            }

            // Create timeout future that also returns Option<Vec<u8>>
            let timeout_fut = async {
                Timer::after(remaining).await;
                None
            };

            let timeout_result = race(recv_stream.next(), timeout_fut).await;

            match timeout_result {
                Some(Some(data)) => {
                    let response = String::from_utf8_lossy(&data);
                    Self::process_response(&response, &mut gateways);
                }
                Some(None) => {
                    // Socket error, continue
                }
                None => {
                    // Timeout
                    tracing::info!("Discovery completed after {}ms", self.timeout.as_millis());
                    break;
                }
            }
        }

        // socket_refs go out of scope here, sockets are properly closed/dropped
        Ok(gateways)
    }

    async fn receive_responses(&self, socket: UdpSocket) -> Result<Vec<String>> {
        let mut gateways = Vec::new();
        let deadline = std::time::Instant::now() + self.timeout;

        tracing::info!("Listening for UPnP responses on default socket...");

        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                tracing::info!("Discovery timeout expired");
                break;
            }

            tracing::debug!(
                "Waiting for responses ({}ms remaining)",
                remaining.as_millis()
            );

            let recv_fut = async {
                let mut buf = [0u8; 2048];
                match socket.recv_from(&mut buf).await {
                    Ok((n, _addr)) => Ok(buf[..n].to_vec()),
                    Err(e) => Err(e),
                }
            };

            let timeout_fut = async {
                Timer::after(remaining).await;
                Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "timeout"))
            };

            match race(recv_fut, timeout_fut).await {
                Ok(data) => {
                    let response = String::from_utf8_lossy(&data);
                    Self::process_response(&response, &mut gateways);
                }
                Err(_) => {
                    tracing::info!("Discovery completed after {}ms", self.timeout.as_millis());
                    break;
                }
            }
        }

        Ok(gateways)
    }

    fn parse_location(response: &str) -> Option<String> {
        response
            .lines()
            .find(|line| line.to_lowercase().starts_with("location:"))
            .and_then(|line| {
                // Split only on first ":" to separate header name from value
                line.split_once(':').map(|x| x.1)
            })
            .map(|url| url.trim().to_string())
    }
}
