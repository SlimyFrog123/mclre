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

//! Minimal HTTP client for UPnP SOAP requests
//! Uses async-net from smol ecosystem to avoid dependency conflicts

use crate::error::{Error, Result};
use smol::{
    io::{AsyncReadExt, BufReader},
    net::TcpStream,
};
use std::time::Duration;

/// Default timeout for HTTP requests
const HTTP_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Simple HTTP response
pub struct HttpResponse {
    pub status_code: u16,
    pub reason_phrase: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Get the status as a string (e.g., "200 OK")
    pub fn status(&self) -> String {
        format!("{} {}", self.status_code, self.reason_phrase)
    }

    /// Get body as string
    pub fn body_string(self) -> Result<String> {
        String::from_utf8(self.body).map_err(|e| Error::Http(format!("Invalid UTF-8: {}", e)))
    }

    /// Check if status is OK (200)
    pub fn is_ok(&self) -> bool {
        self.status_code == 200
    }
}

/// Connect to host with timeout
pub async fn tcp_connect_with_timeout(host: &str) -> Result<TcpStream> {
    use smol::{future::race, Timer};

    let connect_fut = TcpStream::connect(host);
    let timeout_fut = async {
        Timer::after(TCP_CONNECT_TIMEOUT).await;
        Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "connect timeout",
        ))
    };
    race(connect_fut, timeout_fut).await.map_err(|e| {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            format!(
                "TCP connect to {} timed out after {:?}: {}",
                host, TCP_CONNECT_TIMEOUT, e
            ),
        ))
    })
}

/// Send HTTP request and read response with timeout
pub async fn send_http_request(
    host: &str,
    method: &str,
    path: &str,
    headers: &[(impl AsRef<str>, impl AsRef<str>)],
    body: &[u8],
) -> Result<HttpResponse> {
    use smol::{future::race, io::AsyncBufReadExt, io::AsyncWriteExt, Timer};

    // Connect with timeout
    let mut stream = tcp_connect_with_timeout(host).await?;

    // Build HTTP request
    let mut request = format!("{} {} HTTP/1.1\r\n", method, path);

    for (key, value) in headers {
        request.push_str(&format!("{}: {}\r\n", key.as_ref(), value.as_ref()));
    }

    request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    request.push_str("\r\n");

    // Send request with timeout
    let write_fut = async {
        stream.write_all(request.as_bytes()).await?;
        stream.write_all(body).await?;
        stream.flush().await?;
        Ok::<_, std::io::Error>(())
    };

    let timeout_fut = async {
        Timer::after(HTTP_REQUEST_TIMEOUT).await;
        Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "write timeout",
        ))
    };

    race(write_fut, timeout_fut).await.map_err(|e| {
        Error::Io(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            format!("HTTP write to {} timed out: {}", host, e),
        ))
    })?;

    // Read response with timeout
    let read_fut = async {
        let mut reader = BufReader::new(&mut stream);
        let mut response = Vec::new();

        // Read status line
        let mut status_line = String::new();
        reader.read_line(&mut status_line).await?;

        // Parse status line (e.g., "HTTP/1.1 200 OK")
        let parts: Vec<&str> = status_line.split_whitespace().collect();
        if parts.len() < 2 {
            return Err(Error::InvalidResponse(format!(
                "Invalid status line: {}",
                status_line
            )));
        }

        let status_code: u16 = parts[1]
            .parse()
            .map_err(|_| Error::InvalidResponse(format!("Invalid status code: {}", parts[1])))?;

        let reason_phrase = if parts.len() > 2 {
            parts[2..].join(" ")
        } else {
            String::new()
        };

        // Read headers
        let mut headers = Vec::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).await?;

            let line = line.trim();
            if line.is_empty() {
                break; // Empty line marks end of headers
            }

            // Parse header (e.g., "Content-Type: text/xml")
            if let Some(colon_pos) = line.find(':') {
                let key = line[..colon_pos].trim().to_string();
                let value = line[colon_pos + 1..].trim().to_string();
                headers.push((key, value));
            }
        }

        // Read body
        let content_length = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("Content-Length"))
            .and_then(|(_, v)| v.parse().ok());

        if let Some(len) = content_length {
            // Read exactly Content-Length bytes
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).await?;
            response = body;
        } else {
            // Read until connection closed
            reader.read_to_end(&mut response).await?;
        }

        Ok(HttpResponse {
            status_code,
            reason_phrase,
            headers,
            body: response,
        })
    };

    let timeout_fut = async {
        Timer::after(HTTP_REQUEST_TIMEOUT).await;
        Err(Error::Http(format!("HTTP read from {} timed out", host)))
    };

    race(read_fut, timeout_fut).await
}
