//! The endpoint lifecycle.
//!
//! `Endpoint` is an opaque handle because it owns iroh runtime resources: sockets, tokio tasks,
//! and relay connections. [`endpoint_bind`] hides `Endpoint::builder(presets::N0)` and the rustls
//! crypto provider from Dart. The `tls-ring-ml-kem` feature supplies that crypto provider. It
//! offers the post-quantum hybrid key exchange X25519MLKEM768 first. Each async operation runs on
//! the shared tokio runtime (`crate::runtime::rt`).

use std::str::FromStr;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use flutter_rust_bridge::frb;
use futures::StreamExt;
use iroh::endpoint::{presets, Builder};
use iroh::{Endpoint as IrohEndpoint, RelayMode, RelayUrl, SecretKey, Watcher};
use noq::rustls::crypto::CryptoProvider;

use crate::api::connection::{Connection, Incoming};
use crate::api::key::{build_endpoint_addr, parts_from_endpoint_addr, to_arr32, EndpointAddrParts};
use crate::api::watch::RelayStatusInfo;
use crate::frb_generated::StreamSink;
use crate::runtime::rt;

/// A bound iroh endpoint. This type is an opaque handle. Its methods call iroh on the shared tokio
/// runtime.
#[frb(opaque)]
pub struct Endpoint {
    pub(crate) inner: IrohEndpoint,
}

/// Maps the relay mode number from Dart and the custom relay URLs to an iroh `RelayMode`.
/// The numbers are: 0 = Default, 1 = Disabled, 2 = Staging, 3 = Custom.
/// Returns an error for an unknown number or for a custom relay URL that is not valid.
pub(crate) fn map_relay_mode(kind: i32, custom: Vec<String>) -> Result<RelayMode> {
    Ok(match kind {
        0 => RelayMode::Default,
        1 => RelayMode::Disabled,
        2 => RelayMode::Staging,
        3 => {
            let urls = custom
                .iter()
                .map(|u| RelayUrl::from_str(u).map_err(|e| anyhow!("{e}")))
                .collect::<Result<Vec<RelayUrl>>>()?;
            RelayMode::custom(urls)
        }
        _ => return Err(anyhow!("invalid relay mode discriminant: {kind}")),
    })
}

/// A version of the relay protocol. The endpoint offers the versions at or above its minimum
/// version to each relay server (iroh 1.6). The variants are in order from oldest to newest.
pub enum RelayProtocolVersion {
    /// Version 1. It is the oldest version that iroh supports.
    V1,
    /// Version 2 (iroh 0.98).
    V2,
    /// Version 3 (iroh-relay 1.6). The handshake signature also covers the relay URL. Thus a
    /// malicious relay server cannot use the signature again to disconnect the endpoint from a
    /// different relay server.
    V3,
}

impl From<RelayProtocolVersion> for iroh::RelayProtocolVersion {
    fn from(version: RelayProtocolVersion) -> Self {
        match version {
            RelayProtocolVersion::V1 => Self::V1,
            RelayProtocolVersion::V2 => Self::V2,
            RelayProtocolVersion::V3 => Self::V3,
        }
    }
}

/// Returns a crypto provider that offers only the post-quantum hybrid key exchange
/// X25519MLKEM768. The other parts of the provider are the same as the `ring` default provider.
///
/// rustls 0.23.48 deprecates the `ring` default provider, because its key exchange groups are not
/// post-quantum. This function replaces these groups, so the deprecation does not apply. iroh-relay
/// 1.7 makes its default provider from the same function.
#[allow(deprecated)]
fn post_quantum_only_provider() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        kx_groups: vec![noq::crypto::rustls::X25519MLKEM768],
        ..noq::rustls::crypto::ring::default_provider()
    })
}

/// Sets the crypto provider of `builder` to [`post_quantum_only_provider`] if
/// `require_post_quantum` is `true`. Call this function after the preset, because a preset sets
/// the crypto provider again.
pub(crate) fn apply_post_quantum(builder: Builder, require_post_quantum: bool) -> Builder {
    if require_post_quantum {
        builder.crypto_provider(post_quantum_only_provider())
    } else {
        builder
    }
}

