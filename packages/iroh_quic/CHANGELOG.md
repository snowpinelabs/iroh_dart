# Changelog

## 1.6.0

- **iroh 1.6.0:** the Rust core now builds against `iroh` / `iroh-base` / `iroh-dns` 1.6.0.
  It has no breaking API changes. It brings relay fixes: the endpoint gives up its home relay
  server when that server leaves the relay map. A full relay queue drops datagrams and no longer
  stalls the other relay servers. The other dependencies of the native library are at their
  latest compatible versions.
- **Relay protocol v3:** new `Endpoint.bind(minRelayProtocolVersion: ...)` and the same
  parameter of `Endpoint.bindWithAddressLookup`, with the new enum `RelayProtocolVersion`
  (`v1`, `v2`, `v3`, and `oldest`, the default). Relay protocol v3 binds the handshake signature
  to the relay URL. A minimum of `v3` refuses relay servers that do not support it.
- **`RelayStatus.isProtocolIncompatible`:** `true` if the relay server supports none of the relay
  protocol versions that the endpoint offers. Retries do not usually fix this failure.
- **`RelayUrl.signatureCanonical`:** the canonical form of a relay URL that the relay handshake
  signs. Different spellings of the same relay server give the same text.
- **ABI version 6.** The FFI shapes of `endpointBind` and `RelayStatusInfo` changed, so the Dart
  bindings refuse a native library built for ABI 5. Rebuild the native library or re-run
  `dart run iroh_quic:setup`.

## 1.5.0

- **iroh 1.5.0:** the Rust core now builds against `iroh` / `iroh-base` / `iroh-dns` 1.5.0.
  It has no breaking API changes. It brings relay fixes: a relay URL
  keeps its path prefix, so a relay server can run below a path. An empty or bad datagram no
  longer disconnects the receiver. The relay server does not leak connections in the handshake,
  and the debug log does not show proxy credentials.
- **Stream affinity:** new `SendStream.setAffinity` with the sealed `StreamAffinity`
  (`StreamAffinity.any`, `StreamAffinity.sticky(pathId)`, `StreamAffinity.block`). A sticky stream
  sends its data only on one network path, for example, a direct path and never the relay.
  `setAffinity` does not wait for a `writeAll` that is in progress.
- **Network paths:** new `Connection.paths` (a snapshot of `PathInfo` values) and
  `Connection.pathsStream()`. A `PathInfo` has its `PathId`, its remote address, `isIp`,
  `isRelay`, `isSelected`, and `rtt`.
- **Path wait helpers** from iroh 1.5: new `Connection.waitAnyPath`, `Connection.waitNoPath`, and
  `Connection.waitPathClosed`. Each examines the current paths first, and returns `null` if the
  connection closes first.
- `PathOpened`, `PathClosed`, and `PathSelected` have the new field `id`, the `PathId` of the path.
- `RelayUrl.parse` adds a trailing `/` to a URL path that does not have one, as iroh 1.5 does.
  For example, `https://example.com/prefix` becomes `https://example.com/prefix/`.
- **ABI version 5.** The FFI shape of `PathEventInfo` changed, so the Dart bindings refuse a native
  library built for ABI 4. Rebuild the native library or re-run `dart run iroh_quic:setup`.

## 1.4.0

