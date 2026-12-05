/// Persistent JSON-RPC 2.0 WebSocket client for the `/v1/agents/harness`
/// control plane — the Dart port of
/// `packages/slab-core/src/harness/harness-client.ts` **plus mobile reconnect**.
///
/// One client owns one socket for one slab session: it opens the connection,
/// completes the mandatory `initialize` handshake, correlates requests by id,
/// and dispatches server-pushed notifications. Threads are harness-local and
/// socket-scoped, so the client tracks `currentThreadId` and `lastTurnIndex`
/// (used to separate replayed history from live-turn events).
///
/// Reconnect delta vs. the TS client (which deliberately has none): on an
/// unexpected close the client transitions to `reconnecting`, redials with
/// exponential backoff (500ms·2^n, capped 30s, ±30% jitter), re-runs the
/// `initialize` handshake, and returns to `ready` — the owning controller then
/// re-binds the thread via `thread/resume` (transport restore is the client's
/// job; thread lifecycle stays with the controller, mirroring the TS split).
library;

import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:web_socket_channel/io.dart';
import 'package:web_socket_channel/web_socket_channel.dart';

import 'harness_methods.dart';
import 'harness_types.dart' as proto;
import 'json_rpc.dart';

// ── Socket seam (tests inject fakes; prod uses IOWebSocketChannel) ──────────

/// Minimal socket surface the client needs.
abstract class SlabSocket {
  Stream<String> get incoming;
  void send(String data);
  Future<void> close();
}

/// Dials a harness socket, offering [protocols] on the handshake.
typedef SlabSocketFactory = Future<SlabSocket> Function(Uri uri, {List<String>? protocols});

/// The subprotocol every Slab WebSocket negotiates; the server selects it.
const slabWebSocketProtocol = 'slab';

/// Subprotocols offered on a dial: `slab`, plus the admin token as unpadded
/// base64url. A WebSocket handshake cannot carry an `Authorization` header, so
/// every client — this one included — presents the token here instead.
List<String> slabWebSocketProtocols(String? adminToken) => [
      slabWebSocketProtocol,
      if (adminToken != null && adminToken.isNotEmpty)
        'slab.auth.${base64Url.encode(utf8.encode(adminToken)).replaceAll('=', '')}',
    ];

final class IoWebSocketSocket implements SlabSocket {
  IoWebSocketSocket(this._channel);
  final WebSocketChannel _channel;

  @override
  Stream<String> get incoming => _channel.stream.cast<String>();

  @override
  void send(String data) => _channel.sink.add(data);

  @override
  Future<void> close() => _channel.sink.close();
}

Future<SlabSocket> _defaultSocketFactory(Uri uri, {List<String>? protocols}) async {
  final channel = IOWebSocketChannel.connect(uri, protocols: protocols);
  await channel.ready;
  return IoWebSocketSocket(channel);
}

// ── Client ──────────────────────────────────────────────────────────────────

enum HarnessStatus { idle, opening, ready, reconnecting, closed }

/// Default cap on how long we wait for the WS dial before failing the attempt.
const _wsOpenTimeoutDefault = Duration(seconds: 5);
/// Default cap on how long we wait for any single JSON-RPC response.
const _requestTimeoutDefault = Duration(seconds: 30);
/// Default cap for `thread/compact/start`: it only answers once the LLM has
/// summarized the thread, which outlasts the default cap by far.
const _compactStartTimeoutDefault = Duration(minutes: 10);
const _backoffBaseDefault = Duration(milliseconds: 500);
const _backoffCap = Duration(seconds: 30);

/// Build the harness WS URL: `ws(s)://<origin>/v1/agents/harness?session=<sessionId>`.
Uri harnessWebSocketUri(Uri baseUrl, String sessionId) => baseUrl.replace(
      scheme: baseUrl.scheme == 'https' || baseUrl.scheme == 'wss' ? 'wss' : 'ws',
      path: '/v1/agents/harness',
      query: 'session=${Uri.encodeComponent(sessionId)}',
      fragment: '',
    );

class _Pending {
  _Pending(this.completer, this.timer);
  final Completer<Object?> completer;
  final Timer timer;
}

