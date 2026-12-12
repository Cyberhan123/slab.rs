import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:slab_mobile/domain/conversation/conversation_controller.dart';
import 'package:slab_mobile/domain/conversation/turn_items.dart';
import 'package:slab_mobile/data/harness/harness_client.dart';
import 'package:slab_mobile/data/harness/harness_methods.dart';

import '../../data/harness/fake_slab_socket.dart';

Map<String, Object?> threadPayload() => {
      'thread': {
        'id': 't1',
        'preview': 'p',
        'modelProvider': 'llama',
        'createdAt': 1,
        'turns': [
          {
            'id': '0',
            'status': 'completed',
            'items': [
              {
                'type': 'userMessage',
                'id': 'u1',
                'content': [
                  {'type': 'text', 'text': 'hello'},
                ],
              },
              {'type': 'agentMessage', 'id': 'a1', 'text': 'hi there'},
            ],
          },
          {
            'id': '1',
            'status': 'inProgress',
            'items': [
              {'type': 'agentMessage', 'id': 'a2', 'text': 'partial'},
            ],
          },
        ],
      },
    };

ConversationController buildController(
  FakeSlabSocket socket, {
  Duration? requestTimeout,
  Duration? compactStartTimeout,
}) {
  final client = HarnessClient(
    baseUrl: Uri.parse('http://127.0.0.1:3000'),
    sessionId: 's1',
    socketFactory: FakeSocketFactory([socket]).call,
    backoffBase: const Duration(milliseconds: 1),
    requestTimeout: requestTimeout,
    compactStartTimeout: compactStartTimeout,
  );
  return ConversationController(sessionId: 's1', baseUrl: Uri.parse('http://127.0.0.1:3000'), client: client);
}

/// A controller whose client redials almost at once, so a dropped socket is
/// replaced by the next one the factory hands out.
ConversationController buildReconnectingController(FakeSocketFactory factory) {
  final client = HarnessClient(
    baseUrl: Uri.parse('http://127.0.0.1:3000'),
    sessionId: 's1',
    socketFactory: factory.call,
    backoffBase: const Duration(milliseconds: 1),
  );
  return ConversationController(sessionId: 's1', baseUrl: Uri.parse('http://127.0.0.1:3000'), client: client);
}

Map<String, Object?> pendingApproval(String itemId) => {
  'threadId': 't1',
  'turnId': '0',
  'itemId': itemId,
  'command': 'cargo build',
  'cwd': '/repo',
  'allowedScopes': ['run_once'],
};

/// Records the requests for [silenced] methods without answering them, the
/// way a server that never replies looks from the client.
class _UnansweredSocket extends FakeSlabSocket {
  _UnansweredSocket(this.silenced, {super.onRequest});

  final Set<String> silenced;

  @override
  void send(String data) {
    final frame = jsonDecode(data);
    if (frame is Map<String, Object?> && silenced.contains(frame['method'])) {
      requests.add(frame);
      return;
    }
    super.send(data);
  }
}