/// Binds a new endpoint with the `presets::N0` configuration. This preset supplies the DNS and
/// pkarr address lookup, the relay servers, and the crypto provider.
///
/// `relay_mode_kind` and `custom_relay_urls` replace the relay configuration. `alpns` sets the ALPN
/// protocols that the endpoint accepts for inbound connections. If you give `secret_key`, it sets
/// the identity of the endpoint. If you do not give it, iroh makes a random secret key.
/// `min_relay_protocol_version` is the oldest relay protocol version that the endpoint offers.
/// The endpoint always offers the post-quantum hybrid key exchange X25519MLKEM768 first. If
/// `require_post_quantum` is `true`, each TLS handshake of the endpoint must use it. This applies
/// to the connections to other endpoints, and also to the relay servers and the other HTTPS
/// services. A handshake with a peer that does not support X25519MLKEM768 then fails.
///
/// Returns an error if `relay_mode_kind` is not valid, if `secret_key` does not have 32 bytes, or
/// if the bind fails.
#[frb]
pub async fn endpoint_bind(
    secret_key: Option<Vec<u8>>,
    alpns: Vec<Vec<u8>>,
    relay_mode_kind: i32,
    custom_relay_urls: Vec<String>,
    min_relay_protocol_version: RelayProtocolVersion,
    require_post_quantum: bool,
) -> Result<Endpoint> {
    let relay_mode = map_relay_mode(relay_mode_kind, custom_relay_urls)?;
    let sk = match secret_key {
        Some(bytes) => Some(SecretKey::from_bytes(&to_arr32(&bytes)?)),
        None => None,
    };
    let inner = rt()
        .spawn(async move {
            let builder = IrohEndpoint::builder(presets::N0)
                .relay_mode(relay_mode)
                .min_relay_protocol_version(min_relay_protocol_version.into())
                .alpns(alpns);
            let mut builder = apply_post_quantum(builder, require_post_quantum);
            if let Some(sk) = sk {
                builder = builder.secret_key(sk);
            }
            let ep = builder.bind().await?;
            Ok::<IrohEndpoint, anyhow::Error>(ep)
        })
        .await
        .map_err(|e| anyhow!("endpoint bind task panicked: {e}"))??;
    Ok(Endpoint { inner })
}

impl Endpoint {
    /// Returns the [`EndpointId`](iroh::EndpointId) of this endpoint as 32 raw bytes. The endpoint
    /// ID is the public key of the endpoint.
    #[frb(sync)]
    pub fn id(&self) -> Vec<u8> {
        self.inner.id().as_bytes().to_vec()
    }

    /// Returns a snapshot of the current endpoint address of this endpoint. The address contains
    /// the endpoint ID, the known relay URLs, and the direct IP addresses.
    #[frb(sync)]
    pub fn addr(&self) -> EndpointAddrParts {
        parts_from_endpoint_addr(&self.inner.addr())
    }