class HarnessClient {
  HarnessClient({
    required Uri baseUrl,
    required this.sessionId,
    String? adminToken,
    SlabSocketFactory? socketFactory,
    this.clientName = 'slab-mobile',
    this.clientVersion = '1.0',
    Random? random,
    Duration? backoffBase,
    Duration? wsOpenTimeout,
    Duration? requestTimeout,
    Duration? compactStartTimeout,
  })  : _wsUri = harnessWebSocketUri(baseUrl, sessionId),
        _adminToken = adminToken,
        _socketFactory = socketFactory ?? _defaultSocketFactory,
        _random = random ?? Random(),
        _backoffBase = backoffBase ?? _backoffBaseDefault,
        _wsOpenTimeout = wsOpenTimeout ?? _wsOpenTimeoutDefault,
        _requestTimeout = requestTimeout ?? _requestTimeoutDefault,
        _compactStartTimeout = compactStartTimeout ?? _compactStartTimeoutDefault;

  final Uri _wsUri;
  final String sessionId;

  /// The admin token slab-server requires, offered on every dial; `null` when
  /// the server has none.
  final String? _adminToken;
  final String clientName;
  final String clientVersion;
  final SlabSocketFactory _socketFactory;
  final Random _random;
  final Duration _backoffBase;
  final Duration _wsOpenTimeout;
  final Duration _requestTimeout;
  final Duration _compactStartTimeout;

  final _statusController = StreamController<HarnessStatus>.broadcast();
  final _notificationController = StreamController<NotificationFrame>.broadcast();
  final _pending = <int, _Pending>{};

  SlabSocket? _socket;
  HarnessStatus _status = HarnessStatus.idle;
  Future<void>? _opening;
  bool _userClosed = false;
  Timer? _reconnectTimer;
  int _reconnectAttempts = 0;

  /// The harness thread id currently bound on this socket (`thread/start` or
  /// `thread/resume`). Used as the `threadId` for `turn/start` etc.
  String? currentThreadId;

  /// Highest numeric `turnId` seen on the current thread. Live-turn events
  /// have `turnId > lastTurnIndex`; replayed history has `turnId <= lastTurnIndex`.
  int lastTurnIndex = -1;

  HarnessStatus get status => _status;
  Stream<HarnessStatus> get statusStream => _statusController.stream;
  Stream<NotificationFrame> get notifications => _notificationController.stream;

  void _setStatus(HarnessStatus status) {
    if (_status == status) return;
    _status = status;
    if (!_statusController.isClosed) _statusController.add(status);
  }

  /// Connect (if needed) and complete the `initialize` handshake. Idempotent;
  /// also the await point while a reconnect is in flight.
  Future<void> open() {
    if (_status == HarnessStatus.ready) return Future.value();
    return _opening ??= _openFlow().whenComplete(() => _opening = null);
  }

  Future<void> _openFlow() async {
    _setStatus(HarnessStatus.opening);
    await _dial();
    _reconnectAttempts = 0;
    _setStatus(HarnessStatus.ready);
  }

  Future<void> _dial() async {
    // A socket left over from a failed handshake (for example an `initialize`
    // that timed out) is let go first: its later `onDone` must not tear down the
    // socket that replaces it.
    unawaited(_socket?.close() ?? Future<void>.value());
    _socket = null;
    final socket = await _socketFactory(_wsUri, protocols: slabWebSocketProtocols(_adminToken))
        .timeout(_wsOpenTimeout);
    _socket = socket;
    // `socket` is bound to the callbacks so a close is only handled while it is
    // the live socket.
    socket.incoming.listen(
      _handleData,
      onDone: () => _handleClosed(socket),
      onError: (Object _) => _handleClosed(socket),
    );
    // Mandatory handshake — every other method is rejected until this returns.
    await _request(HarnessMethod.initialize, {
      'clientInfo': {'name': clientName, 'version': clientVersion},
    }, raw: true);
  }

  void _handleData(String data) {
    final classified = classifyInbound(parseFrame(data));
    switch (classified) {
      case ResponseFrame(:final id, :final result):
        _settle(id is int ? id : -1, value: result);
      case ErrorFrame(:final id, :final message):
        _settle(id is int ? id : -1, error: HarnessRpcException(message));
      case NotificationFrame():
        if (!_notificationController.isClosed) _notificationController.add(classified);
      case null:
        break; // invalid frames / inbound requests are ignored
    }
  }

