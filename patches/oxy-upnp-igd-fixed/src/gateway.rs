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

//! UPnP Gateway implementation
//!
//! This module provides the `Gateway` struct which represents a UPnP-enabled
//! Internet Gateway Device (router) on your local network.
//!
//! ## Usage
//!
//! Gateway discovery is done through the top-level `discover_gateways()` function,
//! which returns all verified UPnP gateways on your network:
//!
//! ```rust,no_run
//! use oxy_upnp_igd::discover_gateways;
//! use std::time::Duration;
//!
//! # smol::block_on(async {
//! // Discover all available gateways
//! let gateways = discover_gateways(Duration::from_secs(3)).await.unwrap();
//!
//! // Use the first gateway
//! if let Some(gateway) = gateways.first() {
//!     // Get external IP
//!     let external_ip = gateway.get_external_ip().await.unwrap();
//!     println!("External IP: {}", external_ip);
//! }
//! # });
//! ```
//!
//! ## Port Mapping
//!
//! There are three ways to add port mappings:
//!
//! ### 1. Simple Port Mapping (No Renewal)
//!
//! For one-time port mappings that will expire after the lease duration:
//!
//! ```rust,no_run
//! use oxy_upnp_igd::{discover_gateways, Protocol};
//! use std::time::Duration;
//!
//! # smol::block_on(async {
//! let gateways = discover_gateways(Duration::from_secs(3)).await.unwrap();
//! let gateway = &gateways[0];
//!
//! // Add a mapping that expires after 1 hour
//! gateway.add_port_mapping(
//!     8080,  // internal_port
//!     8080,  // external_port
//!     "192.168.1.100".parse().unwrap(),
//!     Protocol::TCP,
//!     "My App",
//!     3600,  // lease_duration in seconds
//! ).await.unwrap();
//! # });
//! ```
//!
//! ### 2. Port Mapping with Automatic Renewal
//!
//! For long-running port mappings that should stay active:
//!
//! ```rust,no_run
//! use oxy_upnp_igd::{discover_gateways, Protocol};
//! use smol::Executor;
//! use std::sync::Arc;
//! use std::time::Duration;
//!
//! # smol::block_on(async {
//! let ex = Arc::new(Executor::new());
//! let gateways = discover_gateways(Duration::from_secs(3)).await.unwrap();
//! let gateway = &gateways[0];
//!
//! let handle = gateway.add_port_mapping_with_renewal(
//!     ex,
//!     8080,
//!     8080,
//!     "192.168.1.100".parse().unwrap(),
//!     Protocol::TCP,
//!     "My App",
//!     3600,
//!     Duration::from_secs(3),
//! ).await.unwrap();
//!
//! // Mapping will auto-renew until handle is dropped
//! # });
//! ```
//!
//! ### 3. Auto Port Selection (with Renewal)
//!
//! When you don't care which external port is used:
//!
//! ```rust,no_run
//! use oxy_upnp_igd::{discover_gateways, Protocol};
//! use smol::Executor;
//! use std::sync::Arc;
//! use std::time::Duration;
//!
//! # smol::block_on(async {
//! let ex = Arc::new(Executor::new());
//! let gateways = discover_gateways(Duration::from_secs(3)).await.unwrap();
//! let gateway = &gateways[0];
//!
//! let (external_port, handle) = gateway.add_port_mapping_auto(
//!     ex,
//!     8080,
//!     "192.168.1.100".parse().unwrap(),
//!     Protocol::TCP,
//!     "My App",
//!     3600,
//!     Duration::from_secs(3),
//! ).await.unwrap();
//!
//! println!("Gateway assigned external port: {}", external_port);
//! # });
//! ```

use crate::error::{Error, Result};
use crate::http::send_http_request;
use crate::renewal::{RenewalConfig, RenewalHandle};
use smol::Executor;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

const SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:WANIPConnection:1";
//const SERVICE_TYPE_V2: &str = "urn:schemas-upnp-org:service:WANIPConnection:2";

/// Represents a UPnP port mapping entry
#[derive(Debug, Clone)]
pub struct PortMappingEntry {
    pub remote_host: String,
    pub external_port: u16,
    pub protocol: String,
    pub internal_port: u16,
    pub internal_client: String,
    pub enabled: bool,
    pub description: String,
    pub lease_duration: u32,
}

