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

//! Error types for UPnP IGD operations

use std::io;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("HTTP error: {0}")]
    Http(String),

    #[error("XML parsing error: {0}")]
    Xml(String),

    #[error("No UPnP gateway found")]
    NoGatewayFound,

    #[error("Invalid response from gateway: {0}")]
    InvalidResponse(String),

    #[error("Port mapping failed: {0}")]
    PortMappingFailed(String),

    #[error("Gateway error: {0}")]
    GatewayError(String),

    #[error("URL parse error: {0}")]
    UrlParse(#[from] url::ParseError),

    #[error("Invalid protocol: {0}")]
    InvalidProtocol(String),

    #[error("UPnP error code {code}: {description}")]
    UpnpErrorCode { code: u32, description: String },
}

impl Clone for Error {
    fn clone(&self) -> Self {
        match self {
            Self::Io(err) => Self::Http(err.to_string()),
            Self::Http(s) => Self::Http(s.clone()),
            Self::Xml(s) => Self::Xml(s.clone()),
            Self::NoGatewayFound => Self::NoGatewayFound,
            Self::InvalidResponse(s) => Self::InvalidResponse(s.clone()),
            Self::PortMappingFailed(s) => Self::PortMappingFailed(s.clone()),
            Self::GatewayError(s) => Self::GatewayError(s.clone()),
            Self::UrlParse(e) => Self::UrlParse(*e),
            Self::InvalidProtocol(s) => Self::InvalidProtocol(s.clone()),
            Self::UpnpErrorCode { code, description } => Self::UpnpErrorCode {
                code: *code,
                description: description.clone(),
            },
        }
    }
}
