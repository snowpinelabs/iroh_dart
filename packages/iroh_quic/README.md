# iroh_quic

**Pure-Dart** binding for **[iroh](https://github.com/n0-computer/iroh) 1.x** - peer-to-peer QUIC
networking (endpoints, connections, streams, relays, address lookup) on **desktop Linux, macOS, and
Windows**. **No Flutter required.** For **Android / iOS**, use the companion
[`iroh_flutter`](https://pub.dev/packages/iroh_flutter) plugin: same API, native build bundled into
your app.

`iroh_quic` **wraps** the iroh Rust core; it does not re-implement iroh
in Dart. The Dart API mirrors iroh 1.x's nouns exactly (`Endpoint` / `EndpointId` / `EndpointAddr`,
`addressLookup`), so iroh's docs and the n0 examples transfer directly.

## Quick start

Download the signed prebuilt native library for your platform once (no Rust toolchain needed):

```sh
dart pub add iroh_quic
dart run iroh_quic:setup   # downloads + verifies the prebuilt lib into a per-user cache
```

(Prefer to build it yourself? `cd rust && cargo build --release` instead; the loader finds that too.)

```dart
import 'dart:typed_data';
import 'package:iroh_quic/iroh_quic.dart';

Future<void> main() async {
  // Loads the native library + verifies the ABI handshake. With no arguments the loader checks, in
  // order: a local `cargo build` (rust/target/{debug,release}), the `iroh_quic:setup` cache, and a
  // lib bundled next to the executable. Pass libraryPath: for a custom location.
  await Iroh.init();

  // Identity & addressing (pure data, no runtime).
  final secret = SecretKey.generate();
  print('my id: ${secret.publicKey.toZ32()}'); // publicKey == EndpointId

  // A server that echoes one bidirectional stream.
  const alpn = 'my-app/echo/0';
  final server = await Endpoint.bind(alpns: [alpn.codeUnits]);
  final serving = () async {
    final conn = await server.accept();
    final (send, recv) = await conn!.acceptBi();
    await send.writeAll(await recv.readToEnd(1 << 20));
    await send.finish();
  }();

  // A client that connects and reads the echo back.
  final client = await Endpoint.bind();
  final conn = await client.connect(server.addr, alpn.codeUnits);
  final (send, recv) = await conn.openBi();
  await send.writeAll(Uint8List.fromList('hello'.codeUnits));
  await send.finish();
  print(String.fromCharCodes(await recv.readToEnd(1 << 20))); // hello
  await serving;

  await client.close();
  await server.close();
}
```

## Platforms

Signed prebuilt libraries (downloaded by `dart run iroh_quic:setup`) cover the desktop targets a
pure-Dart program actually runs on:

| Linux x64 | Linux arm64 | macOS x64 | macOS arm64 | Windows x64 | Windows arm64 |
|---|---|---|---|---|---|
| ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

The loader finds the prebuilt in its cache, a local `cargo build` under
`rust/target/{debug,release}/libirohdart_ffi.{so,dylib,dll}`, or a copy next to your compiled
executable, or pass an explicit `libraryPath:`.

**Mobile (Android / iOS):** these are not `dart run` targets. Use the
[`iroh_flutter`](https://pub.dev/packages/iroh_flutter) plugin, which compiles and bundles the native
library into your app automatically.

## Building the native library yourself

Don't want the prebuilt download (offline build, full audit, an unpublished arch, or a custom
profile)? Compile the crate from source. A [Rust toolchain](https://rustup.rs) is the only
prerequisite. The command installs the library into the same cache `iroh_quic:setup` uses, so
`Iroh.init()` finds it automatically:

```sh
dart run iroh_quic:build            # cargo build --release, then install
dart run iroh_quic:build --debug    # faster, unoptimized
```

Equivalently, build by hand and point the loader at the result:

```sh
cd rust && cargo build --release    # produces target/release/libirohdart_ffi.{so,dylib,dll}
```

The loader finds `rust/target/{debug,release}/` automatically when you run from the package root, or
pass `await Iroh.init(libraryPath: '/path/to/libirohdart_ffi.so')` for any location.

## API surface

- **Identity & addressing** - `SecretKey`, `PublicKey` / `EndpointId`, `Signature`, `EndpointAddr`,
  `RelayUrl` (with `signatureCanonical`), `RelayMode`, `RelayMap`.
- **Endpoint** - `Endpoint.bind({secretKey, alpns, relayMode, minRelayProtocolVersion,
  requirePostQuantum})`, `close`, `isClosed`, `setAlpns`, `boundSockets`, `addr`, `connect`,
  `accept`, `acceptIncoming`.
- **Post-quantum TLS** - every endpoint offers the hybrid key exchange X25519MLKEM768 first;
  `requirePostQuantum: true` refuses classical-only peers. `Connection.keyExchangeGroup` and
  `Connection.isPostQuantum` report what the handshake negotiated.
- **Relay protocol** - `RelayProtocolVersion` (`v1`, `v2`, `v3`, `oldest`): the minimum relay
  protocol version that an endpoint offers.
- **Connection & streams** - `openBi`/`openUni`/`acceptBi`/`acceptUni`, datagrams
  (`sendDatagram`/`readDatagram` and the batch `sendManyDatagrams`/`readManyDatagrams`), `stats`,
  `remoteId`, `alpn`, `keyExchangeGroup`/`isPostQuantum`, `closed`; `SendStream`
  (`writeAll`/`finish`/`reset`/`setAffinity`/`setPriority`/`setIncremental`), `RecvStream`
  (`read`/`readExact`/`readToEnd`/`stop`).
- **Stream scheduling** - `SendStream.setPriority(int)` and `setIncremental(bool)` (RFC 9218):
  higher priority goes first; within a priority, non-incremental streams are sent one after the
  other, incremental streams take turns.
- **Network paths** - `Connection.paths` (a snapshot of `PathInfo`: `id`, `remoteAddr`, `isIp`,
  `isRelay`, `isSelected`, `rtt`), `Connection.pathsStream()`, and the wait helpers
  `waitAnyPath`/`waitNoPath`/`waitPathClosed`.
- **Stream affinity** - `SendStream.setAffinity(StreamAffinity.sticky(pathId))` keeps the data of
  a stream on one path; `StreamAffinity.block` and `StreamAffinity.any` stop or release it.
- **Accept filter** - `Incoming` (`remoteAddr`, `accept`/`refuse`/`retry`/`ignore`).
- **Reactive streams** - `Endpoint.watchAddr()`, `Endpoint.homeRelayStatus()` (`RelayStatus`
  with `lastError`, `authDeniedReason`, and `isProtocolIncompatible`), `Connection.pathEvents()`
  (sealed `PathEvent`).
- **Multi-protocol routing** - `Endpoint.router()` -> `RouterBuilder.accept(alpn, handler)` ->
  `spawn()`/`Router.shutdown()`: register a Dart handler per ALPN and let iroh's `Router` dispatch.
- **Custom address lookup** - `Endpoint.bindWithAddressLookup(resolve:)`: dial peers known only by
  their `EndpointId`, resolving their `EndpointAddr` in Dart.

> **Lazy-stream footgun:** a freshly opened `SendStream` is invisible to the peer until the first
> `writeAll`.

### Keep a stream off the relay

iroh 1.5 can pin the data of a stream to one network path. To send data only on a direct path,
wait for that path before you open the stream, and follow the path when it closes:

```dart
var direct = (await conn.waitAnyPath((p) => p.isIp))!.id;
final send = await conn.openUni();
send.setAffinity(StreamAffinity.sticky(direct));

// Follow the direct path. If no direct path is open, block the stream until one opens.
unawaited(() async {
  while (true) {
    final paths = await conn.waitPathClosed(direct);
    if (paths == null) return; // The connection closed.
    final next = paths.where((p) => p.isIp).firstOrNull;
    if (next == null) send.setAffinity(StreamAffinity.block);
    final path = next ?? await conn.waitAnyPath((p) => p.isIp);
    if (path == null) return;
    direct = path.id;
    send.setAffinity(StreamAffinity.sticky(direct));
  }
}());

await send.writeAll(data); // Waits while the stream is blocked.
await send.finish();
```

Blocked data still uses the send window of the connection, so use `StreamAffinity.block` only as a
last resort. This is the iroh `stream_affinity_direct` example in Dart.

### Require relay protocol v3

From iroh 1.6, relay protocol v3 binds the handshake signature to the relay URL. Then a malicious
relay server cannot use the signature again to disconnect the endpoint from a different relay
server. By default, an endpoint also accepts older versions. To refuse them, set a minimum
version, and watch for relay servers that do not support it:

```dart
final endpoint = await Endpoint.bind(minRelayProtocolVersion: RelayProtocolVersion.v3);
endpoint.homeRelayStatus().listen((statuses) {
  for (final relay in statuses.where((s) => s.isProtocolIncompatible)) {
    // Retries do not fix this. Use a different relay server or a lower minimum.
    print('${relay.url} does not support relay protocol v3: ${relay.lastError}');
  }
});
```

A relay server offers v3 only from iroh-relay 1.6, and only if its relay URLs are configured.
A higher minimum also refuses the home relay servers of the peers that the endpoint connects to.

### Post-quantum key exchange

From iroh 1.7, endpoints offer the post-quantum hybrid TLS key exchange X25519MLKEM768 first, so
two current endpoints use it without configuration. To refuse a classical key exchange, bind with
`requirePostQuantum: true`. This applies to every TLS connection of the endpoint: other endpoints,
relay servers, and the address lookup service. Peers before iroh 1.7 then cannot connect.

```dart
final endpoint = await Endpoint.bind(requirePostQuantum: true);
final conn = await endpoint.connect(addr, alpn);
print(conn.keyExchangeGroup); // X25519MLKEM768
assert(conn.isPostQuantum);
```

### Stream priority and incremental scheduling

```dart
final (control, _) = await conn.openBi();
control.setPriority(10); // Control messages go before the bulk data.

for (final file in files) {
  final send = await conn.openUni();
  send.setIncremental(false); // Send each file in one piece, not interleaved with the others.
  await send.writeAll(file);
  await send.finish();
}
```

Run the bundled headless example (`dart run`, no Flutter):

```sh
cd rust && cargo build --release && cd ..
dart pub get
dart run example/iroh_quic_example.dart
```

## Develop

```sh
dart pub get
cargo install flutter_rust_bridge_codegen --version '^2'  # standalone cargo binary
./tool/frb_codegen.sh   # regen FRB glue after editing rust/src/api/*
./tool/check.sh         # cargo build+test, then dart analyze + dart test
```

Requires Rust >= 1.91 (edition 2024; pinned to 1.96.0) and, for Android, NDK r28+.

## License

Apache-2.0 - see [`LICENSE`](LICENSE). The `iroh` crate is MIT OR Apache-2.0.
