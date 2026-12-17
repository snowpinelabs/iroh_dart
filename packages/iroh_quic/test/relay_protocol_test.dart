@TestOn('vm')
@Timeout(Duration(seconds: 40))
library;

import 'package:iroh_quic/iroh_quic.dart';
import 'package:test/test.dart';

/// The relay protocol versions of iroh 1.6, the `Endpoint.bind` options, and `RelayStatus`.
/// Relay servers are disabled, so the tests do not need a network.
void main() {
  setUpAll(() async {
    await Iroh.init();
  });

  test('versions are ordered from the oldest to the newest', () {
    expect(RelayProtocolVersion.values, [
      RelayProtocolVersion.v1,
      RelayProtocolVersion.v2,
      RelayProtocolVersion.v3,
    ]);
    expect(RelayProtocolVersion.oldest, RelayProtocolVersion.v1);
  });

  test('bind accepts each minimum relay protocol version', () async {
    for (final version in RelayProtocolVersion.values) {
      final ep = await Endpoint.bind(
        relayMode: RelayMode.disabled,
        minRelayProtocolVersion: version,
      );
      expect(ep.isClosed, isFalse, reason: version.name);
      await ep.close();
    }
  });

  test('bindWithAddressLookup accepts the new options', () async {
    final ep = await Endpoint.bindWithAddressLookup(
      resolve: (_) => null,
      relayMode: RelayMode.disabled,
      minRelayProtocolVersion: RelayProtocolVersion.v3,
      requirePostQuantum: true,
    );
    addTearDown(ep.close);
    expect(ep.isClosed, isFalse);
  });

  test('RelayStatus is not protocol incompatible by default', () {
    const status = RelayStatus(url: 'https://relay.example.com/', connected: true);
    expect(status.isProtocolIncompatible, isFalse);
    expect(status.toString(), isNot(contains('protocolIncompatible')));
    const incompatible = RelayStatus(
      url: 'https://relay.example.com/',
      connected: false,
      lastError: 'supports none of the offered protocol versions: iroh-relay-v3',
      isProtocolIncompatible: true,
    );
    expect(incompatible.toString(), contains('protocolIncompatible'));
  });
}