  /// Tears the client down because [socket] closed.
  ///
  /// Only the live socket may do that. A socket that was replaced while its
  /// handshake was still pending (see `_dial`) closes later as well; letting it
  /// through would drop the live socket and reject the requests in flight on it.
  void _handleClosed(SlabSocket socket) {
    if (!identical(socket, _socket)) return;
    _detachSocket();
  }

  void _detachSocket() {
    _reconnectTimer?.cancel();
    _socket = null;
    for (final entry in _pending.values) {
      entry.timer.cancel();
      entry.completer.completeError(StateError('harness socket closed'));
    }
    _pending.clear();
    if (_userClosed) {
      _setStatus(HarnessStatus.closed);
      return;
    }
    _setStatus(HarnessStatus.reconnecting);
    _scheduleReconnect();
  }

  void _scheduleReconnect() {
    _reconnectAttempts += 1;
    final exponent = min(_reconnectAttempts - 1, 10);
    final delayMs = min(_backoffBase.inMilliseconds * (1 << exponent), _backoffCap.inMilliseconds);
    // ±30% jitter so multiple clients do not redial in lockstep.
    final jitter = 1.0 + (_random.nextDouble() * 0.6 - 0.3);
    _reconnectTimer = Timer(Duration(milliseconds: (delayMs * jitter).round()), () {
      if (_userClosed) return;
      // Reuse the shared open() gate. A socket that closes mid-handshake is
      // already handled by `_handleClosed` (and has rescheduled); a dial that
      // fails before there is a socket raises no close event, so the retry
      // chain has to be resumed here or it ends with the first failed dial.
      open().catchError((Object _) {
        if (_userClosed || _status == HarnessStatus.reconnecting) return;
        _setStatus(HarnessStatus.reconnecting);
        _scheduleReconnect();
      });
    });
  }

  void _settle(int id, {Object? value, Object? error}) {
    final entry = _pending.remove(id);
    if (entry == null) return;
    entry.timer.cancel();
    if (error != null) {
      entry.completer.completeError(error);
    } else {
      entry.completer.complete(value);
    }
  }

  /// Send a JSON-RPC request and await its `result`. Ensures the socket is
  /// open (and initialized) first, except for `initialize` itself.
  Future<Object?> sendRequest(String method, [Map<String, Object?>? params]) =>
      _request(method, params, raw: false);

  Future<Object?> _request(String method, Map<String, Object?>? params, {required bool raw}) async {
    if (!raw) await open();
    final socket = _socket;
    if (socket == null) throw StateError('harness socket is not open');
    final id = nextRequestId();
    final completer = Completer<Object?>();
    final timer = Timer(_timeoutFor(method), () {
      _settle(id, error: TimeoutException('harness request timed out: $method'));
    });
    _pending[id] = _Pending(completer, timer);
    socket.send(encodeFrame(buildRequestFrame(id, method, params)));
    return completer.future;
  }

  /// How long one request may take: `thread/compact/start` has a cap of its
  /// own, every other method shares the default one.
  Duration _timeoutFor(String method) =>
      method == HarnessMethod.threadCompactStart ? _compactStartTimeout : _requestTimeout;

  // ── Method wrappers (phase-1 subset) ──────────────────────────────────────

  /// `thread/start` → the started thread.
  Future<proto.Thread> threadStart({String? model}) async => proto.Thread.fromJson(
      _expectObject(await sendRequest(HarnessMethod.threadStart, proto.threadStartParams(model: model)))['thread']! as Map<String, Object?>);

  /// `thread/resume` → the resumed thread.
  Future<proto.Thread> threadResume({String? threadId}) async => proto.Thread.fromJson(
      _expectObject(await sendRequest(HarnessMethod.threadResume, proto.threadResumeParams(threadId: threadId)))['thread']! as Map<String, Object?>);

