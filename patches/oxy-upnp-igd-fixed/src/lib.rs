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

//! # oxy-upnp-igd
//!
//! Minimal UPnP Internet Gateway Device (IGD) port mapping library.
//!
//! ## Features
//! - UPnP gateway discovery via SSDP (discovers ALL available gateways)
//! - Port mapping (Add/Delete) for TCP and UDP
//! - Automatic port mapping renewal
//! - External IP address retrieval
//! - Smol runtime compatible
//! - Minimal dependencies
//!
//! ## Supported Protocols
//! - TCP
//! - UDP
//!
//! ## Quick Start
//!
//! ### Discover Gateways and Get External IP
//!
//! ```rust,no_run
//! use oxy_upnp_igd::discover_gateways;
//! use std::time::Duration;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     smol::block_on(async {
//!         // Discover all UPnP gateways on the network
//!         let gateways = discover_gateways(Duration::from_secs(3)).await?;
//!
//!         // Use the first available gateway
//!         if let Some(gateway) = gateways.first() {
//!             let external_ip = gateway.get_external_ip().await?;
//!             println!("External IP: {}", external_ip);
//!         }
//!
//!         Ok::<(), Box<dyn std::error::Error>>(())
//!     })
//! }
//! ```
//!
//! ### Add Port Mapping with Automatic Renewal
//!
//! ```rust,no_run
//! use oxy_upnp_igd::{discover_gateways, Protocol};
//! use smol::Executor;
//! use std::sync::Arc;
//! use std::time::Duration;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     smol::block_on(async {
//!         let ex = Arc::new(Executor::new());
//!         let gateways = discover_gateways(Duration::from_secs(3)).await?;
//!         let gateway = &gateways[0];
//!
//!         // Add port mapping with auto-renewal
//!         let handle = gateway.add_port_mapping_with_renewal(
//!             ex.clone(),
//!             8080,  // internal port
//!             8080,  // external port
//!             "192.168.1.100".parse()?,
//!             Protocol::TCP,
//!             "My App",
//!             3600,  // lease duration (seconds)
//!             Duration::from_secs(3),
//!         ).await?;
//!
//!         println!("Port mapping active and will auto-renew");
//!         // Mapping stays active until `handle` is dropped
//!
//!         Ok::<(), Box<dyn std::error::Error>>(())
//!     })
//! }
//! ```

pub mod client;
pub mod error;
pub mod gateway;
pub mod http;
pub mod renewal;
pub mod ssdp;

pub use client::{
    add_port_mapping_lazy, discover_gateways, get_local_ipv4_for_gateway, is_port_conflict_error,
    Protocol, DEFAULT_DISCOVERY_TIMEOUT, DEFAULT_LEASE_DURATION,
};
pub use error::{Error, Result};
pub use gateway::{Gateway, PortMappingEntry};
pub use renewal::{RenewalConfig, RenewalHandle};
