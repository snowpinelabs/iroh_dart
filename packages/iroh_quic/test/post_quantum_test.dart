@TestOn('vm')
@Timeout(Duration(seconds: 40))
library;

import 'dart:typed_data';

import 'package:iroh_quic/iroh_quic.dart';
import 'package:test/test.dart';

/// The post-quantum hybrid TLS key exchange X25519MLKEM768 of iroh 1.7. Relay servers are
/// disabled. The client connects to the server through its loopback direct addresses, so the
/// tests do not need a network.
void main() {
  setUpAll(() async {
    await Iroh.init();
  });

  const alpn = 'iroh-dart/pq/0';

  List<String> loopback(List<String> bound) {
    final out = <String>[];
    for (final b in bound) {
      final i = b.lastIndexOf(':');
      if (i < 0) continue;
      final port = b.substring(i + 1);
      final host = b.substring(0, i);
      out.add(host.startsWith('[') || host.contains(':') ? '[::1]:$port' : '127.0.0.1:$port');
    }
    return out;
  }

  /// Connects a client to a server, echoes one stream, and returns the connection of each side.
  Future<(Connection client, Connection server)> connect({
    required bool clientPqOnly,
    required bool serverPqOnly,
  }) async {
    final server = await Endpoint.bind(
      alpns: [alpn.codeUnits],
      relayMode: RelayMode.disabled,
      requirePostQuantum: serverPqOnly,
    );
    final client = await Endpoint.bind(
      relayMode: RelayMode.disabled,
      requirePostQuantum: clientPqOnly,
    );
    addTearDown(server.close);
    addTearDown(client.close);

    final accepted = server.accept();
    final conn = await client.connect(
      EndpointAddr(server.id, ipAddrs: loopback(server.boundSockets)),
      alpn.codeUnits,
    );
    final serverConn = (await accepted)!;

    final (send, recv) = await conn.openBi();
    final served = () async {
      final (s, r) = await serverConn.acceptBi();
      await s.writeAll(await r.readToEnd(1024));
      await s.finish();
    }();
    await send.writeAll(Uint8List.fromList('quantum'.codeUnits));
    await send.finish();
    expect(String.fromCharCodes(await recv.readToEnd(1024)), 'quantum');
    await served;
    return (conn, serverConn);
  }

  test('two default endpoints negotiate X25519MLKEM768', () async {
    final (client, server) = await connect(clientPqOnly: false, serverPqOnly: false);
    expect(client.keyExchangeGroup, 'X25519MLKEM768');
    expect(server.keyExchangeGroup, 'X25519MLKEM768');
    expect(client.isPostQuantum, isTrue);
    expect(server.isPostQuantum, isTrue);
  });

  test('two post-quantum-only endpoints connect', () async {
    final (client, server) = await connect(clientPqOnly: true, serverPqOnly: true);
    expect(client.isPostQuantum, isTrue);
    expect(server.isPostQuantum, isTrue);
  });

  test('a post-quantum-only server accepts a default client', () async {
    final (client, server) = await connect(clientPqOnly: false, serverPqOnly: true);
    expect(client.isPostQuantum, isTrue);
    expect(server.isPostQuantum, isTrue);
  });
}