  /// `thread/list` → threads for the session.
  Future<List<proto.Thread>> threadList() async {
    final result = _expectObject(await sendRequest(HarnessMethod.threadList));
    return (result['data'] is List ? result['data']! as List : const [])
        .whereType<Map<String, Object?>>()
        .map(proto.Thread.fromJson)
        .toList(growable: false);
  }

  /// `turn/start` → the ack; the turn's events arrive as notifications.
  /// `effort`/`permissionMode`/`agentType` are optional turn-level overrides
  /// (agentType `"plan"` runs the turn as the plan agent).
  Future<void> turnStart({
    required String threadId,
    required List<Map<String, Object?>> input,
    required String model,
    String? effort,
    String? permissionMode,
    String? agentType,
  }) async {
    await sendRequest(HarnessMethod.turnStart, proto.turnStartParams(
          threadId: threadId,
          input: input,
          model: model,
          effort: effort,
          permissionMode: permissionMode,
          agentType: agentType,
        ));
  }

  /// `turn/interrupt` (best-effort; turnId "0" mirrors the TS client).
  Future<void> turnInterrupt({required String threadId}) async {
    await sendRequest(HarnessMethod.turnInterrupt, proto.turnInterruptParams(threadId: threadId, turnId: '0'));
  }

  /// `thread/fork` → the child thread (the socket re-binds to it).
  Future<proto.Thread> threadFork({required String threadId, String? modelOverride}) async =>
      proto.Thread.fromJson(_threadBody(await sendRequest(
          HarnessMethod.threadFork, proto.threadForkParams(threadId: threadId, modelOverride: modelOverride))));

  /// `thread/rollback` → the thread rolled back to `toTurnId`.
  Future<proto.Thread> threadRollback({required String threadId, required String toTurnId}) async =>
      proto.Thread.fromJson(_threadBody(await sendRequest(
          HarnessMethod.threadRollback, proto.threadRollbackParams(threadId: threadId, toTurnId: toTurnId))));

  /// `thread/compact/start` → compaction result (thread + counters).
  Future<proto.ThreadCompactStartResult> threadCompactStart({required String threadId, String? modelOverride}) async =>
      proto.ThreadCompactStartResult.fromJson(_expectObject(await sendRequest(
          HarnessMethod.threadCompactStart, proto.threadCompactStartParams(threadId: threadId, modelOverride: modelOverride))));

  /// `model/list` → selectable models (first page).
  Future<proto.ModelListResult> modelList() async =>
      proto.ModelListResult.fromJson(_expectObject(await sendRequest(HarnessMethod.modelList)));

  /// `command/list` → the `/`-command registry driving the command menu.
  Future<List<proto.CommandInfo>> commandList() async {
    final result = _expectObject(await sendRequest(HarnessMethod.commandList));
    return (result['data'] is List ? result['data']! as List : const [])
        .whereType<Map<String, Object?>>()
        .map(proto.CommandInfo.fromJson)
        .toList(growable: false);
  }

  /// `approval/resolve` with a persistence scope.
  Future<proto.ApprovalResolveResult> approvalResolve({
    required String threadId,
    required String itemId,
    required bool approved,
    proto.ApprovalScope? scope,
  }) async =>
      proto.ApprovalResolveResult.fromJson(_expectObject(await sendRequest(
          HarnessMethod.approvalResolve,
          proto.approvalResolveParams(threadId: threadId, itemId: itemId, approved: approved, scope: scope))));

  /// Close the socket, reject pending requests, and stop reconnecting.
  Future<void> close() async {
    _userClosed = true;
    _reconnectTimer?.cancel();
    final socket = _socket;
    _detachSocket();
    await socket?.close();
    await _statusController.close();
    await _notificationController.close();
  }
}

class HarnessRpcException implements Exception {
  HarnessRpcException(this.message);
  final String message;
  @override
  String toString() => message;
}

Map<String, Object?> _expectObject(Object? value) {
  if (value is Map<String, Object?>) return value;
  throw const FormatException('harness response was not an object');
}

/// Unwraps the `{"thread": {...}}` result body shared by thread mutations.
Map<String, Object?> _threadBody(Object? value) {
  final body = _expectObject(value);
  return body['thread'] is Map<String, Object?> ? body['thread']! as Map<String, Object?> : const <String, Object?>{};
}