- **Release builds no longer abort on a Rust panic.** The native library now builds with
  `panic = "unwind"`. A panic in the iroh stack becomes a Dart exception; before, it stopped the
  process with SIGABRT and showed no Dart error and no log. The native library is about 1.5 MB
  larger ([#31](https://github.com/snowpinelabs/iroh_dart/issues/31)).
- Fix: stream tokens for `watchAddr`, `homeRelayStatus`, and `pathEvents` come from the native
  library. Before, each isolate counted from 1. Two isolates could then use the same token, and one
  isolate could cancel the stream of the other or make it impossible to cancel
  ([#31](https://github.com/snowpinelabs/iroh_dart/issues/31)).
- **ABI version 4.** The FFI API has the new function `newStreamToken`, so the Dart bindings
  refuse a native library built for ABI 3. Rebuild the native library or re-run
  `dart run iroh_quic:setup`.

## 1.3.0

- **iroh 1.4.1:** the Rust core now builds against `iroh` / `iroh-base` / `iroh-dns` 1.4.1.
  iroh 1.4 has no breaking API changes. It brings bug fixes: pkarr requests use the
  endpoint's proxy, net_report probes do not use the environment's proxy, local addresses update
  on network change, relay receive retries after message drops, and correct proxy credentials.
  It also adds a timeout on captive portal checks and support for IPv6 literal relay URLs.
- New `ConnectionStats.sentPackets` and `ConnectionStats.sentBytes`: the QUIC packets and payload
  bytes sent on all paths. Also new `ConnectionStats.lostPackets` and `ConnectionStats.lostBytes`.
- **ABI version 3.** The FFI shape of `ConnStats` changed, so the Dart bindings refuse a native
  library built for ABI 2. Rebuild the native library or re-run `dart run iroh_quic:setup`.

## 1.2.0

- Version bump in lockstep with `iroh_flutter` 1.2.0, which adds Swift Package Manager support on
  iOS and macOS. The plugin uses a prebuilt `irohdart_ffi.xcframework` from the GitHub release
  `xcframework-v1.2.0`. No changes to the Dart/Rust API.

## 1.1.1

- Version bump in lockstep with `iroh_flutter` 1.1.1 (Android build fix for
  `rustls-platform-verifier` 0.7.1); no changes to the Dart/Rust API.

## 1.1.0

- **iroh 1.3.0:** the Rust core now builds against `iroh` / `iroh-base` / `iroh-dns` 1.3.0
  (was 1.0.0). This brings iroh's bug fixes (relay reconnect, router protocol ordering, Windows
  receive errors) and the new resolver in `iroh-dns`.
- New `Connection.sendManyDatagrams` and `Connection.readManyDatagrams`: send or receive a batch
  of datagrams in one call (iroh 1.3 batch datagram API).
- New `RelayStatus.authDeniedReason`: the reason a relay server denied this endpoint's
  authentication. Retries do not usually fix this, so surface it to the user.
- **ABI version 2.** The FFI surface changed shape, so the Dart bindings refuse a native library
  built for ABI 1. Rebuild the native library or re-run `dart run iroh_quic:setup`.
- Dependencies: `flutter_rust_bridge` 2.13.0 (runtime and codegen), `lints` ^6.1.0, and the latest
  Rust crates (`tokio` 1.53, `futures` 0.3.34, `rustls-platform-verifier` 0.7.1, and more).

## 1.0.3

- Loosen the `flutter_rust_bridge` runtime dependency to `^2.12.0` (was pinned to `2.12.0`).
- Version bump in lockstep with `iroh_flutter` 1.0.3 (Windows/Linux desktop build fix); no
  changes to the Dart/Rust API.

## 1.0.2

- **Rust core (Android):** new JNI bootstrap in `irohdart_ffi` (`src/android.rs`) exporting
  `IrohFlutterPlugin.initAndroidContext`, which installs the app's `JavaVM` + `Context` into
  `ndk-context` and initializes `rustls-platform-verifier`. Fixes the release-build abort
  `android context was not initialized` on `Endpoint.bind` under `iroh_flutter`.

## 1.0.1 - Dart-only (Flutter dropped)

The package is now **pure Dart**: no `flutter` SDK dependency, runnable under
`dart run` / `dart test`. The Dart/Rust API is unchanged; only the packaging moves off Flutter, so
existing code keeps working.

- **Prebuilt native libraries: no Rust toolchain required.** Run `dart run iroh_quic:setup` to
  download a signed (Ed25519) prebuilt cdylib for your desktop platform (Linux/macOS/Windows on
  x64/arm64) into a per-user cache; `Iroh.init()` finds it automatically. Prefer source? `cargo
  build --release` still works and the loader picks that up too.
- The loader now searches, in order: a local `cargo build`, the `iroh_quic:setup` cache, and a
  library bundled next to the compiled executable.
- Release pipeline reworked: CI/release migrated from Flutter to `dart`/`cargo`; the prebuilt
  libraries are cross-compiled, signed, and attached to the version's GitHub Release. The former
  cargokit precompiled-binaries machinery (Flutter-only) was removed.

## 1.0.0

Initial release - a native Dart/Flutter binding for `iroh 1.0`, wrapping the iroh Rust core through
an owned flutter_rust_bridge crate. Supports iOS, Android, macOS, Windows, and Linux.

- **Identity & addressing:** `SecretKey`, `PublicKey`/`EndpointId`, `Signature`, `EndpointAddr`,
  `RelayUrl`, `RelayMode`/`RelayMap` (z-base-32, sign/verify, postcard round-trip).
- **Endpoint lifecycle:** `Endpoint.bind` (hides `presets::N0` + the rustls `CryptoProvider`),
  `close`, `isClosed`, `setAlpns`, `boundSockets`, `addr`. Async via an embedded multi-threaded
  tokio runtime.
- **Connections & streams:** `connect`, `open`/`accept` `bi`/`uni`, datagrams, `stats`, `closed`;
  `SendStream`/`RecvStream`; byte-identical echo verified.
- **Accept loop + filter:** `accept`, `acceptIncoming` -> `Incoming`
  (`remoteAddr`/`accept`/`refuse`/`retry`/`ignore`).
- **Reactive streams:** `watchAddr`, `homeRelayStatus`, `Connection.pathEvents` (sealed
  `PathEvent`), with leak-free cancellation.
- **Multi-protocol:** ALPN-based dispatch over the accept loop, **plus** a `Router`/`ProtocolHandler`
  bridge (`Endpoint.router()`) for in-process multiplexing with Dart async handlers.
- **Custom address lookup:** `Endpoint.bindWithAddressLookup` - resolve a peer's address from its
  `EndpointId` in Dart.
- Structured `IrohException` hierarchy; `IrohCapabilities` describing the supported feature set.
