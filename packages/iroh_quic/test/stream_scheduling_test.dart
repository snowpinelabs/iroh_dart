@TestOn('vm')
@Timeout(Duration(seconds: 40))
library;

import 'dart:typed_data';

import 'package:iroh_quic/iroh_quic.dart';
import 'package:test/test.dart';

/// Stream priority and the incremental flag of noq 1.6 (RFC 9218 scheduling). Relay servers are
/// disabled. The client connects to the server through its loopback direct addresses, so the
/// tests do not need a network.
void main() {
  setUpAll(() async {
    await Iroh.init();
  });

  const alpn = 'iroh-dart/sched/0';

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

  Future<(Connection client, Connection server)> pair() async {
    final server = await Endpoint.bind(alpns: [alpn.codeUnits], relayMode: RelayMode.disabled);
    final client = await Endpoint.bind(relayMode: RelayMode.disabled);
    addTearDown(server.close);
    addTearDown(client.close);
    final accepted = server.accept();
    final conn = await client.connect(
      EndpointAddr(server.id, ipAddrs: loopback(server.boundSockets)),
      alpn.codeUnits,
    );
    return (conn, (await accepted)!);
  }

  test('a new stream has priority 0 and is incremental', () async {
    final (client, _) = await pair();
    final send = await client.openUni();
    expect(send.priority, 0);
    expect(send.isIncremental, isTrue);
  });

  test('setPriority and setIncremental change the values', () async {
    final (client, _) = await pair();
    final (send, _) = await client.openBi();
    send.setPriority(42);
    send.setIncremental(false);
    expect(send.priority, 42);
    expect(send.isIncremental, isFalse);
    send.setPriority(-0x80000000);
    expect(send.priority, -0x80000000);
    send.setPriority(0x7FFFFFFF);
    expect(send.priority, 0x7FFFFFFF);
    send.setIncremental(true);
    expect(send.isIncremental, isTrue);
  });

  test('setPriority rejects a value outside the signed 32-bit range', () async {
    final (client, _) = await pair();
    final send = await client.openUni();
    expect(() => send.setPriority(0x80000000), throwsRangeError);
    expect(() => send.setPriority(-0x80000001), throwsRangeError);
    expect(send.priority, 0);
  });

  test('streams with different settings deliver all data', () async {
    final (client, server) = await pair();
    const count = 4;
    final payloads = [
      for (var i = 0; i < count; i++)
        Uint8List.fromList(List<int>.generate(32 * 1024, (j) => (i * 7 + j) & 0xff)),
    ];

    final received = () async {
      final out = <Uint8List>[];
      for (var i = 0; i < count; i++) {
        final recv = await server.acceptUni();
        out.add(await recv.readToEnd(1 << 20));
      }
      return out;
    }();

    final sends = <SendStream>[];
    for (var i = 0; i < count; i++) {
      final send = await client.openUni();
      send.setPriority(i.isEven ? 1 : 0);
      send.setIncremental(i < 2);
      sends.add(send);
    }
    await Future.wait([
      for (var i = 0; i < count; i++) sends[i].writeAll(payloads[i]).then((_) => sends[i].finish()),
    ]);

    final got = await received;
    expect(got.map((p) => p.length), everyElement(32 * 1024));
    // The arrival order depends on the scheduler. Each payload must arrive one time.
    for (final payload in payloads) {
      expect(got.where((g) => _equal(g, payload)), hasLength(1));
    }
  });

  test('the calls throw IrohStreamException after the stream closes', () async {
    final (client, server) = await pair();
    final send = await client.openUni();
    await send.writeAll(Uint8List.fromList('done'.codeUnits));
    await send.finish();
    final recv = await server.acceptUni();
    expect(String.fromCharCodes(await recv.readToEnd(16)), 'done');

    // The stream closes when the peer acknowledges all its data.
    final deadline = DateTime.now().add(const Duration(seconds: 5));
    while (true) {
      try {
        send.priority;
      } on IrohStreamException {
        break;
      }
      expect(DateTime.now().isBefore(deadline), isTrue, reason: 'the stream did not close');
      await Future<void>.delayed(const Duration(milliseconds: 10));
    }
    expect(() => send.setPriority(1), throwsA(isA<IrohStreamException>()));
    expect(() => send.setIncremental(false), throwsA(isA<IrohStreamException>()));
    expect(() => send.isIncremental, throwsA(isA<IrohStreamException>()));
  });
}

bool _equal(Uint8List a, Uint8List b) {
  if (a.length != b.length) return false;
  for (var i = 0; i < a.length; i++) {
    if (a[i] != b[i]) return false;
  }
  return true;
}