    /// Returns the local socket addresses of this endpoint in `host:port` form.
    #[frb(sync)]
    pub fn bound_sockets(&self) -> Vec<String> {
        self.inner
            .bound_sockets()
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    /// Replaces the list of accepted ALPN protocols. The change applies only to new inbound
    /// connections. The order sets the preference: if a peer offers more than one ALPN, the first
    /// match in this list wins. If the endpoint is closed, iroh ignores the request.
    #[frb(sync)]
    pub fn set_alpns(&self, alpns: Vec<Vec<u8>>) {
        self.inner.set_alpns(alpns);
    }

    /// Returns `true` if the endpoint is closed.
    #[frb(sync)]
    pub fn is_closed(&self) -> bool {
        self.inner.is_closed()
    }

    /// Connects to a remote endpoint with the given ALPN protocol and returns an established
    /// [`Connection`]. This function is the same as `iroh::Endpoint::connect`.
    /// Returns an error if `addr` is not valid or if the connection fails.
    pub async fn connect(&self, addr: EndpointAddrParts, alpn: Vec<u8>) -> Result<Connection> {
        let target = build_endpoint_addr(&addr)?;
        let ep = self.inner.clone();
        let conn = rt()
            .spawn(async move {
                let conn = ep.connect(target, &alpn).await?;
                Ok::<_, anyhow::Error>(conn)
            })
            .await
            .map_err(|e| anyhow!("connect task panicked: {e}"))??;
        Ok(Connection::wrap(conn))
    }

    /// Accepts the next inbound connection and returns it after the handshake.
    ///
    /// This function does all the steps of the iroh chain
    /// `Accept -> Incoming -> Accepting -> Connection`. Returns `None` after the endpoint closes.
    /// Returns an error if the handshake fails.
    pub async fn accept(&self) -> Result<Option<Connection>> {
        let ep = self.inner.clone();
        let maybe = rt()
            .spawn(async move {
                let Some(incoming) = ep.accept().await else {
                    return Ok::<Option<Connection>, anyhow::Error>(None);
                };
                let connecting = incoming.accept()?;
                let conn = connecting.await?;
                Ok(Some(Connection::wrap(conn)))
            })
            .await
            .map_err(|e| anyhow!("accept task panicked: {e}"))??;
        Ok(maybe)
    }

    /// Waits for the next inbound connection and returns it as an [`Incoming`] that is not
    /// accepted yet. The caller can examine the remote address and then call `accept`, `refuse`,
    /// `retry`, or `ignore`. Returns `None` after the endpoint closes.
    pub async fn accept_incoming(&self) -> Result<Option<Incoming>> {
        let ep = self.inner.clone();
        let maybe = rt()
            .spawn(async move {
                Ok::<Option<iroh::endpoint::Incoming>, anyhow::Error>(ep.accept().await)
            })
            .await
            .map_err(|e| anyhow!("accept_incoming task panicked: {e}"))??;
        Ok(maybe.map(Incoming::wrap))
    }

    /// Sends a snapshot of the [`EndpointAddr`](iroh::EndpointAddr) of this endpoint to `sink`
    /// each time the address changes. The address changes when the endpoint finds relay servers or
    /// direct addresses.
    ///
    /// `token` identifies the stream. The Dart subscription calls `cancel_stream` with this token.
    /// This call stops the task and drops the iroh watcher, so no resource leak occurs.
    pub fn watch_addr(&self, token: u64, sink: StreamSink<EndpointAddrParts>) {
        let watcher = self.inner.watch_addr();
        let handle = rt().spawn(async move {
            let mut stream = watcher.stream();
            while let Some(addr) = stream.next().await {
                if sink.add(parts_from_endpoint_addr(&addr)).is_err() {
                    break;
                }
            }
            crate::runtime::unregister_stream(token);
        });
        crate::runtime::register_stream(token, handle.abort_handle());
    }

    /// Sends the connection status of the home relay servers to `sink` each time it changes.
    ///
    /// Each update has one entry for each home relay server with a known URL. The list is empty if
    /// no relay servers are configured, or before the endpoint selects a home relay server.
    /// `token` identifies the stream for `cancel_stream`.
    pub fn home_relay_status(&self, token: u64, sink: StreamSink<Vec<RelayStatusInfo>>) {
        let watcher = self.inner.home_relay_status();
        let handle = rt().spawn(async move {
            let mut stream = watcher.stream();
            while let Some(statuses) = stream.next().await {
                let mapped: Vec<RelayStatusInfo> = statuses
                    .iter()
                    .map(|s| RelayStatusInfo {
                        url: s.url().to_string(),
                        connected: s.is_connected(),
                        last_error: s.last_error().map(|e| e.to_string()),
                        auth_denied_reason: s.auth_denied_reason().map(str::to_string),
                        protocol_incompatible: s.is_protocol_incompatible(),
                    })
                    .collect();
                if sink.add(mapped).is_err() {
                    break;
                }
            }
            crate::runtime::unregister_stream(token);
        });
        crate::runtime::register_stream(token, handle.abort_handle());
    }

    /// Closes the endpoint cleanly. This stops its connections and its background tasks.
    pub async fn close(&self) {
        let inner = self.inner.clone();
        // The task returns a `JoinError` only if it panics. The close is best-effort, so the
        // function ignores this error.
        let _ = rt().spawn(async move { inner.close().await }).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_protocol_versions_cover_iroh() {
        // A new iroh relay protocol version makes this test fail. Then add the version to
        // `RelayProtocolVersion` and to the Dart wrapper.
        assert_eq!(iroh::RelayProtocolVersion::ALL.len(), 3);
        assert_eq!(
            iroh::RelayProtocolVersion::from(RelayProtocolVersion::V1),
            iroh::RelayProtocolVersion::OLDEST
        );
        assert_eq!(
            iroh::RelayProtocolVersion::from(RelayProtocolVersion::V3),
            iroh::RelayProtocolVersion::V3
        );
    }

    #[test]
    fn post_quantum_only_provider_offers_only_x25519mlkem768() {
        let provider = post_quantum_only_provider();
        let groups: Vec<_> = provider.kx_groups.iter().map(|g| g.name()).collect();
        assert_eq!(groups, vec![noq::rustls::NamedGroup::X25519MLKEM768]);
    }
}