impl PortMappingEntry {
    /// Format lease duration in human-readable format
    pub fn format_lease_duration(&self) -> String {
        let seconds = self.lease_duration;

        if seconds == 0 {
            return "permanent".to_string();
        }

        let hours = seconds / 3600;
        let minutes = (seconds % 3600) / 60;
        let secs = seconds % 60;

        if hours > 0 {
            format!("{}h {}m", hours, minutes)
        } else if minutes > 0 {
            format!("{}m {}s", minutes, secs)
        } else {
            format!("{}s", secs)
        }
    }
}

#[derive(Debug, Clone)]
pub struct Gateway {
    control_url: Url,
    service_type: String,
}

impl Gateway {
    pub async fn new(location_url: &str) -> Result<Self> {
        let control_url = Self::find_control_url(location_url).await?;

        Ok(Self {
            control_url,
            service_type: SERVICE_TYPE.to_string(),
        })
    }

    pub fn control_url(&self) -> &Url {
        &self.control_url
    }

    /// Escape special XML characters in a string.
    /// Prevents XML injection attacks when building SOAP requests.
    fn escape_xml(s: &str) -> String {
        use quick_xml::escape::escape;
        escape(s).into_owned()
    }

    async fn find_control_url(location_url: &str) -> Result<Url> {
        // Parse the location URL
        let base_url = Url::parse(location_url)?;

        // Fetch device description
        let host = format!(
            "{}:{}",
            base_url.host_str().unwrap_or("127.0.0.1"),
            base_url.port().unwrap_or(80)
        );

        let path = base_url.path();
        let path = if path.is_empty() { "/" } else { path };

        let resp = send_http_request(
            &host,
            "GET",
            path,
            &[
                ("Content-Type", "text/xml; charset=\"utf-8\""),
                ("Connection", "close"),
            ],
            b"",
        )
        .await?;

        if !resp.is_ok() {
            return Err(Error::Http(format!(
                "Failed to fetch device description: {}",
                resp.status()
            )));
        }

        let body = String::from_utf8(resp.body)
            .map_err(|e| Error::Http(format!("Invalid UTF-8 response: {}", e)))?;

        // Parse XML to find control URL
        // First, we need to find the WANIPConnection service
        // This is a simplified XML parser for the device description
        let service_url = Self::extract_service_url(&body, &base_url)?;

        Ok(service_url)
    }

    fn extract_service_url(xml: &str, base_url: &Url) -> Result<Url> {
        tracing::info!("Parsing device description XML ({} bytes)", xml.len());

        // Try to find service using recursive search
        if let Some(result) = Self::find_service_recursive(xml, base_url) {
            let (service_type, control_url) = result;
            tracing::info!("Found WANIPConnection service: {}", service_type);
            tracing::info!("  Control URL: {}", control_url);

            Ok(control_url)
        } else {
            tracing::error!("Could not find WANIPConnection service in device description");
            Err(Error::InvalidResponse(
                "Could not find WANIPConnection service in device description".to_string(),
            ))
        }
    }

    // Recursive helper to find WANIPConnection service in nested device structure
    fn find_service_recursive(xml: &str, base_url: &Url) -> Option<(String, Url)> {
        use quick_xml::events::Event;
        use quick_xml::Reader;

        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();

        let mut current_service_type: Option<String> = None;
        let mut current_control_url: Option<String> = None;
        let mut in_service = false;
        let mut device_nesting = 0i32;

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    if e.name().as_ref() == b"device" {
                        device_nesting += 1;
                        tracing::debug!("Found <device> tag, nesting level: {}", device_nesting);
                    } else if e.name().as_ref() == b"service" {
                        in_service = true;
                        current_service_type = None;
                        current_control_url = None;
                        tracing::debug!("Found <service> tag");
                    } else if in_service {
                        if e.name().as_ref() == b"serviceType" {
                            if let Ok(Event::Text(text)) = reader.read_event_into(&mut buf) {
                                if let Ok(s) = std::str::from_utf8(text.as_ref()) {
                                    current_service_type = Some(s.to_string());
                                    tracing::debug!("  serviceType: {}", s);
                                }
                            }
                        } else if e.name().as_ref() == b"controlURL" {
                            if let Ok(Event::Text(text)) = reader.read_event_into(&mut buf) {
                                if let Ok(s) = std::str::from_utf8(text.as_ref()) {
                                    current_control_url = Some(s.to_string());
                                    tracing::debug!("  controlURL: {}", s);
                                }
                            }
                        }
                    }
                }
                Ok(Event::End(ref e)) => {
                    if e.name().as_ref() == b"device" {
                        device_nesting -= 1;
                    } else if e.name().as_ref() == b"service" {
                        in_service = false;

                        // Check if this is the WANIPConnection service
                        if let Some(service_type) = &current_service_type {
                            if service_type.contains("WANIPConnection") {
                                if let Some(control_url_str) = &current_control_url {
                                    tracing::info!(
                                        "Found WANIPConnection service at device depth {}",
                                        device_nesting
                                    );

                                    // Parse control_url: can be full URL or relative path
                                    let control_url = if control_url_str.starts_with("http") {
                                        Url::parse(control_url_str).ok()?
                                    } else {
                                        base_url.join(control_url_str).ok()?
                                    };

                                    return Some((service_type.clone(), control_url));
                                }
                            }
                        }

                        current_service_type = None;
                        current_control_url = None;
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => {
                    tracing::warn!("XML parsing error: {}", e);
                    break;
                }
                _ => {}
            }
            buf.clear();
        }