void main() {
  tearDown(() {
    FakeSlabSocket.instanceCount = 0;
  });

  test('restore: resume projects history and binds the thread', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    expect(controller.state.threadId, 't1');
    expect(controller.state.messages.length, 2);
    expect(controller.state.messages[0].fromUser, isTrue);
    expect(controller.client.currentThreadId, 't1');
    // Turn 1 is inProgress → excluded from the live threshold so its deltas flow.
    expect(controller.client.lastTurnIndex, 0);

    await controller.dispose();
  });

  test('restore: "no thread to resume" starts a fresh session (not an error)', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload())
      ..failWith = (method) => method == HarnessMethod.threadResume ? 'no thread to resume' : null;
    final controller = buildController(socket);
    await controller.start();

    expect(controller.state.error, isNull);
    expect(controller.state.messages, isEmpty);
    expect(controller.state.threadId, isNull);
    expect(controller.client.lastTurnIndex, -1);
    await controller.dispose();
  });

  test('restore: a real resume failure surfaces as state.error', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload())
      ..failWith = (method) => method == HarnessMethod.threadResume ? 'thread corrupted' : null;
    final controller = buildController(socket);
    await controller.start();

    expect(controller.state.error, contains('thread corrupted'));
    expect(controller.state.messages, isEmpty);
    await controller.dispose();
  });

  test('sendText lazily binds a thread and fires turn/start with text input', () async {
    final socket = FakeSlabSocket(
      onRequest: (method, params) {
        if (method == HarnessMethod.threadStart) {
          return {
            'thread': {'id': 'tNew', 'preview': '', 'modelProvider': '', 'createdAt': 0, 'turns': []},
          };
        }
        return const {};
      },
    )..failWith = (method) => method == HarnessMethod.threadResume ? 'no thread to resume' : null;
    final controller = buildController(socket);
    await controller.start();
    expect(controller.state.threadId, isNull);

    await controller.sendText('ping');

    expect(controller.client.currentThreadId, 'tNew');
    final turnStart = socket.requests.lastWhere((r) => r['method'] == HarnessMethod.turnStart);
    expect(turnStart['params'], {
      'threadId': 'tNew',
      'input': [
        {'type': 'text', 'text': 'ping', 'textElements': []},
      ],
      'model': 'slab-llama',
    });
    // Optimistic user bubble appended.
    expect(controller.state.messages.last.fromUser, isTrue);
    await controller.dispose();
  });

  test('approval notifications queue, resolve, and mark denied on delivered=false', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    socket.push(HarnessNotification.itemCommandExecutionRequestApproval, {
      'threadId': 't1',
      'turnId': '0',
      'itemId': 'c1',
      'command': 'cargo build',
      'cwd': '/repo',
      'allowedScopes': ['run_once'],
    });
    await pumpEventQueue();
    expect(controller.state.approvals.length, 1);
    expect(controller.state.approvals.single.command, 'cargo build');

    // delivered=true → resolved and removed from pending.
    socket.onRequest = (method, params) => {'delivered': true};
    await controller.resolveApproval('c1', true);
    expect(controller.state.approvals, isEmpty);
    expect(controller.state.approvalStatusByItemId['c1']!.name, 'approved');

    // delivered=false → terminal denied (no pending entry exists server-side,
    // so a retry can never succeed) and the call never throws.
    socket.push(HarnessNotification.itemCommandExecutionRequestApproval, {
      'threadId': 't1',
      'turnId': '0',
      'itemId': 'c2',
      'command': 'cargo test',
      'cwd': '/repo',
      'allowedScopes': ['run_once'],
    });
    await pumpEventQueue();
    socket.onRequest = (method, params) => {'delivered': false, 'status': 'pending'};
    await controller.resolveApproval('c2', true);
    expect(controller.state.approvals, isEmpty);
    expect(controller.state.approvalStatusByItemId['c2']!.name, 'denied');
    await controller.dispose();
  });

  test('file-change approvals decode changes and scopes', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    socket.push(HarnessNotification.itemFileChangeRequestApproval, {
      'threadId': 't1',
      'turnId': '0',
      'itemId': 'f1',
      'allowedScopes': ['run_once', 'always_in_workspace', 'unknown_scope'],
      'changes': [
        {'path': 'a.rs', 'type': 'edit', 'diff': '@@ -1 +1 @@'},
      ],
    });
    await pumpEventQueue();
    final approval = controller.state.approvals.single;
    expect(approval.itemId, 'f1');
    expect(approval.changes.single.path, 'a.rs');
    // Unknown wire scopes are dropped, known ones preserved in order.
    expect(approval.allowedScopes.map((s) => s.wire), ['run_once', 'always_in_workspace']);
    await controller.dispose();
  });

  test('a reconnect keeps the approvals that are still pending', () async {
    final first = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final second = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final factory = FakeSocketFactory([first, second]);
    final controller = buildReconnectingController(factory);
    await controller.start();

    first.push(HarnessNotification.itemCommandExecutionRequestApproval, pendingApproval('c1'));
    await pumpEventQueue();
    expect(controller.state.approvals.single.itemId, 'c1');

    // The transport drops and the client resumes the thread on a new socket.
    first.drop();
    await pumpEventQueue();
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(factory.created.length, 2);
    expect(second.countRequests(HarnessMethod.threadResume), 1);
    expect(controller.state.connection, ConnectionPhase.ready);

    expect(controller.state.approvals.map((a) => a.itemId), ['c1']);
    // The server sends the request again on resume; it is the same approval.
    second.push(HarnessNotification.itemCommandExecutionRequestApproval, pendingApproval('c1'));
    await pumpEventQueue();
    expect(controller.state.approvals.length, 1);

    // It still resolves against the resumed connection.
    second.onRequest = (method, params) => {'delivered': true};
    await controller.resolveApproval('c1', true);
    expect(controller.state.approvals, isEmpty);
    expect(controller.state.approvalStatusByItemId['c1']!.name, 'approved');

    await controller.dispose();
  });

  test('resuming another thread drops the approvals of the one left behind', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    socket.push(HarnessNotification.itemCommandExecutionRequestApproval, pendingApproval('c1'));
    await pumpEventQueue();
    expect(controller.state.approvals.length, 1);

    socket.onRequest = (method, params) {
      if (method == HarnessMethod.threadResume) {
        return {
          'thread': {
            'id': 't2',
            'preview': 'p',
            'modelProvider': 'llama',
            'createdAt': 1,
            'turns': const [],
          },
        };
      }
      return const {};
    };
    await controller.reconnect();

    expect(controller.state.threadId, 't2');
    expect(controller.state.approvals, isEmpty);
    await controller.dispose();
  });

  test('a turn that ends denies the approvals it left pending', () async {
    for (final terminal in [HarnessNotification.turnCompleted, HarnessNotification.error]) {
      final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
      final controller = buildController(socket);
      await controller.start();

      socket.push(HarnessNotification.itemCommandExecutionRequestApproval, pendingApproval('c1'));
      socket.push(HarnessNotification.itemCommandExecutionRequestApproval, pendingApproval('c2'));
      await pumpEventQueue();
      expect(controller.state.approvals.length, 2);
      // One of them was decided before the turn ended.
      socket.onRequest = (method, params) => {'delivered': true};
      await controller.resolveApproval('c2', false);

      socket.push(terminal, {'threadId': 't1', 'code': 'error', 'message': 'boom'});
      await pumpEventQueue();

      expect(controller.state.approvals, isEmpty, reason: 'after $terminal');
      expect(controller.state.approvalStatusByItemId['c1']!.name, 'denied', reason: 'after $terminal');
      expect(controller.state.approvalStatusByItemId['c2']!.name, 'denied', reason: 'after $terminal');

      await controller.dispose();
    }
  });

  test('model/load notifications drive the loading phase', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    socket.push(HarnessNotification.modelLoadDelta, {
      'threadId': 't1',
      'phase': 'downloading',
      'modelId': 'qwen',
      'downloadedBytes': 10,
      'totalBytes': 100,
    });
    await pumpEventQueue();
    expect(controller.state.turnPhase, TurnPhase.modelLoading);
    expect(controller.state.modelLoad?.downloadedBytes, 10);

    socket.push(HarnessNotification.modelLoadCompleted, {'threadId': 't1', 'modelId': 'qwen', 'status': 'ready'});
    await pumpEventQueue();
    expect(controller.state.modelLoad, isNull);
    await controller.dispose();
  });

  // FE-01: a send whose model has to be loaded is acknowledged at once. When
  // that load fails no turn ever starts, so the terminal notification has to
  // end the wait instead of leaving the thread "running" for good.
  test('a failed model load ends the send with the load error', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    socket.push(HarnessNotification.modelLoadDelta, {'threadId': 't1', 'phase': 'loading', 'modelId': 'qwen'});
    await pumpEventQueue();
    expect(controller.state.turnPhase, TurnPhase.modelLoading);

    socket.push(HarnessNotification.modelLoadCompleted, {
      'threadId': 't1',
      'modelId': 'qwen',
      'status': 'error',
      'error': {'code': 'runtime_failure', 'message': 'all compatible runtime engines failed to load model'},
    });
    await pumpEventQueue();
    expect(controller.state.modelLoad, isNull);
    expect(controller.state.turnPhase, TurnPhase.idle);
    expect(controller.state.error, 'all compatible runtime engines failed to load model');
    await controller.dispose();
  });

  // FE-01: the server may still be loading the model for a turn it would
  // start later, so a send that got no answer is withdrawn explicitly.
  test('a turn/start that never answers is withdrawn with turn/interrupt', () async {
    final socket = _UnansweredSocket({HarnessMethod.turnStart}, onRequest: (method, params) => threadPayload());
    final controller = buildController(socket, requestTimeout: const Duration(milliseconds: 100));
    await controller.start();

    await controller.sendText('ping');

    expect(socket.countRequests(HarnessMethod.turnStart), 1);
    expect(socket.countRequests(HarnessMethod.turnInterrupt), 1);
    expect(controller.state.turnPhase, TurnPhase.idle);
    expect(controller.state.error, contains('harness request timed out: turn/start'));
    await controller.dispose();
  });

  test('restore exposes the user-message turn index for rollback affordances', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();
    expect(controller.state.userMessageTurnIndex, {'u1': 0});
    await controller.dispose();
  });

  test('restore fetches the command registry (fire-and-forget)', () async {
    final socket = FakeSlabSocket(
      onRequest: (method, params) {
        if (method == HarnessMethod.commandList) {
          return {
            'data': [
              {'name': 'compact', 'aliases': <String>[], 'description': '', 'kind': 'control', 'source': 'builtin', 'controlAction': 'compact'},
            ],
          };
        }
        return threadPayload();
      },
    );
    final controller = buildController(socket);
    await controller.start();
    await pumpEventQueue();
    expect(controller.state.commands.single.name, 'compact');
    await controller.dispose();
  });

  test('plan mode rides turn/start as agentType and clears on plan approval', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    controller.setPlanMode(true);
    expect(controller.state.planMode, isTrue);
    await controller.sendText('draft a plan');
    final turnStart = socket.requests.lastWhere((r) => r['method'] == HarnessMethod.turnStart);
    expect(turnStart['params'], containsPair('agentType', 'plan'));

    // A plan approval arrives; approving it clears plan mode.
    socket.push(HarnessNotification.itemCommandExecutionRequestApproval, {
      'threadId': 't1',
      'turnId': '1',
      'itemId': 'p1',
      'command': 'plan',
      'cwd': '/repo',
      'allowedScopes': ['run_once'],
      'planSnapshot': {'plan_id': 'x'},
    });
    await pumpEventQueue();
    expect(controller.state.approvals.single.kind.name, 'plan');

    await controller.resolveApproval('p1', true);
    await pumpEventQueue();
    expect(controller.state.planMode, isFalse);
    await controller.dispose();
  });

  test('send forwards images, effort, and permission mode', () async {
    final socket = FakeSlabSocket(
      onRequest: (method, params) {
        if (method == HarnessMethod.threadStart) {
          return {
            'thread': {'id': 'tNew', 'preview': '', 'modelProvider': '', 'createdAt': 0, 'turns': []},
          };
        }
        return const {};
      },
    )..failWith = (method) => method == HarnessMethod.threadResume ? 'no thread to resume' : null;
    final controller = buildController(socket);
    await controller.start();

    await controller.send(
      text: 'look',
      imageUrls: ['data:image/png;base64,AAA'],
      effort: 'high',
      permissionMode: 'approve_for_me',
    );
    final turnStart = socket.requests.lastWhere((r) => r['method'] == HarnessMethod.turnStart);
    expect(turnStart['params'], {
      'threadId': 'tNew',
      'input': [
        {'type': 'text', 'text': 'look', 'textElements': []},
        {'type': 'image', 'imageUrl': 'data:image/png;base64,AAA', 'detail': 'auto'},
      ],
      'model': 'slab-llama',
      'effort': 'high',
      'permissionMode': 'approve_for_me',
    });
    // Optimistic user bubble carries the image part.
    expect(controller.state.messages.last.parts.whereType<ImageUiPart>(), isNotEmpty);
    await controller.dispose();
  });

  test('auto compaction markers: one compacting per thread, flip on done, drop on skipped', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) => threadPayload());
    final controller = buildController(socket);
    await controller.start();

    socket.push(HarnessNotification.contextCompacting, {'threadId': 't1'});
    socket.push(HarnessNotification.contextCompacting, {'threadId': 't1'}); // dedup
    await pumpEventQueue();
    expect(controller.state.compactionMarkers, hasLength(1));
    expect(controller.state.compactionMarkers.single.phase, CompactionPhase.compacting);

    socket.push(HarnessNotification.contextCompacted, {'threadId': 't1', 'status': 'ok'});
    await pumpEventQueue();
    expect(controller.state.compactionMarkers.single.phase, CompactionPhase.compacted);

    // Next round: started but skipped → the in-progress marker disappears.
    socket.push(HarnessNotification.contextCompacting, {'threadId': 't1'});
    await pumpEventQueue();
    socket.push(HarnessNotification.contextCompacted, {'threadId': 't1', 'status': 'skipped'});
    await pumpEventQueue();
    expect(
      controller.state.compactionMarkers.where((m) => m.phase == CompactionPhase.compacting),
      isEmpty,
    );
    await controller.dispose();
  });

  test('compactThread flips the manual marker and rebinds the compacted history', () async {
    final socket = FakeSlabSocket(onRequest: (method, params) {
      if (method == HarnessMethod.threadCompactStart) {
        return {'thread': threadPayload()['thread'], 'removedMessages': 3, 'outputTokens': 120};
      }
      return threadPayload();
    });
    final controller = buildController(socket);
    await controller.start();

    await controller.compactThread();
    expect(socket.countRequests(HarnessMethod.threadCompactStart), 1);
    expect(controller.state.compactionMarkers.single.mode, CompactionMode.manual);
    expect(controller.state.compactionMarkers.single.phase, CompactionPhase.compacted);
    expect(controller.state.isCompacting, isFalse);
    expect(controller.state.actionError, isNull);
    await controller.dispose();
  });

  // FE-01: only this client stopped waiting; the compaction itself runs on.
  test('a compaction that outlives its request keeps its marker until the thread resumes', () async {
    final socket = _UnansweredSocket({HarnessMethod.threadCompactStart}, onRequest: (method, params) => threadPayload());
    final controller = buildController(socket, compactStartTimeout: const Duration(milliseconds: 100));
    await controller.start();

    await controller.compactThread();

    expect(socket.countRequests(HarnessMethod.threadCompactStart), 1);
    expect(controller.state.isCompacting, isFalse);
    final marker = controller.state.compactionMarkers.single;
    expect(marker.mode, CompactionMode.manual);
    expect(marker.phase, CompactionPhase.compacting);
    expect(marker.awaitingResume, isTrue);
    expect(controller.state.actionError?.message, 'compaction is still running; the history catches up once it finishes');

    // The compaction finishes later: the next resume of the thread settles it.
    await controller.reconnect();
    expect(controller.state.compactionMarkers, isEmpty);
    await controller.dispose();
  });

  test('forkThread rebinds to the child and bumps restoreVersion', () async {
    Map<String, Object?> childPayload() => {
          'thread': {
            'id': 'tChild',
            'preview': 'p',
            'modelProvider': 'llama',
            'createdAt': 2,
            'turns': [
              {
                'id': '0',
                'status': 'completed',
                'items': [
                  {
                    'type': 'userMessage',
                    'id': 'u1',
                    'content': [
                      {'type': 'text', 'text': 'hello'},
                    ],
                  },
                ],
              },
            ],
          },
        };
    final socket = FakeSlabSocket(
      onRequest: (method, params) {
        if (method == HarnessMethod.threadFork) return childPayload();
        if (method == HarnessMethod.threadResume) return childPayload();
        return threadPayload();
      },
    );
    final controller = buildController(socket);
    await controller.start();
    expect(controller.state.restoreVersion, 0);

    await controller.forkThread();
    expect(controller.client.currentThreadId, 'tChild');
    expect(controller.state.threadId, 'tChild');
    expect(controller.state.restoreVersion, 1);
    expect(controller.state.isForking, isFalse);
    await controller.dispose();
  });

  test('rollbackFromTurn retracts the turn and later ones, then re-resumes', () async {
    // After rollback to turn 0 the thread payload loses turn 1.
    Map<String, Object?> rolledBackPayload() {
      final thread = threadPayload()['thread']! as Map<String, Object?>;
      final turns = thread['turns']! as List;
      return {
        'thread': {
          'id': 't1',
          'preview': 'p',
          'modelProvider': 'llama',
          'createdAt': 1,
          'turns': [turns[0]],
        },
      };
    }
    final socket = FakeSlabSocket(
      onRequest: (method, params) => method == HarnessMethod.threadResume ? rolledBackPayload() : threadPayload(),
    );
    final controller = buildController(socket);
    await controller.start();
    expect(controller.state.userMessageTurnIndex, {'u1': 0});

    await controller.rollbackFromTurn(1);
    final rollbackFrame = socket.requests.lastWhere((r) => r['method'] == HarnessMethod.threadRollback);
    expect(rollbackFrame['params'], {'threadId': 't1', 'toTurnId': '0'});
    expect(controller.state.messages, hasLength(2)); // turn 1's partial message is gone
    expect(controller.state.restoreVersion, 1);
    expect(controller.state.isRollingBack, isFalse);

    // Turn 0 is a no-op (never retract the very first turn).
    final requestsBefore = socket.requests.length;
    await controller.rollbackFromTurn(0);
    expect(socket.requests.length, requestsBefore);
    await controller.dispose();
  });
}
