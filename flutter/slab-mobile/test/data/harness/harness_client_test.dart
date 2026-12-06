
import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:slab_mobile/data/harness/harness_client.dart';
import 'package:slab_mobile/data/harness/harness_methods.dart';

import 'fake_slab_socket.dart';

const baseUrl = 'http://127.0.0.1:3000';

void main() {
  tearDown(() {
    FakeSlabSocket.instanceCount = 0;
  });

  test('harnessWebSocketUri builds ws(s)://…?session=', () {
    final ws = harnessWebSocketUri(Uri.parse('http://192.168.1.5:3000'), 'séance 1');
    expect(ws.scheme, 'ws');
    expect(ws.path, '/v1/agents/harness');
    expect(ws.query, 'session=s%C3%A9ance%201');

    final wss = harnessWebSocketUri(Uri.parse('https://slab.example.com/base'), 't');
    expect(wss.scheme, 'wss');
    expect(wss.host, 'slab.example.com');
  });

  test('open() dials, completes the initialize handshake, and reaches ready', () async {
    final socket = FakeSlabSocket();
    final factory = FakeSocketFactory([socket]);
    final client = HarnessClient(baseUrl: Uri.parse(baseUrl), sessionId: 's1', socketFactory: factory.call);

    await client.open();
    expect(client.status, HarnessStatus.ready);
    expect(socket.countRequests(HarnessMethod.initialize), 1);
    expect(socket.requests.first['params'], {
      'clientInfo': {'name': 'slab-mobile', 'version': '1.0'},
    });

    await client.close();
  });

  test('the dial offers the slab protocol and the admin token as subprotocols', () async {
    final offered = <List<String>?>[];
    Future<SlabSocket> factory(Uri uri, {List<String>? protocols}) async {
      offered.add(protocols);
      return FakeSlabSocket();
    }

    final plain = HarnessClient(baseUrl: Uri.parse(baseUrl), sessionId: 's1', socketFactory: factory);
    await plain.open();
    await plain.close();

    final withToken = HarnessClient(
      baseUrl: Uri.parse(baseUrl),
      sessionId: 's1',
      socketFactory: factory,
      adminToken: 'secret-token',
    );
    await withToken.open();
    await withToken.close();

    expect(offered, [
      ['slab'],
      ['slab', 'slab.auth.c2VjcmV0LXRva2Vu'],
    ]);
  });

  test('requests are correlated by id and settle with the matching result', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => {'echo': method});
    final client = HarnessClient(baseUrl: Uri.parse(baseUrl), sessionId: 's1', socketFactory: FakeSocketFactory([socket]).call);

    final result = await client.sendRequest('thread/list');
    expect(result, {'echo': 'thread/list'});
    await client.close();
  });

  test('error responses reject the caller', () async {
    final socket = FakeSlabSocket();
    final client = HarnessClient(baseUrl: Uri.parse(baseUrl), sessionId: 's1', socketFactory: FakeSocketFactory([socket]).call);

    await client.open();
    // Route around the auto-responder: script the reply from the outside.
    final pending = client.sendRequest('thread/resume');
    await Future<void>.delayed(Duration.zero); // let the request hit the wire
    final id = socket.requests.last['id'];
    socket.serverError(id, 'no thread to resume', code: -32002);
    await expectLater(pending, throwsA(isA<HarnessRpcException>()));
    await client.close();
  });

  test('unexpected drop rejects pending requests, reconnects, and re-initializes', () async {
    // socket1 has NO responder: model/list stays pending across the drop.
    final socket1 = FakeSlabSocket();
    final socket2 = FakeSlabSocket(onRequest: (method, params) => {'ok': true});
    final factory = FakeSocketFactory([socket1, socket2]);
    final client = HarnessClient(
      baseUrl: Uri.parse(baseUrl),
      sessionId: 's1',
      socketFactory: factory.call,
      backoffBase: const Duration(milliseconds: 1),
    );
    final statuses = <HarnessStatus>[];
    client.statusStream.listen(statuses.add);

    await client.open();

    // A request in flight when the transport drops must reject, not hang.
    final pending = client.sendRequest('model/list');
    await Future<void>.delayed(Duration.zero); // request is now pending on the socket
    socket1.drop();
    await expectLater(pending, throwsStateError);

    // The client redials + re-initializes on its own.
    await pumpEventQueue();
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(client.status, HarnessStatus.ready);
    expect(factory.created.length, 2);
    expect(socket2.countRequests(HarnessMethod.initialize), 1);
    expect(statuses, containsAll([HarnessStatus.reconnecting, HarnessStatus.ready]));

    await client.close();
  });

  test('user-initiated close() stops reconnection', () async {
    final socket1 = FakeSlabSocket();
    final socket2 = FakeSlabSocket();
    final factory = FakeSocketFactory([socket1, socket2]);
    final client = HarnessClient(
      baseUrl: Uri.parse(baseUrl),
      sessionId: 's1',
      socketFactory: factory.call,
      backoffBase: const Duration(milliseconds: 1),
    );

    await client.open();
    await client.close(); // user close, then simulate a late stream-done
    socket1.drop();
    await pumpEventQueue();
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(client.status, HarnessStatus.closed);
    expect(factory.created.length, 1); // no redial after user close
  });

  test('notifications reach subscribers with method and params', () async {
    final socket = FakeSlabSocket();
    final client = HarnessClient(baseUrl: Uri.parse(baseUrl), sessionId: 's1', socketFactory: FakeSocketFactory([socket]).call);
    await client.open();

    final received = <String>[];
    final sub = client.notifications.listen((n) => received.add(n.method));
    socket.push(HarnessNotification.itemAgentMessageDelta, {'itemId': 'a', 'delta': 'hi'});
    await pumpEventQueue();
    expect(received, [HarnessNotification.itemAgentMessageDelta]);
    await sub.cancel();
    await client.close();
  });

  test('a reconnect keeps retrying when the dial itself times out', () async {
    final socket1 = FakeSlabSocket();
    final socket3 = FakeSlabSocket(onRequest: (method, params) => {'ok': true});
    var dials = 0;
    final client = HarnessClient(
      baseUrl: Uri.parse(baseUrl),
      sessionId: 's1',
      socketFactory: (uri, {protocols}) {
        dials += 1;
        // The second dial never completes, the way a slow network times out.
        return switch (dials) {
          1 => Future<SlabSocket>.value(socket1),
          2 => Completer<SlabSocket>().future,
          _ => Future<SlabSocket>.value(socket3),
        };
      },
      backoffBase: const Duration(milliseconds: 1),
      wsOpenTimeout: const Duration(milliseconds: 50),
    );
    await client.open();
    socket1.drop();
    await pumpEventQueue();

    // The dial timeout elapses for the hanging dial, then the backoff fires.
    final deadline = DateTime.now().add(const Duration(seconds: 3));
    while (client.status != HarnessStatus.ready && DateTime.now().isBefore(deadline)) {
      await Future<void>.delayed(const Duration(milliseconds: 20));
    }

    expect(client.status, HarnessStatus.ready, reason: 'the retry chain must survive a failed dial');
    expect(dials, 3);
    await client.close();
  });

  // FE-01: `thread/compact/start` only answers once the LLM has summarized
  // the thread, so the cap every other request shares used to cut it off.
  test('thread/compact/start waits for a cap of its own', () async {
    // Answers the handshake and nothing else.
    final socket = FakeSlabSocket();
    final client = HarnessClient(
      baseUrl: Uri.parse(baseUrl),
      sessionId: 's1',
      socketFactory: FakeSocketFactory([socket]).call,
      requestTimeout: const Duration(milliseconds: 50),
      compactStartTimeout: const Duration(milliseconds: 400),
    );
    await client.open();

    var compactSettled = false;
    final compact = client.threadCompactStart(threadId: 't1');
    compact.then((_) => null, onError: (Object _) {
      compactSettled = true;
      return null;
    });

    await expectLater(client.sendRequest('model/list'), throwsA(isA<TimeoutException>()));
    expect(compactSettled, isFalse, reason: 'the default cap must not cut compaction short');

    await expectLater(
      compact,
      throwsA(
        isA<TimeoutException>().having((e) => e.message, 'message', 'harness request timed out: thread/compact/start'),
      ),
    );
    await client.close();
  });

  test('a socket abandoned by a failed handshake cannot tear down its replacement', () async {
    // The first socket never answers, so the `initialize` handshake times out
    // on it while it stays open and listened to.
    final socket1 = _SilentSocket();
    // Answers the handshake and nothing else: `thread/list` stays pending on it.
    final socket2 = FakeSlabSocket();
    var dials = 0;
    final client = HarnessClient(
      baseUrl: Uri.parse(baseUrl),
      sessionId: 's1',
      socketFactory: (uri, {protocols}) {
        dials += 1;
        return Future<SlabSocket>.value(dials == 1 ? socket1 : socket2);
      },
      backoffBase: const Duration(milliseconds: 1),
      requestTimeout: const Duration(milliseconds: 300),
    );
    await expectLater(client.open(), throwsA(isA<TimeoutException>()));
    await client.open();
    expect(client.status, HarnessStatus.ready);

    final pending = client.sendRequest('thread/list');
    var rejected = false;
    pending.then((_) => null, onError: (Object _) {
      rejected = true;
      return null;
    });
    await Future<void>.delayed(Duration.zero);
    socket1.drop(); // the abandoned socket closes late
    await pumpEventQueue();
    await Future<void>.delayed(const Duration(milliseconds: 20));

    expect(dials, 2, reason: 'a replaced socket must not trigger a reconnect');
    expect(rejected, isFalse, reason: 'requests on the live socket must survive');
    await client.close();
  });
}

/// A socket that records requests but never answers them.
class _SilentSocket extends FakeSlabSocket {
  @override
  void send(String data) {
    final frame = jsonDecode(data);
    if (frame is Map<String, Object?>) requests.add(frame);
  }
}