        None
    }

    async fn soap_request(&self, action: &str, args: &str) -> Result<String> {
        let soap_body = format!(
            r#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"
           s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
  <s:Body>
    <u:{} xmlns:u="{}">
      {}
    </u:{}>
  </s:Body>
</s:Envelope>"#,
            action, self.service_type, args, action
        );

        // Use the already-parsed URL directly
        let host = format!(
            "{}:{}",
            self.control_url.host_str().unwrap_or("127.0.0.1"),
            self.control_url.port().unwrap_or(80)
        );

        let path = self.control_url.path();
        let path = if path.is_empty() { "/" } else { path };

        let resp = send_http_request(
            &host,
            "POST",
            path,
            &[
                ("Content-Type", "text/xml; charset=\"utf-8\""),
                (
                    "SOAPAction",
                    &format!("\"{}#{}\"", self.service_type, action),
                ),
                ("Connection", "close"),
            ],
            soap_body.as_bytes(),
        )
        .await?;

        if !resp.is_ok() {
            return Err(Error::GatewayError(format!(
                "SOAP request failed: {}",
                resp.status()
            )));
        }

        let body = String::from_utf8(resp.body)
            .map_err(|e| Error::Http(format!("Invalid UTF-8 response: {}", e)))?;

        // Check if the response contains a SOAP fault
        if let Some(error) = Self::parse_soap_fault(&body) {
            return Err(error);
        }

        Ok(body)
    }

    /// Parse a SOAP fault response and extract UPnP error codes.
    /// Returns None if the response is not a fault.
    fn parse_soap_fault(response: &str) -> Option<Error> {
        use quick_xml::events::Event;
        use quick_xml::Reader;

        let mut reader = Reader::from_str(response);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();

        let mut in_fault = false;
        let mut in_upnp_error = false;
        let mut error_code: Option<u32> = None;
        let mut error_description: Option<String> = None;

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let tag_name_cow = e.name();
                    let tag_name = std::str::from_utf8(tag_name_cow.as_ref()).ok()?;
                    let local_name = tag_name.split(':').next_back().unwrap_or(tag_name);

                    match local_name {
                        "Fault" => in_fault = true,
                        "UPnPError" if in_fault => in_upnp_error = true,
                        "errorCode" if in_upnp_error => {
                            if let Ok(Event::Text(text)) = reader.read_event_into(&mut buf) {
                                if let Ok(code_str) = std::str::from_utf8(text.as_ref()) {
                                    error_code = code_str.trim().parse().ok();
                                }
                            }
                        }
                        "errorDescription" if in_upnp_error => {
                            if let Ok(Event::Text(text)) = reader.read_event_into(&mut buf) {
                                if let Ok(desc) = std::str::from_utf8(text.as_ref()) {
                                    error_description = Some(desc.trim().to_string());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Event::End(ref e)) => {
                    let tag_name_cow = e.name();
                    let tag_name = std::str::from_utf8(tag_name_cow.as_ref()).ok()?;
                    let local_name = tag_name.split(':').next_back().unwrap_or(tag_name);

                    if local_name == "UPnPError" {
                        in_upnp_error = false;
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
            buf.clear();
        }

        // If we found an error code, return a proper error
        if let (Some(code), Some(desc)) = (error_code, error_description) {
            tracing::warn!("UPnP error code {}: {}", code, desc);
            return Some(Error::UpnpErrorCode {
                code,
                description: desc,
            });
        }

        // Check for generic fault without UPnP error
        if in_fault && response.contains("Fault") {
            tracing::warn!("SOAP fault detected but UPnP error code not found");
            return Some(Error::GatewayError(
                "SOAP fault returned by gateway".to_string(),
            ));
        }

        None
    }

    pub async fn add_port_mapping(
        &self,
        internal_port: u16,
        external_port: u16,
        internal_addr: std::net::Ipv4Addr,
        protocol: crate::client::Protocol,
        description: &str,
        lease_duration: u32,
    ) -> Result<()> {
        // Escape user-controlled fields to prevent XML injection
        let safe_addr = Self::escape_xml(&internal_addr.to_string());
        let safe_desc = Self::escape_xml(description);

        let args = format!(
            "<NewRemoteHost></NewRemoteHost>\
             <NewExternalPort>{}</NewExternalPort>\
             <NewProtocol>{}</NewProtocol>\
             <NewInternalPort>{}</NewInternalPort>\
             <NewInternalClient>{}</NewInternalClient>\
             <NewEnabled>1</NewEnabled>\
             <NewPortMappingDescription>{}</NewPortMappingDescription>\
             <NewLeaseDuration>{}</NewLeaseDuration>",
            external_port, protocol, internal_port, safe_addr, safe_desc, lease_duration
        );

        self.soap_request("AddPortMapping", &args).await?;
        Ok(())
    }

    pub async fn add_any_port_mapping(
        &self,
        internal_port: u16,
        suggested_external_port: u16,
        internal_addr: std::net::Ipv4Addr,
        protocol: crate::client::Protocol,
        description: &str,
        lease_duration: u32,
    ) -> Result<u16> {
        // Escape user-controlled fields to prevent XML injection
        let safe_addr = Self::escape_xml(&internal_addr.to_string());
        let safe_desc = Self::escape_xml(description);

        let args = format!(
            "<NewRemoteHost></NewRemoteHost>\
             <NewExternalPort>{}</NewExternalPort>\
             <NewProtocol>{}</NewProtocol>\
             <NewInternalPort>{}</NewInternalPort>\
             <NewInternalClient>{}</NewInternalClient>\
             <NewEnabled>1</NewEnabled>\
             <NewPortMappingDescription>{}</NewPortMappingDescription>\
             <NewLeaseDuration>{}</NewLeaseDuration>",
            suggested_external_port, protocol, internal_port, safe_addr, safe_desc, lease_duration
        );

        let response = self.soap_request("AddAnyPortMapping", &args).await?;

        // Parse the response to extract the reserved port
        // <NewReservedPort>8081</NewReservedPort>
        Self::extract_xml_tag(&response, "NewReservedPort")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| Error::InvalidResponse("Could not parse reserved port".to_string()))
    }

    /// Add a port mapping with automatic renewal.
    ///
    /// This method adds a port mapping and starts a background task that
    /// automatically renews the mapping before it expires. The renewal task
    /// is resilient to network changes - if renewal fails, it will re-discover
    /// the gateway and re-add the mapping.
    ///
    /// Returns a `RenewalHandle` that controls the renewal task. When the
    /// handle is dropped, the renewal task stops and the mapping will expire
    /// after the lease duration.
    ///
    /// # Arguments
    ///
    /// * `executor` - The smol executor to run the renewal task on
    /// * `internal_port` - The internal port to forward to
    /// * `external_port` - The external port to forward from
    /// * `internal_addr` - The local IPv4 address
    /// * `protocol` - The protocol (TCP or UDP)
    /// * `description` - A description for the port mapping
    /// * `lease_duration` - Lease duration in seconds
    /// * `discovery_timeout` - Timeout for gateway rediscovery if needed
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use oxy_upnp_igd::Gateway;
    /// use smol::Executor;
    /// use std::sync::Arc;
    ///
    /// # smol::block_on(async {
    /// let ex = Arc::new(Executor::new());
    /// let gateways = oxy_upnp_igd::discover_gateways(std::time::Duration::from_secs(3)).await.unwrap();
    /// let gateway = &gateways[0];
    ///
    /// let handle = gateway.add_port_mapping_with_renewal(
    ///     ex,
    ///     8080,
    ///     8080,
    ///     "192.168.1.100".parse().unwrap(),
    ///     oxy_upnp_igd::Protocol::TCP,
    ///     "My App",
    ///     3600,
    ///     std::time::Duration::from_secs(3),
    /// ).await.unwrap();
    ///
    /// // Mapping is now active and will auto-renew
    /// # });
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub async fn add_port_mapping_with_renewal(
        &self,
        executor: Arc<Executor<'static>>,
        internal_port: u16,
        external_port: u16,
        internal_addr: std::net::Ipv4Addr,
        protocol: crate::client::Protocol,
        description: &str,
        lease_duration: u32,
        discovery_timeout: Duration,
    ) -> Result<RenewalHandle> {
        // First, add the initial port mapping
        self.add_port_mapping(
            internal_port,
            external_port,
            internal_addr,
            protocol,
            description,
            lease_duration,
        )
        .await?;

        // Create renewal config with this gateway
        let config = RenewalConfig {
            internal_port,
            external_port,
            protocol,
            description: description.to_string(),
            gateway: Some(self.clone()),
            lease_duration,
        };

        // Start the renewal task
        let renewal_interval = Duration::from_secs(lease_duration as u64 / 2);
        let handle = RenewalHandle::start(executor, config, renewal_interval, discovery_timeout);

        Ok(handle)
    }

    /// Add a port mapping with automatic external port selection.
    ///
    /// This method tries to add a port mapping with the specified external port.
    /// If the port is already in use (conflict), it falls back to using
    /// `AddAnyPortMapping` to let the gateway select an available port.
    ///
    /// With automatic renewal enabled, a background task will renew the mapping
    /// before it expires and recover from network changes.
    ///
    /// Returns a tuple of (actual_external_port, RenewalHandle).
    ///
    /// # Arguments
    ///
    /// * `executor` - The smol executor to run the renewal task on
    /// * `internal_port` - The internal port to forward to
    /// * `internal_addr` - The local IPv4 address
    /// * `protocol` - The protocol (TCP or UDP)
    /// * `description` - A description for the port mapping
    /// * `lease_duration` - Lease duration in seconds
    /// * `discovery_timeout` - Timeout for gateway rediscovery if needed
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use oxy_upnp_igd::Gateway;
    /// use smol::Executor;
    /// use std::sync::Arc;
    ///
    /// # smol::block_on(async {
    /// let ex = Arc::new(Executor::new());
    /// let gateways = oxy_upnp_igd::discover_gateways(std::time::Duration::from_secs(3)).await.unwrap();
    /// let gateway = &gateways[0];
    ///
    /// let (external_port, handle) = gateway.add_port_mapping_auto(
    ///     ex,
    ///     8080,
    ///     "192.168.1.100".parse().unwrap(),
    ///     oxy_upnp_igd::Protocol::TCP,
    ///     "My App",
    ///     3600,
    ///     std::time::Duration::from_secs(3),
    /// ).await.unwrap();
    ///
    /// println!("External port: {}", external_port);
    /// # });
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub async fn add_port_mapping_auto(
        &self,
        executor: Arc<Executor<'static>>,
        internal_port: u16,
        internal_addr: std::net::Ipv4Addr,
        protocol: crate::client::Protocol,
        description: &str,
        lease_duration: u32,
        discovery_timeout: Duration,
    ) -> Result<(u16, RenewalHandle)> {
        // First try with the internal port as the external port (deterministic)
        let external_port = internal_port;

        match self
            .add_port_mapping(
                internal_port,
                external_port,
                internal_addr,
                protocol,
                description,
                lease_duration,
            )
            .await
        {
            Ok(()) => {
                // Success - create renewal handle with the deterministic port
                let config = RenewalConfig {
                    internal_port,
                    external_port,
                    protocol,
                    description: description.to_string(),
                    gateway: Some(self.clone()),
                    lease_duration,
                };

                let renewal_interval = Duration::from_secs(lease_duration as u64 / 2);
                let handle =
                    RenewalHandle::start(executor, config, renewal_interval, discovery_timeout);

                Ok((external_port, handle))
            }
            Err(e) => {
                // Check if it's a port conflict error (error code 718)
                if crate::client::is_port_conflict_error(&e) {
                    tracing::info!(
                        "Port {} already in use, using AddAnyPortMapping",
                        external_port
                    );

                    // Use AddAnyPortMapping to let gateway choose a port
                    let actual_port = self
                        .add_any_port_mapping(
                            internal_port,
                            external_port,
                            internal_addr,
                            protocol,
                            description,
                            lease_duration,
                        )
                        .await?;

                    // Create renewal handle with the gateway-selected port
                    let config = RenewalConfig {
                        internal_port,
                        external_port: actual_port,
                        protocol,
                        description: description.to_string(),
                        gateway: Some(self.clone()),
                        lease_duration,
                    };

                    let renewal_interval = Duration::from_secs(lease_duration as u64 / 2);
                    let handle =
                        RenewalHandle::start(executor, config, renewal_interval, discovery_timeout);

                    Ok((actual_port, handle))
                } else {
                    // Some other error - propagate it
                    Err(e)
                }
            }
        }
    }

    pub async fn delete_port_mapping(
        &self,
        external_port: u16,
        protocol: crate::client::Protocol,
    ) -> Result<()> {
        let args = format!(
            "<NewRemoteHost></NewRemoteHost>\
             <NewExternalPort>{}</NewExternalPort>\
             <NewProtocol>{}</NewProtocol>",
            external_port, protocol
        );

        self.soap_request("DeletePortMapping", &args).await?;
        Ok(())
    }

    pub async fn get_external_ip(&self) -> Result<Ipv4Addr> {
        let response = self.soap_request("GetExternalIPAddress", "").await?;

        // Parse SOAP response to extract IP address
        // <NewExternalIPAddress>192.168.1.1</NewExternalIPAddress>
        let ip_str = Self::extract_xml_tag(&response, "NewExternalIPAddress").ok_or_else(|| {
            Error::InvalidResponse("Could not parse external IP address".to_string())
        })?;

        // Validate and convert to Ipv4Addr
        ip_str
            .parse::<Ipv4Addr>()
            .map_err(|_| Error::InvalidResponse(format!("Invalid IPv4 address: {}", ip_str)))
    }

    /// Get a specific port mapping entry by index
    async fn get_generic_port_mapping_entry(&self, index: u32) -> Result<PortMappingEntry> {
        let args = format!("<NewPortMappingIndex>{}</NewPortMappingIndex>", index);
        let response = self
            .soap_request("GetGenericPortMappingEntry", &args)
            .await?;

        // Parse the SOAP response
        // <NewRemoteHost></NewRemoteHost>
        // <NewExternalPort>1234</NewExternalPort>
        // <NewProtocol>TCP</NewProtocol>
        // <NewInternalPort>5678</NewInternalPort>
        // <NewInternalClient>192.168.1.100</NewInternalClient>
        // <NewEnabled>1</NewEnabled>
        // <NewPortMappingDescription>description</NewPortMappingDescription>
        // <NewLeaseDuration>3600</NewLeaseDuration>

        Self::parse_port_mapping_from_xml(&response)
    }

    /// Get all port mappings (IGDv1 compatible using GetGenericPortMappingEntry)
    pub async fn get_port_mappings(&self) -> Result<Vec<PortMappingEntry>> {
        let mut mappings = Vec::new();
        let mut index = 0u32;

        // Try to fetch mappings starting from index 0
        // Stop when we get an error (typically 713 - SpecifiedArrayIndexInvalid)
        loop {
            match self.get_generic_port_mapping_entry(index).await {
                Ok(mapping) => {
                    tracing::debug!(
                        "Found port mapping {}: {} -> {}:{} ({})",
                        index,
                        mapping.external_port,
                        mapping.internal_client,
                        mapping.internal_port,
                        mapping.protocol
                    );
                    mappings.push(mapping);
                    index += 1;
                }
                Err(e) => {
                    // Error code 713 means we've reached the end of the list
                    // Error code 606 means the action is not authorized (some routers)
                    if e.to_string().contains("713") || e.to_string().contains("606") {
                        tracing::debug!("Reached end of port mapping list at index {}", index);
                        break;
                    }
                    // For other errors, if we have at least one mapping, return them
                    // Otherwise, propagate the error
                    if index == 0 {
                        return Err(e);
                    } else {
                        tracing::debug!(
                            "Stopped fetching mappings at index {} due to error: {}",
                            index,
                            e
                        );
                        break;
                    }
                }
            }
        }

        Ok(mappings)
    }

    /// Get all port mappings using GetListOfPortMappings (IGDv2 only)
    /// This is more efficient as it can fetch multiple mappings in one request
    pub async fn get_port_mappings_list(&self) -> Result<Vec<PortMappingEntry>> {
        let mut mappings = Vec::new();
        let mut index = 0u32;
        const BATCH_SIZE: u32 = 100; // Maximum number of entries per request

        loop {
            let args = format!(
                "<NewStartPortMappingIndex>{}</NewStartPortMappingIndex>\
                 <NewMaxEntries>{}</NewMaxEntries>",
                index, BATCH_SIZE
            );

            match self.soap_request("GetListOfPortMappings", &args).await {
                Ok(response) => {
                    // Parse the response which contains multiple port mappings
                    // The response structure is complex with nested XML tags
                    let batch_mappings = Self::parse_port_mapping_list(&response)?;
                    if batch_mappings.is_empty() {
                        tracing::debug!("No more mappings found at index {}", index);
                        break;
                    }
                    tracing::debug!(
                        "Fetched {} mappings starting at index {}",
                        batch_mappings.len(),
                        index
                    );
                    mappings.extend(batch_mappings);
                    index += BATCH_SIZE;
                }
                Err(e) => {
                    // GetListOfPortMappings not supported (IGDv1) or other error
                    if e.to_string().contains("600") || e.to_string().contains("601") {
                        tracing::info!("GetListOfPortMappings not supported, gateway is IGDv1");
                        return Err(Error::GatewayError(
                            "GetListOfPortMappings not supported (IGDv1 gateway)".to_string(),
                        ));
                    }
                    if index == 0 {
                        return Err(e);
                    } else {
                        tracing::debug!(
                            "Stopped fetching mappings at index {} due to error: {}",
                            index,
                            e
                        );
                        break;
                    }
                }
            }
        }

        Ok(mappings)
    }

    /// Parse GetListOfPortMappings response using quick-xml.
    /// Extracts multiple port mapping entries from the SOAP response.
    fn parse_port_mapping_list(xml: &str) -> Result<Vec<PortMappingEntry>> {
        use quick_xml::events::Event;
        use quick_xml::Reader;

        let mut mappings = Vec::new();
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();

        let mut in_port_mapping_entry = false;
        let mut entry_content = String::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    let tag_name_cow = e.name();
                    let tag_name = tag_name_cow.as_ref();
                    let tag_str = std::str::from_utf8(tag_name).unwrap_or("");
                    let local_name = tag_str.split(':').next_back().unwrap_or(tag_str);

                    if local_name == "NewPortMappingEntry" {
                        in_port_mapping_entry = true;
                        entry_content.clear();
                    }

                    if in_port_mapping_entry {
                        // Reconstruct the opening tag
                        entry_content.push('<');
                        entry_content.push_str(local_name);
                        // Copy attributes if present
                        for attr in e.attributes().flatten() {
                            entry_content.push(' ');
                            let key_cow = attr.key;
                            if let Ok(key) = std::str::from_utf8(key_cow.as_ref()) {
                                entry_content.push_str(key);
                            }
                            entry_content.push_str("=\"");
                            if let Ok(value) = std::str::from_utf8(&attr.value) {
                                entry_content.push_str(value);
                            }
                            entry_content.push('"');
                        }
                        entry_content.push('>');
                    }
                }
                Ok(Event::Text(ref e)) => {
                    if in_port_mapping_entry {
                        if let Ok(text) = std::str::from_utf8(e) {
                            if let Ok(unescapeed) = quick_xml::escape::unescape(text) {
                                entry_content.push_str(&unescapeed);
                            } else {
                                entry_content.push_str(text);
                            }
                        }
                    }
                }
                Ok(Event::End(ref e)) => {
                    let tag_name_cow = e.name();
                    let tag_name = tag_name_cow.as_ref();
                    let tag_str = std::str::from_utf8(tag_name).unwrap_or("");
                    let local_name = tag_str.split(':').next_back().unwrap_or(tag_str);

                    if in_port_mapping_entry {
                        entry_content.push_str("</");
                        entry_content.push_str(local_name);
                        entry_content.push('>');

                        // When we close the PortMappingEntry, parse it
                        if local_name == "NewPortMappingEntry" {
                            in_port_mapping_entry = false;
                            let entry = Self::parse_port_mapping_from_xml(&entry_content)?;
                            mappings.push(entry);
                        }
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => {
                    tracing::warn!("XML parsing error in parse_port_mapping_list: {}", e);
                    return Err(Error::InvalidResponse(format!("XML parsing error: {}", e)));
                }
                _ => {}
            }
            buf.clear();
        }

        Ok(mappings)
    }

    /// Helper to extract XML tag content
    /// Parse port mapping entry fields from XML response.
    /// Extracts all standard UPnP port mapping fields and returns a PortMappingEntry.
    fn parse_port_mapping_from_xml(xml: &str) -> Result<PortMappingEntry> {
        let remote_host = Self::extract_xml_tag(xml, "NewRemoteHost").unwrap_or_default();
        let external_port = Self::extract_xml_tag(xml, "NewExternalPort")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| Error::InvalidResponse("Could not parse external port".to_string()))?;
        let protocol = Self::extract_xml_tag(xml, "NewProtocol")
            .ok_or_else(|| Error::InvalidResponse("Could not parse protocol".to_string()))?;
        let internal_port = Self::extract_xml_tag(xml, "NewInternalPort")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| Error::InvalidResponse("Could not parse internal port".to_string()))?;
        let internal_client = Self::extract_xml_tag(xml, "NewInternalClient")
            .ok_or_else(|| Error::InvalidResponse("Could not parse internal client".to_string()))?;
        let enabled = Self::extract_xml_tag(xml, "NewEnabled")
            .and_then(|s| s.parse::<u32>().ok())
            .map(|x| x == 1)
            .unwrap_or(true);
        let description =
            Self::extract_xml_tag(xml, "NewPortMappingDescription").unwrap_or_default();
        let lease_duration = Self::extract_xml_tag(xml, "NewLeaseDuration")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);

        Ok(PortMappingEntry {
            remote_host,
            external_port,
            protocol,
            internal_port,
            internal_client,
            enabled,
            description,
            lease_duration,
        })
    }

    /// Extract text content from an XML tag using quick-xml parser.
    /// This properly handles XML namespaces, attributes, and formatting.
    fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
        use quick_xml::events::Event;
        use quick_xml::Reader;

        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);
        let mut buf = Vec::new();

        let mut in_target_tag = false;

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(ref e)) => {
                    // Check if this is our target tag (ignoring namespaces)
                    let tag_name_cow = e.name();
                    let tag_name = tag_name_cow.as_ref();
                    let tag_str = std::str::from_utf8(tag_name).ok()?;
                    // Remove namespace prefix if present
                    let local_name = tag_str.split(':').next_back().unwrap_or(tag_str);

                    if local_name == tag {
                        in_target_tag = true;
                    }
                }
                Ok(Event::Text(ref e)) => {
                    if in_target_tag {
                        if let Ok(text) = std::str::from_utf8(e) {
                            if let Ok(unescapeed) = quick_xml::escape::unescape(text) {
                                return Some(unescapeed.into_owned());
                            }
                        }
                    }
                }
                Ok(Event::End(ref e)) => {
                    let tag_name_cow = e.name();
                    let tag_name = tag_name_cow.as_ref();
                    let tag_str = std::str::from_utf8(tag_name).ok()?;
                    let local_name = tag_str.split(':').next_back().unwrap_or(tag_str);

                    if local_name == tag {
                        in_target_tag = false;
                    }
                }
                Ok(Event::Eof) => {
                    // Log if we didn't find the tag
                    tracing::debug!(
                        "XML tag '{}' not found in document (first 200 chars: {})",
                        tag,
                        &xml[..xml.len().min(200)]
                    );
                    break;
                }
                Err(e) => {
                    tracing::warn!("XML parsing error in extract_xml_tag for '{}': {}", tag, e);
                    tracing::debug!(
                        "XML content (first 300 chars): {}",
                        &xml[..xml.len().min(300)]
                    );
                    break;
                }
                _ => {}
            }
            buf.clear();
        }

        None
    }
}
