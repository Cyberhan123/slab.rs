export interface paths {
    "/health": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Heartbeat endpoint.
         * @description Returns `{"status": "ok", "version": "..."}` with HTTP 200.
         *     Load-balancers and monitoring systems should poll this endpoint.
         */
        get: operations["get_health"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/agents/harness": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["agent_harness"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/agents/responses": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["agent_responses_get"];
        put?: never;
        post: operations["agent_responses_post"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/agents/rollouts": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_rollout_sessions"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/agents/rollouts/{thread_id}/lines": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["read_rollout_lines_endpoint"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/agents/rollouts/{thread_id}/timeline": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["read_rollout_timeline"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/agents/rollouts/{thread_id}/trace": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["read_rollout_trace"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/audio/transcriptions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_audio_transcriptions"];
        put?: never;
        post: operations["transcribe"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/audio/transcriptions/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_audio_transcription"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/backends": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_backends"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/backends/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["backend_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/chat/completions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["chat_completions"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/chat/models": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /**
         * Deprecated chat model listing compatibility route
         * @description Compatibility wrapper over GET /v1/models filtered by capability=chat_generation.
         */
        get: operations["list_chat_models"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/completions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["completions"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/ffmpeg/convert": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["convert"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/images/generations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_image_generations"];
        put?: never;
        post: operations["generate_images"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/images/generations/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_image_generation"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/images/generations/{id}/artifacts/{index}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_image_generation_artifact"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/images/generations/{id}/reference": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_image_generation_reference"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_models"];
        put?: never;
        post: operations["create_model"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/available": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_available_models"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/download": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["download_model"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/import-pack": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["import_model_pack"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/load": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["load_model"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/quantize": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["quantize_model"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/switch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["switch_model"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/unload": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["unload_model"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_model"];
        put: operations["update_model"];
        post?: never;
        delete: operations["delete_model"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/{id}/config-document": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_model_config_document"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/models/{id}/config-selection": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_model_config_selection"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_plugins"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/events": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["plugin_events"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/import-pack": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["import_plugin_pack"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/install": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["install_plugin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/rpc": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["plugin_rpc"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_plugin"];
        put?: never;
        post?: never;
        delete: operations["delete_plugin"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/{id}/api-request": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["plugin_api_request"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/{id}/disable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["disable_plugin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/{id}/enable": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["enable_plugin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/{id}/start": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["start_plugin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/plugins/{id}/stop": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["stop_plugin"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/sessions": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_sessions"];
        put?: never;
        post: operations["create_session"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/sessions/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_session"];
        post?: never;
        delete: operations["delete_session"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/sessions/{id}/agent-history": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_session_agent_history"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/sessions/{id}/messages": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_session_messages"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/settings": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_settings"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/settings/{pmid}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_setting"];
        put: operations["update_setting"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/setup/complete": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Mark the one-time setup as complete (or reset it). */
        post: operations["complete_setup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/setup/provision": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        /** Kick off the one-shot online setup provision task. */
        post: operations["provision_setup"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/setup/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** Return the current environment status (FFmpeg, backends, initialized flag). */
        get: operations["setup_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/subtitles/render": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["render_subtitle"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/system/diagnostics": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["system_diagnostics"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/system/diagnostics/agent-stats": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["agent_diagnostics"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/system/diagnostics/memories": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["memory_diagnostics"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/system/gpu": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["gpu_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/system/gpu/ledger": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["gpu_ledger"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/tasks": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_tasks"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/tasks/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_task"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/tasks/{id}/cancel": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["cancel_task"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/tasks/{id}/restart": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["restart_task"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/tasks/{id}/result": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_task_result"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/ui-state": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_ui_state_batch"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/ui-state/{key}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_ui_state"];
        put: operations["update_ui_state"];
        post?: never;
        delete: operations["delete_ui_state"];
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/video/generations": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["list_video_generations"];
        put?: never;
        post: operations["generate_video"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/video/generations/{id}": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_video_generation"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/video/generations/{id}/artifact": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_video_generation_artifact"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/video/generations/{id}/reference": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["get_video_generation_reference"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["workspace_state"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/close": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["close_workspace"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/console/run": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["console_run"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/directories": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["create_directory"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/directory": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["read_directory"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/files": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["read_file"];
        put: operations["write_file"];
        post: operations["create_file"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/git/commit": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["git_commit"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/git/diff": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["git_diff"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/git/discard": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["git_discard"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/git/stage": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["git_stage"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/git/status": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["git_status"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/git/unstage": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["git_unstage"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/open": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post: operations["open_workspace"];
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/path": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put?: never;
        post?: never;
        delete: operations["delete_path"];
        options?: never;
        head?: never;
        patch: operations["rename_path"];
        trace?: never;
    };
    "/v1/workspace/path/stat": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["stat_path"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/path/validate": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["validate_path"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/plugins/{plugin_id}/preference": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get?: never;
        put: operations["update_plugin_preference"];
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/search": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["search_files"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/search/text": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["search_text"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
    "/v1/workspace/watch": {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        get: operations["watch_workspace"];
        put?: never;
        post?: never;
        delete?: never;
        options?: never;
        head?: never;
        patch?: never;
        trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /** @description Agent configuration provided by the caller. */
        AgentConfigInput: {
            allowed_tools?: string[] | null;
            /** Format: int32 */
            invalid_tool_call_retries?: number | null;
            /** Format: int32 */
            max_tokens?: number | null;
            /** Format: int32 */
            max_turns?: number | null;
            /** Format: float */
            min_p?: number | null;
            model?: string | null;
            /** Format: float */
            presence_penalty?: number | null;
            reasoning_effort?: components["schemas"]["ChatReasoningEffort"] | null;
            /** Format: float */
            repetition_penalty?: number | null;
            structured_output?: components["schemas"]["AgentStructuredOutputInput"] | null;
            system_prompt?: string | null;
            /** Format: float */
            temperature?: number | null;
            /** Format: int32 */
            token_budget?: number | null;
            tool_choice?: components["schemas"]["AgentToolChoiceInput"] | null;
            /** Format: int32 */
            tool_concurrency?: number | null;
            /** Format: int32 */
            top_k?: number | null;
            /** Format: float */
            top_p?: number | null;
            transient?: boolean | null;
            verbosity?: components["schemas"]["ChatVerbosity"] | null;
        };
        /** @description Aggregated agent diagnostics: recent thread stats + recent failed tool calls. */
        AgentDiagnosticsResponse: {
            failed_tool_calls: components["schemas"]["FailedToolCallResponse"][];
            threads: components["schemas"]["AgentThreadStatResponse"][];
        };
        /** @description Agent history restored through the sessions API. */
        AgentHistoryResponse: {
            messages: components["schemas"]["AgentThreadMessageResponse"][];
            responses?: unknown[];
            session_id: string;
            thread?: components["schemas"]["AgentThreadResponse"] | null;
        };
        /**
         * @description Serializable mirror of [`AgentThreadStatus`].
         * @enum {string}
         */
        AgentStatusValue: "pending" | "running" | "interrupting" | "interrupted" | "completed" | "errored" | "shutdown";
        AgentStructuredOutputInput: {
            /** @enum {string} */
            type: "json_object";
        } | {
            description?: string | null;
            name?: string | null;
            schema: unknown;
            strict?: boolean | null;
            /** @enum {string} */
            type: "json_schema";
        };
        /** @description Persisted agent thread message. */
        AgentThreadMessageResponse: {
            content: string;
            created_at: string;
            id: string;
            role: string;
            thread_id: string;
            tool_call_id?: string | null;
            tool_calls?: components["schemas"]["ChatToolCall"][];
            /** Format: int32 */
            turn_index: number;
        };
        /** @description Persisted agent thread summary. */
        AgentThreadResponse: {
            completion_text?: string | null;
            config_json: string;
            created_at: string;
            /** Format: int32 */
            depth: number;
            id: string;
            parent_id?: string | null;
            role_name?: string | null;
            session_id: string;
            status: components["schemas"]["AgentStatusValue"];
            updated_at: string;
        };
        /**
         * @description One agent thread summary in the diagnostics snapshot (INFRA-08). No message
         *     content, config, or secret data is representable — the source whitelist type
         *     (`slab_utils::diagnostics::ThreadStat`) forbids them by construction.
         */
        AgentThreadStatResponse: {
            /** Format: int32 */
            depth: number;
            reason?: string | null;
            status: string;
            thread_id: string;
            /** Format: int32 */
            turn_index: number;
        };
        AgentToolChoiceInput: {
            /** @enum {string} */
            type: "auto";
        } | {
            /** @enum {string} */
            type: "none";
        } | {
            /** @enum {string} */
            type: "required";
        } | {
            name: string;
            /** @enum {string} */
            type: "tool";
        };
        AudioTranscriptionRequest: {
            decode?: components["schemas"]["TranscribeDecodeRequest"] | null;
            /**
             * @description Native whisper detection-only flag. When `true`, ggml whisper detects the
             *     language and may return without transcript segments.
             */
            detect_language?: boolean | null;
            /**
             * @description Optional language override passed to whisper inference. Use `"auto"` to
             *     let whisper detect the language and continue transcription.
             */
            language?: string | null;
            /** @description Optional catalog model identifier used for history attribution. */
            model_id?: string | null;
            /** @description The audio file path to transcribe. */
            path: string;
            /** @description Optional initial prompt passed to whisper inference. */
            prompt?: string | null;
            vad?: components["schemas"]["TranscribeVadRequest"] | null;
        };
        AudioTranscriptionRequestData: {
            decode?: components["schemas"]["TranscribeDecodeOptionsResponse"] | null;
            detect_language?: boolean | null;
            language?: string | null;
            model_id?: string | null;
            prompt?: string | null;
            source_path: string;
            vad?: components["schemas"]["TranscribeVadOptionsResponse"] | null;
        };
        AudioTranscriptionResultData: {
            segments: components["schemas"]["TimedTextSegmentResponse"][];
            text: string;
        };
        AudioTranscriptionTaskResponse: {
            backend_id: string;
            created_at: string;
            decode_json?: components["schemas"]["TranscribeDecodeOptionsResponse"] | null;
            detect_language?: boolean | null;
            error_msg?: string | null;
            language?: string | null;
            model_id?: string | null;
            progress?: components["schemas"]["TaskProgressResponse"] | null;
            prompt?: string | null;
            request_data: components["schemas"]["AudioTranscriptionRequestData"];
            result_data?: components["schemas"]["AudioTranscriptionResultData"] | null;
            segments?: components["schemas"]["TimedTextSegmentResponse"][] | null;
            source_path: string;
            status: components["schemas"]["TaskStatus"];
            task_id: string;
            task_type: string;
            transcript_text?: string | null;
            updated_at: string;
            vad_json?: components["schemas"]["TranscribeVadOptionsResponse"] | null;
        };
        /** @description Response for `GET /v1/models/available`. */
        AvailableModelsResponse: {
            files: string[];
            repo_id: string;
        };
        /** @description Response body for list backends endpoint. */
        BackendListResponse: {
            backends: components["schemas"]["BackendStatusResponse"][];
        };
        /** @description Response body for load / status endpoints. */
        BackendStatusResponse: {
            /** @description Backend identifier, e.g. `"ggml.llama"`. */
            backend: string;
            /** @description Human-readable status string. */
            status: string;
        };
        BackendTypeQuery: {
            /** @description One of `"ggml.llama"`, `"ggml.whisper"`, or `"ggml.diffusion"`. */
            backend_id: string;
        };
        /** @description A single choice in the completion response. */
        ChatChoice: {
            /** @description Why generation stopped (`"stop"`, `"length"`, ...). */
            finish_reason?: string | null;
            /**
             * Format: int32
             * @description Zero-based index of this choice.
             */
            index: number;
            /** @description The generated message. */
            message: components["schemas"]["ChatMessage"];
        };
        /** @description Request body for `POST /v1/chat/completions`. */
        ChatCompletionRequest: {
            /** @description When `true`, continue generating from the last assistant message instead of starting a new turn. */
            continue_generation?: boolean;
            /** @description Raw GBNF passed through to the local llama backend. */
            gbnf?: string | null;
            /** @description Optional chat session ID for stateful conversations. */
            id?: string | null;
            /** @description Legacy llama.cpp-compatible top-level JSON schema field. */
            json_schema?: unknown;
            /**
             * Format: int32
             * @description Maximum tokens to generate.
             */
            max_tokens?: number | null;
            /** @description Conversation history; the last user message is used as the prompt. */
            messages: components["schemas"]["ChatMessage"][];
            /**
             * Format: float
             * @description Min-p sampling threshold for local llama backends.
             */
            min_p?: number | null;
            /**
             * @description Unified model identifier from `/v1/models`.
             *     `GET /v1/chat/models` remains a compatibility wrapper that reuses the same ids.
             */
            model?: string;
            /**
             * Format: int32
             * @description Number of completions to generate.
             */
            n?: number | null;
            /**
             * Format: float
             * @description Presence penalty for local llama backends.
             */
            presence_penalty?: number | null;
            reasoning_effort?: components["schemas"]["ChatReasoningEffort"] | null;
            /**
             * Format: float
             * @description Repetition penalty for local llama backends.
             */
            repetition_penalty?: number | null;
            response_format?: components["schemas"]["ChatResponseFormat"] | null;
            stop?: components["schemas"]["StopSequences"] | null;
            /** @description When `true`, the response is streamed token-by-token using SSE. */
            stream?: boolean;
            stream_options?: components["schemas"]["ChatStreamOptions"] | null;
            /**
             * Format: float
             * @description Sampling temperature in [0, 2].
             */
            temperature?: number | null;
            thinking?: components["schemas"]["ChatThinkingConfig"] | null;
            /**
             * Format: int32
             * @description Top-k sampling limit for local llama backends.
             */
            top_k?: number | null;
            /**
             * Format: float
             * @description Nucleus sampling threshold in (0, 1].
             */
            top_p?: number | null;
            verbosity?: components["schemas"]["ChatVerbosity"] | null;
        };
        /** @description Response body for `POST /v1/chat/completions`. */
        ChatCompletionResponse: {
            /** @description Generated choices. */
            choices: components["schemas"]["ChatChoice"][];
            /**
             * Format: int64
             * @description Unix timestamp of when the response was created.
             */
            created: number;
            /** @description Unique identifier for this completion. */
            id: string;
            /** @description Model that produced the completion. */
            model: string;
            /** @description Always `"chat.completion"`. */
            object: string;
            /** @description Backend/system fingerprint for compatibility with OpenAI clients. */
            system_fingerprint: string;
            usage?: components["schemas"]["ChatCompletionUsage"] | null;
        };
        ChatCompletionUsage: {
            /** Format: int32 */
            completion_tokens: number;
            estimated?: boolean;
            /** Format: int32 */
            prompt_tokens: number;
            prompt_tokens_details: components["schemas"]["ChatPromptTokensDetails"];
            /** Format: int32 */
            total_tokens: number;
        };
        ChatContentPart: {
            text: string;
            /** @enum {string} */
            type: "text";
        } | {
            text: string;
            /** @enum {string} */
            type: "input_text";
        } | {
            text: string;
            /** @enum {string} */
            type: "output_text";
        } | {
            detail?: string | null;
            image_url?: string | null;
            mime_type?: string | null;
            /** @enum {string} */
            type: "image";
        } | {
            tool_call_id?: string | null;
            /** @enum {string} */
            type: "tool_result";
            value: unknown;
        } | {
            /** @enum {string} */
            type: "json";
            value: unknown;
        } | {
            text: string;
            /** @enum {string} */
            type: "refusal";
        };
        /** @description A single message in the conversation history. */
        ChatMessage: {
            content?: components["schemas"]["ChatMessageContent"] | null;
            /** @description Optional participant name for providers that support named turns. */
            name?: string | null;
            /** @description The role of the message author. */
            role: string;
            /** @description Tool call id for tool result messages. */
            tool_call_id?: string | null;
            /** @description Assistant-emitted tool calls. */
            tool_calls?: components["schemas"]["ChatToolCall"][];
        };
        ChatMessageContent: string | components["schemas"]["ChatContentPart"][];
        ChatModelCapabilities: {
            raw_gbnf: boolean;
            reasoning_controls: boolean;
            structured_output: boolean;
        };
        /** @description A selectable chat model option from the compatibility route `GET /v1/chat/models`. */
        ChatModelOption: {
            /** @description Backend id when `source = local`, e.g. `"ggml.llama"`. */
            backend_id?: string | null;
            /** @description Route-level feature flags for this model option. */
            capabilities: components["schemas"]["ChatModelCapabilities"];
            /** @description User-facing display label. */
            display_name: string;
            /** @description Whether model artifacts are already downloaded locally. */
            downloaded: boolean;
            /** @description Stable option id used in `POST /v1/chat/completions`. */
            id: string;
            /** @description Whether a model download task is running. */
            pending: boolean;
            /** @description Cloud provider id when `source = cloud`. */
            provider_id?: string | null;
            /** @description Cloud provider name when `source = cloud`. */
            provider_name?: string | null;
            /** @description Whether this option is local or cloud. */
            source: components["schemas"]["ChatModelSource"];
        };
        /**
         * @description Chat model source type.
         * @enum {string}
         */
        ChatModelSource: "local" | "cloud";
        ChatPromptTokensDetails: {
            /** Format: int32 */
            cached_tokens?: number;
        };
        /**
         * @description Reasoning effort hint for cloud chat providers that support thinking control.
         * @enum {string}
         */
        ChatReasoningEffort: "none" | "low" | "medium" | "high" | "minimal";
        ChatResponseFormat: {
            json_schema?: components["schemas"]["ChatResponseJsonSchema"] | null;
            schema?: unknown;
            type: components["schemas"]["ChatResponseFormatType"];
        };
        /** @enum {string} */
        ChatResponseFormatType: "text" | "json_object" | "json_schema";
        ChatResponseJsonSchema: {
            description?: string | null;
            name?: string | null;
            schema: unknown;
            strict?: boolean | null;
        };
        /** @description Streaming controls accepted by `POST /v1/chat/completions`. */
        ChatStreamOptions: {
            /** @description Whether the final chunk should include a usage payload. */
            include_usage?: boolean;
        };
        /** @description Thinking settings accepted by `POST /v1/chat/completions`. */
        ChatThinkingConfig: {
            reasoning_effort?: components["schemas"]["ChatReasoningEffort"] | null;
            /** @description Whether server-side reasoning should be enabled for this request. */
            type: components["schemas"]["ChatThinkingType"];
            verbosity?: components["schemas"]["ChatVerbosity"] | null;
        };
        /**
         * @description High-level thinking toggle used by chat clients.
         * @enum {string}
         */
        ChatThinkingType: "enabled" | "disabled";
        ChatToolCall: {
            function: components["schemas"]["ChatToolFunction"];
            id?: string | null;
            type?: string;
        };
        ChatToolFunction: {
            arguments?: string;
            name: string;
        };
        /**
         * @description Verbosity hint for cloud chat providers that support thinking control.
         * @enum {string}
         */
        ChatVerbosity: "low" | "medium" | "high";
        /** @description Request body for `POST /v1/setup/complete`. */
        CompleteSetupRequest: {
            /** @description Pass `true` to mark setup as done, `false` to reset it. */
            initialized?: boolean;
        };
        /** @description A single choice in the text completion response. */
        CompletionChoice: {
            /** @description Why generation stopped (`"stop"`, `"length"`, ...). */
            finish_reason?: string | null;
            /**
             * Format: int32
             * @description Zero-based index of this choice.
             */
            index: number;
            /** @description Generated text for this choice. */
            text: string;
        };
        /** @description Request body for `POST /v1/completions`. */
        CompletionRequest: {
            /** @description Raw GBNF passed through to the local llama backend. */
            gbnf?: string | null;
            /** @description Legacy llama.cpp-compatible top-level JSON schema field. */
            json_schema?: unknown;
            /**
             * Format: int32
             * @description Maximum tokens to generate.
             */
            max_tokens?: number | null;
            /**
             * Format: float
             * @description Min-p sampling threshold for local llama backends.
             */
            min_p?: number | null;
            /**
             * @description Unified model identifier from `/v1/models`.
             *     When omitted, the first available chat-compatible model is used.
             */
            model?: string;
            /**
             * Format: int32
             * @description Number of completions to generate.
             */
            n?: number | null;
            /**
             * Format: float
             * @description Presence penalty for local llama backends.
             */
            presence_penalty?: number | null;
            /** @description Raw prompt for completion-style generation. */
            prompt: string;
            /**
             * Format: float
             * @description Repetition penalty for local llama backends.
             */
            repetition_penalty?: number | null;
            response_format?: components["schemas"]["ChatResponseFormat"] | null;
            stop?: components["schemas"]["StopSequences"] | null;
            /** @description Stream the result using SSE. */
            stream?: boolean;
            /**
             * Format: float
             * @description Sampling temperature in [0, 2].
             */
            temperature?: number | null;
            /**
             * Format: int32
             * @description Top-k sampling limit for local llama backends.
             */
            top_k?: number | null;
            /**
             * Format: float
             * @description Nucleus sampling threshold in (0, 1].
             */
            top_p?: number | null;
        };
        /** @description Response body for `POST /v1/completions`. */
        CompletionResponse: {
            /** @description Generated choices. */
            choices: components["schemas"]["CompletionChoice"][];
            /**
             * Format: int64
             * @description Unix timestamp of when the response was created.
             */
            created: number;
            /** @description Unique identifier for this completion. */
            id: string;
            /** @description Model that produced the completion. */
            model: string;
            /** @description Always `"text_completion"`. */
            object: string;
            /** @description Backend/system fingerprint for compatibility with OpenAI clients. */
            system_fingerprint: string;
            usage?: components["schemas"]["ChatCompletionUsage"] | null;
        };
        /** @description Availability information for a single environment component. */
        ComponentStatusResponse: {
            installed: boolean;
            name: string;
            version?: string | null;
        };
        ConvertRequest: {
            /** @description Desired output format (e.g. `"mp3"`, `"wav"`, `"mp4"`). */
            output_format: string;
            /** @description Optional output path; defaults to source path with new extension. */
            output_path?: string | null;
            /** @description Absolute path to the source file. */
            source_path: string;
        };
        /** @description Request body for `POST /v1/models`. */
        CreateModelRequest: {
            /** @description Runtime backend identifier for local models, e.g. `"ggml.llama"`. */
            backend_id?: string | null;
            capabilities?: components["schemas"]["ModelCapability"][] | null;
            display_name: string;
            /** @description Whether this model is backed by the local runtime or a cloud provider. */
            kind: components["schemas"]["ModelKind"];
            runtime_presets?: components["schemas"]["RuntimePresetsRequest"] | null;
            spec?: components["schemas"]["ModelSpecRequest"] | null;
            /**
             * @description Initial status. If omitted, defaults to `"ready"` for cloud models and
             *     `"not_downloaded"` for local models.
             */
            status?: string | null;
        };
        /** @description Request body for `POST /v1/sessions`. */
        CreateSessionRequest: {
            name?: string | null;
        };
        /** @description Response for `DELETE /v1/models/{id}`. */
        DeleteModelResponse: {
            id: string;
            status: string;
        };
        DeletePluginResponse: {
            deleted: boolean;
            id: string;
        };
        /** @description Response for `DELETE /v1/sessions/{id}`. */
        DeleteSessionResponse: {
            deleted: boolean;
        };
        /** @description Request body for `POST /v1/models/download`. */
        DownloadModelRequest: {
            /** @description Model ID from `/v1/models`. */
            model_id: string;
        };
        /** @description One failed tool call in the diagnostics snapshot (tool name + error only). */
        FailedToolCallResponse: {
            error: string;
            tool_name: string;
        };
        /** @description Per-GPU snapshot from `all-smi`. */
        GpuDeviceStatus: {
            /** @description Device class from all-smi, e.g. GPU / NPU. */
            device_type: string;
            /**
             * Format: int32
             * @description Stable GPU index in current snapshot.
             */
            id: number;
            /**
             * Format: double
             * @description Derived VRAM usage percentage (0-100).
             */
            memory_usage_percent: number;
            /** @description Human-readable GPU model name. */
            name: string;
            /**
             * Format: double
             * @description Current power draw in watts.
             */
            power_draw_watts: number;
            /**
             * Format: int32
             * @description Reported temperature in Celsius.
             */
            temperature_celsius: number;
            /**
             * Format: int64
             * @description Total VRAM bytes.
             */
            total_memory_bytes: number;
            /**
             * Format: int64
             * @description Current used VRAM bytes.
             */
            used_memory_bytes: number;
            /**
             * Format: double
             * @description Core utilization in percentage (0-100).
             */
            utilization_percent: number;
        };
        /** @description Per-device ledger: last-synced gauge + resident model entries. */
        GpuLedgerDeviceResponse: {
            gauge?: components["schemas"]["GpuLedgerGaugeResponse"] | null;
            resident: components["schemas"]["GpuLedgerEntryResponse"][];
            uuid: string;
        };
        /**
         * @description One resident model's ledger entry (diagnostics). The ledger is
         *     attribution — probe-measured free bytes remain the decision input.
         */
        GpuLedgerEntryResponse: {
            /** @description Backend canonical id, e.g. "ggml.llama". */
            backend: string;
            /**
             * Format: int64
             * @description Measured free-VRAM delta across the load (probe before vs after).
             */
            measured_delta_bytes?: number | null;
            /**
             * Format: int64
             * @description Projector file size in bytes (best-effort stat).
             */
            mmproj_bytes?: number | null;
            /** @description Whether a multimodal projector is resident alongside the model. */
            mmproj_resident: boolean;
            /** @description Model id when the load was dispatched for a catalog model. */
            model_id?: string | null;
            /** @description Model weights file path as loaded. */
            model_path: string;
            num_workers: number;
            /** @description RFC3339 timestamp of the recorded load. */
            recorded_at: string;
            /**
             * Format: int32
             * @description Engine-resolved `n_ctx` (what `auto` sized to), when reported.
             */
            resolved_context_length?: number | null;
            /**
             * Format: int64
             * @description Weights file size in bytes (best-effort stat).
             */
            weights_bytes?: number | null;
        };
        /**
         * @description Probe gauge folded into a ledger row. `free = total − used` (all-smi
         *     reports no free; the scheduler derives it).
         */
        GpuLedgerGaugeResponse: {
            /** Format: int64 */
            free_bytes: number;
            /** Format: int64 */
            total_bytes: number;
            /** Format: int64 */
            used_bytes: number;
        };
        /**
         * @description Resident-model memory ledger exposed at `/v1/system/gpu/ledger`
         *     (diagnostics-only; the `/v1/system/gpu` response shape stays frozen).
         */
        GpuLedgerResponse: {
            devices: components["schemas"]["GpuLedgerDeviceResponse"][];
        };
        /** @description Aggregated GPU monitor payload for the status bar. */
        GpuStatusResponse: {
            /** @description Whether GPU telemetry is available for this host. */
            available: boolean;
            /** @description Telemetry backend identifier. */
            backend: string;
            /** @description Current GPU list snapshot. */
            devices: components["schemas"]["GpuDeviceStatus"][];
            /** @description Optional reason when telemetry is unavailable. */
            error?: string | null;
            /** @description RFC3339 timestamp generated by server. */
            updated_at: string;
        };
        HealthResponse: {
            status: string;
            version: string;
        };
        I18nMessageRef: {
            key: components["schemas"]["ServerI18nKey"];
            params?: {
                [key: string]: unknown;
            };
        };
        I18nPayload: {
            [key: string]: components["schemas"]["I18nMessageRef"];
        };
        /** @description Request body for `POST /v1/images/generations`. */
        ImageGenerationRequest: {
            /**
             * Format: float
             * @description Classifier-Free Guidance scale (default `7.0`).
             */
            cfg_scale?: number | null;
            /**
             * Format: int32
             * @description CLIP skip layers (default `0` = auto).
             */
            clip_skip?: number | null;
            /**
             * Format: float
             * @description DDIM eta (default `0.0`).
             */
            eta?: number | null;
            /**
             * Format: float
             * @description Distilled guidance (Flux/SD3 models, default `3.5`).
             */
            guidance?: number | null;
            /**
             * Format: int32
             * @description Output image height in pixels (default `512`).
             */
            height?: number;
            /**
             * @description Init image as a base64-encoded data URI (`data:image/png;base64,...`).
             *     Required when `mode` is `img2img`.
             */
            init_image?: string | null;
            /** @description Generation mode (default `txt2img`). */
            mode?: components["schemas"]["ImageMode"];
            /** @description The model identifier to use. */
            model: string;
            /** @description Optional catalog model identifier used for history attribution. */
            model_id?: string | null;
            /**
             * Format: int32
             * @description Number of images to generate (default `1`).
             */
            n?: number;
            /** @description Negative text prompt (things to avoid in the generated image). */
            negative_prompt?: string | null;
            /** @description Text description of the desired image. */
            prompt: string;
            /** @description Sampling method (`"euler"`, `"euler_a"`, `"lcm"`, etc., `"auto"`). */
            sample_method?: string | null;
            /** @description Sigma schedule (`"discrete"`, `"karras"`, etc., `"auto"`). */
            scheduler?: string | null;
            /**
             * Format: int64
             * @description RNG seed (`-1` = random, default `42`).
             */
            seed?: number | null;
            /**
             * Format: int32
             * @description Number of denoising steps (default `20`).
             */
            steps?: number | null;
            /**
             * Format: float
             * @description Init-image influence strength for img2img (0–1, default `0.75`).
             */
            strength?: number | null;
            /**
             * Format: int32
             * @description Output image width in pixels (default `512`).
             */
            width?: number;
        };
        ImageGenerationRequestData: {
            /** Format: float */
            cfg_scale?: number | null;
            /** Format: int32 */
            clip_skip?: number | null;
            /** Format: float */
            eta?: number | null;
            /** Format: float */
            guidance?: number | null;
            /** Format: int32 */
            height: number;
            mode: string;
            model: string;
            model_id?: string | null;
            /** Format: int32 */
            n: number;
            negative_prompt?: string | null;
            prompt: string;
            reference_image_path?: string | null;
            sample_method?: string | null;
            scheduler?: string | null;
            /** Format: int64 */
            seed?: number | null;
            /** Format: int32 */
            steps?: number | null;
            /** Format: float */
            strength?: number | null;
            /** Format: int32 */
            width: number;
        };
        ImageGenerationResultData: {
            artifact_paths: string[];
            primary_image_path?: string | null;
        };
        ImageGenerationTaskResponse: {
            backend_id: string;
            created_at: string;
            error_msg?: string | null;
            /** Format: int32 */
            height: number;
            image_urls: string[];
            mode: string;
            model_id?: string | null;
            model_path: string;
            negative_prompt?: string | null;
            primary_image_url?: string | null;
            progress?: components["schemas"]["TaskProgressResponse"] | null;
            prompt: string;
            reference_image_url?: string | null;
            request_data: components["schemas"]["ImageGenerationRequestData"];
            /** Format: int32 */
            requested_count: number;
            result_data?: components["schemas"]["ImageGenerationResultData"] | null;
            status: components["schemas"]["TaskStatus"];
            task_id: string;
            task_type: string;
            updated_at: string;
            /** Format: int32 */
            width: number;
        };
        /**
         * @description Generation mode.
         * @enum {string}
         */
        ImageMode: "txt2img" | "img2img";
        ImportModelPackMultipartRequest: {
            /** Format: binary */
            file: Blob;
        };
        ImportPluginPackMultipartRequest: {
            /** Format: binary */
            file: Blob;
        };
        InstallPluginRequest: {
            packageSha256?: string | null;
            packageUrl?: string | null;
            pluginId: string;
            sourceId?: string | null;
            version?: string | null;
        };
        /** @description Query parameters for listing files in a HuggingFace repo. */
        ListAvailableQuery: {
            repo_id: string;
        };
        /** @description Query parameters for `GET /v1/models`. */
        ListModelsQuery: {
            capability?: components["schemas"]["ModelCapability"] | null;
        };
        /** @description Request body for `POST /v1/models/load`. */
        LoadModelRequest: {
            /** @description Legacy backend identifier, e.g. `"ggml.llama"`. */
            backend_id?: string | null;
            /** @description Catalog model id from `/v1/models`. Preferred for local lifecycle operations. */
            model_id?: string | null;
            /** @description Legacy path to the model weights file. */
            model_path?: string | null;
            /**
             * Format: int32
             * @description Optional worker override.
             */
            num_workers?: number | null;
        };
        /**
         * @description Agent memory pipeline diagnostics exposed at
         *     `/v1/system/diagnostics/memories` (read-only; metadata only, no memory
         *     content).
         */
        MemoryDiagnosticsResponse: {
            /** @description Phase1 output counts grouped by project and status. */
            phase1: components["schemas"]["MemoryPhase1StatusCountResponse"][];
            /** @description Per-project phase2 locks (watermarks + lease state). */
            phase2_locks: components["schemas"]["MemoryPhase2LockResponse"][];
            /** @description Most recent phase2 consolidation runs, newest first. */
            recent_runs: components["schemas"]["MemoryPhase2RunResponse"][];
        };
        /**
         * @description Agent-memory phase1 output count for one (project, status) pair — the
         *     backlog and failure surface per project memory store.
         */
        MemoryPhase1StatusCountResponse: {
            /**
             * Format: int64
             * @description Row count for this (project, status) pair.
             */
            count: number;
            /** @description Sanitized project key (empty string rows predate project sharding). */
            project_key: string;
            /**
             * @description Phase1 output status: pending / running / succeeded /
             *     succeeded_no_output / failed.
             */
            status: string;
        };
        /** @description One per-project phase2 consolidation lock: watermarks plus lease state. */
        MemoryPhase2LockResponse: {
            /** @description `MAX(source_updated_at)` snapshot when the current claim was made. */
            claimed_watermark?: string | null;
            /** @description Watermark of the last completed consolidation for the project. */
            completed_watermark?: string | null;
            /** @description Lock key — the sanitized project key. */
            job_key: string;
            /** @description Current lease owner, while a consolidation holds the lock. */
            lease_owner?: string | null;
            /** @description Lease expiry (RFC3339), while held. */
            lease_until?: string | null;
            /** @description Lock status (idle / running). */
            status: string;
            /** @description Last lock update (RFC3339). */
            updated_at: string;
        };
        /** @description One recent phase2 consolidation run. */
        MemoryPhase2RunResponse: {
            /** @description Watermark claimed at run start. */
            claimed_watermark?: string | null;
            /** @description Run completion (RFC3339), once terminal. */
            completed_at?: string | null;
            /** @description Watermark completed by the run (absent while running or on failure). */
            completed_watermark?: string | null;
            /** @description Failure reason (truncated), for failed runs. */
            error?: string | null;
            /** @description Run id. */
            id: string;
            /** @description Sanitized project key the run consolidated. */
            project_key: string;
            /** @description Run start (RFC3339). */
            started_at: string;
            /** @description Run status (running / succeeded / failed). */
            status: string;
        };
        /** @description A single message in the initial conversation. */
        MessageInput: {
            content: string;
            name?: string | null;
            role: string;
            tool_call_id?: string | null;
            tool_calls?: components["schemas"]["ChatToolCall"][];
        };
        /** @description Response for a single session message. */
        MessageResponse: {
            content: string;
            created_at: string;
            id: string;
            role: string;
            session_id: string;
        };
        /** @enum {string} */
        ModelCapability: "text_generation" | "audio_transcription" | "image_generation" | "image_embedding" | "chat_generation" | "audio_vad" | "video_generation";
        ModelConfigDocumentResponse: {
            model_summary: components["schemas"]["UnifiedModelResponse"];
            resolved_inference_spec: unknown;
            resolved_load_spec: unknown;
            sections: components["schemas"]["ModelConfigSectionResponse"][];
            selection: components["schemas"]["ModelConfigSelectionResponse"];
            source_summary: components["schemas"]["ModelConfigSourceSummaryResponse"];
            warnings: string[];
        };
        ModelConfigFieldResponse: {
            description_md?: string | null;
            editable: boolean;
            effective_value: unknown;
            i18n?: components["schemas"]["I18nPayload"] | null;
            json_schema?: unknown;
            label: string;
            locked: boolean;
            origin: components["schemas"]["ModelConfigOriginResponse"];
            path: string;
            scope: components["schemas"]["ModelConfigFieldScopeResponse"];
            value_type: components["schemas"]["ModelConfigValueTypeResponse"];
        };
        /** @enum {string} */
        ModelConfigFieldScopeResponse: "summary" | "source" | "load" | "inference" | "advanced";
        /** @enum {string} */
        ModelConfigOriginResponse: "pack_manifest" | "selected_preset" | "selected_variant" | "selected_backend_config" | "pmid_fallback" | "derived";
        ModelConfigPresetOptionResponse: {
            description?: string | null;
            id: string;
            is_default: boolean;
            label: string;
            variant_id?: string | null;
        };
        ModelConfigSectionResponse: {
            description_md?: string | null;
            fields: components["schemas"]["ModelConfigFieldResponse"][];
            i18n?: components["schemas"]["I18nPayload"] | null;
            id: string;
            label: string;
        };
        ModelConfigSelectionResponse: {
            default_preset_id?: string | null;
            default_variant_id?: string | null;
            effective_preset_id?: string | null;
            effective_variant_id?: string | null;
            presets: components["schemas"]["ModelConfigPresetOptionResponse"][];
            selected_preset_id?: string | null;
            selected_variant_id?: string | null;
            variants: components["schemas"]["ModelConfigVariantOptionResponse"][];
        };
        ModelConfigSourceArtifactResponse: {
            id: string;
            label: string;
            value: string;
        };
        ModelConfigSourceSummaryResponse: {
            artifacts: components["schemas"]["ModelConfigSourceArtifactResponse"][];
            filename?: string | null;
            local_path?: string | null;
            repo_id?: string | null;
            source_kind: string;
        };
        /** @enum {string} */
        ModelConfigValueTypeResponse: "string" | "integer" | "number" | "boolean" | "path" | "json";
        ModelConfigVariantOptionResponse: {
            description?: string | null;
            filename?: string | null;
            id: string;
            is_default: boolean;
            label: string;
            local_path?: string | null;
            repo_id?: string | null;
        };
        /** @enum {string} */
        ModelKind: "local" | "cloud";
        /** @description Runtime lifecycle state for a local catalog model. */
        ModelRuntimeStateResponse: {
            /** @description Whether this catalog model is currently serving an inference request. */
            active: boolean;
            /**
             * Format: int64
             * @description Number of active inference references on the backend.
             */
            active_refs: number;
            /** @description Runtime backend identifier for local models, e.g. `"ggml.llama"`. */
            backend_id: string;
            /** @description Whether this catalog model is currently resident in its runtime backend. */
            loaded: boolean;
        };
        /** @description Provider-specific model configuration (request). */
        ModelSpecRequest: {
            /**
             * Format: int32
             * @description Maximum context window size in tokens.
             */
            context_window?: number | null;
            /** @description Filename within the HF repo. */
            filename?: string | null;
            /** @description Optional explicit local hub provider override (`hf_hub`, `models_cat`, `huggingface_hub_rust`). */
            hub_provider?: string | null;
            /** @description Absolute path to the downloaded model file (populated after download). */
            local_path?: string | null;
            pricing?: components["schemas"]["PricingRequest"] | null;
            /**
             * @description Cloud provider id from the settings document `providers.registry` list
             *     (e.g. `"openai-main"`).
             */
            provider_id?: string | null;
            /** @description Remote model identifier for cloud providers (e.g. `"gpt-4o"`). */
            remote_model_id?: string | null;
            /** @description HuggingFace repo ID for local models. */
            repo_id?: string | null;
        };
        /** @description Provider-specific model configuration (response). */
        ModelSpecResponse: {
            /** Format: int32 */
            context_window?: number | null;
            filename?: string | null;
            hub_provider?: string | null;
            local_path?: string | null;
            pricing?: components["schemas"]["PricingResponse"] | null;
            provider_id?: string | null;
            remote_model_id?: string | null;
            repo_id?: string | null;
        };
        /** @description Response body for load / status endpoints. */
        ModelStatusResponse: {
            /** @description Backend identifier. */
            backend: string;
            /**
             * Format: int32
             * @description Effective runtime context window length in tokens.
             */
            context_length?: number | null;
            /** @description Human-readable status string. */
            status: string;
            /**
             * Format: int32
             * @description Training context window length reported by the loaded model.
             */
            training_context_length?: number | null;
        };
        /**
         * @description `POST /v1/agents/responses` body as sent by the official `openai` SDK
         *     (`ResponseCreateParamsBase`). Slab translates `input` + a subset of config;
         *     unknown fields are ignored (no `deny_unknown_fields`) so future SDK fields
         *     don't break the server. `input` is held as a `serde_json::Value` (a string
         *     or an array of input items) so the type is `ToSchema`-derivable.
         */
        OpenAICreateRequest: {
            input?: unknown;
            instructions?: string | null;
            /** Format: int32 */
            max_output_tokens?: number | null;
            model?: string | null;
            previous_response_id?: string | null;
            reasoning?: components["schemas"]["OpenAIReasoningInput"] | null;
            stream?: boolean | null;
            /** Format: float */
            temperature?: number | null;
            text?: components["schemas"]["OpenAITextInput"] | null;
            tool_choice?: unknown;
            /**
             * @description OpenAI Responses `tools` array (function tool definitions). Held as a
             *     `serde_json::Value` — like `input`/`tool_choice` — so the struct stays
             *     `ToSchema`-derivable while accepting the canonical Responses shape
             *     (`[{"type":"function","name":...,"parameters":...}]`). Use
             *     [`OpenAICreateRequest::function_tools`] to extract the function tools.
             */
            tools?: unknown;
            /** Format: float */
            top_p?: number | null;
        };
        OpenAIReasoningInput: {
            effort?: string | null;
        };
        OpenAITextInput: {
            format?: unknown;
        };
        OpenAiError: {
            code?: string | null;
            i18n?: components["schemas"]["I18nPayload"] | null;
            message: string;
            param?: string | null;
            type: string;
        };
        OpenAiErrorResponse: {
            error: components["schemas"]["OpenAiError"];
        };
        OperationAcceptedResponse: {
            operation_id: string;
        };
        PluginAgentCapabilityContribution: {
            description?: string | null;
            descriptionKey?: string | null;
            effects?: string[];
            exposeAsMcpTool?: boolean;
            id: string;
            inputSchema?: string | null;
            kind: components["schemas"]["PluginCapabilityKind"];
            outputSchema?: string | null;
            transport: components["schemas"]["PluginCapabilityTransport"];
        };
        PluginAgentHookContribution: {
            description?: string | null;
            descriptionKey?: string | null;
            events: components["schemas"]["PluginAgentHookLifecycleEvent"][];
            id: string;
            transport: components["schemas"]["PluginAgentHookTransport"];
        };
        /** @enum {string} */
        PluginAgentHookLifecycleEvent: "on_agent_start" | "on_llm_start" | "on_llm_end" | "on_tool_start" | "on_tool_end" | "on_agent_end";
        /** @enum {string} */
        PluginAgentHookRuntime: "javascript" | "python";
        PluginAgentHookTransport: {
            function: string;
            runtime: components["schemas"]["PluginAgentHookRuntime"];
        };
        PluginApiRequest: {
            body?: string | null;
            headers?: {
                [key: string]: string;
            };
            method: string;
            path: string;
            /** Format: int64 */
            timeoutMs?: number | null;
        };
        PluginApiResponse: {
            body: string;
            headers: {
                [key: string]: string;
            };
            /** Format: int32 */
            status: number;
        };
        /** @enum {string} */
        PluginCapabilityKind: "tool" | "workflow";
        PluginCapabilityTransport: {
            function: string;
            type: components["schemas"]["PluginCapabilityTransportType"];
        };
        /** @enum {string} */
        PluginCapabilityTransportType: "pluginCall";
        PluginCommandContribution: {
            action?: string | null;
            id: string;
            label?: string | null;
            labelKey?: string | null;
            route?: string | null;
        };
        PluginCompatibilityManifest: {
            pluginApi?: string | null;
            slab?: string | null;
        };
        PluginContributesManifest: {
            agentCapabilities?: components["schemas"]["PluginAgentCapabilityContribution"][];
            agentHooks?: components["schemas"]["PluginAgentHookContribution"][];
            commands?: components["schemas"]["PluginCommandContribution"][];
            languageServers?: components["schemas"]["PluginLanguageServerContribution"][];
            routes?: components["schemas"]["PluginRouteContribution"][];
            settings?: components["schemas"]["PluginSettingsContribution"][];
            sidebar?: components["schemas"]["PluginSidebarContribution"][];
        };
        PluginFilePermissions: {
            read?: string[];
            write?: string[];
        };
        PluginLanguageServerContribution: {
            id: string;
            languages: string[];
            transport: components["schemas"]["PluginLanguageServerTransport"];
        };
        PluginLanguageServerTransport: {
            args?: string[];
            command: string;
            env?: {
                [key: string]: string;
            };
            /** @enum {string} */
            type: "stdio";
        } | {
            /** @enum {string} */
            type: "webSocket";
            url: string;
        } | {
            args?: string[];
            /**
             * @description Executable name to invoke.  Defaults to the value of `package` when
             *     omitted.  Resolved against the plugin's `node_modules/.bin/` first.
             */
            command?: string | null;
            env?: {
                [key: string]: string;
            };
            /**
             * @description npm package name used to identify this language server (e.g.
             *     `"typescript-language-server"`).  The package must be present in the
             *     plugin's install directory under `node_modules/`.
             */
            package: string;
            /** @enum {string} */
            type: "nodePackage";
        };
        PluginNetworkManifest: {
            allowHosts?: string[];
            mode: components["schemas"]["PluginNetworkMode"];
        };
        /** @enum {string} */
        PluginNetworkMode: "blocked" | "allowlist";
        PluginPath: {
            id: string;
        };
        PluginPermissionsManifest: {
            agent?: string[];
            files?: components["schemas"]["PluginFilePermissions"];
            lsp?: string[];
            network?: components["schemas"]["PluginNetworkManifest"];
            slabApi?: string[];
            ui?: string[];
        };
        PluginResponse: {
            allowHosts: string[];
            availableVersion?: string | null;
            compatibility?: components["schemas"]["PluginCompatibilityManifest"] | null;
            contributions?: components["schemas"]["PluginContributesManifest"] | null;
            enabled: boolean;
            error?: string | null;
            hasWasm: boolean;
            id: string;
            installRoot?: string | null;
            installedAt?: string | null;
            installedVersion?: string | null;
            lastError?: string | null;
            lastSeenAt?: string | null;
            lastStartedAt?: string | null;
            lastStoppedAt?: string | null;
            manifestHash?: string | null;
            /** Format: int32 */
            manifestVersion: number;
            name: string;
            networkMode: string;
            permissions?: components["schemas"]["PluginPermissionsManifest"] | null;
            removable: boolean;
            runtimeStatus: string;
            sourceKind: string;
            sourceRef?: string | null;
            uiEntry?: string | null;
            uiUrl?: string | null;
            updateAvailable: boolean;
            updatedAt?: string | null;
            valid: boolean;
            version: string;
        };
        PluginRouteContribution: {
            entry?: string | null;
            id: string;
            path: string;
            title?: string | null;
            titleKey?: string | null;
        };
        PluginSettingsContribution: {
            id: string;
            schema: string;
            title?: string | null;
            titleKey?: string | null;
        };
        PluginSidebarContribution: {
            command?: string | null;
            icon?: string | null;
            id: string;
            label?: string | null;
            labelKey?: string | null;
            route?: string | null;
        };
        /** @description Pricing info for cost tracking. */
        PricingRequest: {
            /**
             * Format: double
             * @description Cost per 1K input tokens in USD.
             */
            input: number;
            /**
             * Format: double
             * @description Cost per 1K output tokens in USD.
             */
            output: number;
        };
        /** @description Pricing info in API responses. */
        PricingResponse: {
            /** Format: double */
            input: number;
            /** Format: double */
            output: number;
        };
        /** @description Request body for `POST /v1/models/quantize`. */
        QuantizeModelRequest: {
            /** @description Allow re-quantizing already-quantized tensors. */
            allow_requantize?: boolean | null;
            /** @description Do not write a file — only report what would happen. */
            dry_run?: boolean | null;
            /**
             * Format: int32
             * @description Target quantization format as a raw `llama_ftype` int (e.g. 15 = Q4_K_M, 36 = TQ1_0).
             */
            ftype: number;
            /** @description Path to the source GGUF model file. */
            input_path: string;
            /** @description Keep the model split layout. */
            keep_split?: boolean | null;
            /**
             * Format: int32
             * @description Number of threads (0 = let llama.cpp decide).
             */
            nthread?: number | null;
            /** @description Only copy tensors instead of quantizing. */
            only_copy?: boolean | null;
            /** @description Path to write the quantized GGUF model to. */
            output_path: string;
            /** @description Disable mix-and-match of quantization types when not specified. */
            pure?: boolean | null;
            /** @description Quantize the `output` tensor (default true). */
            quantize_output_tensor?: boolean | null;
        };
        RecentWorkspaceResponse: {
            /** Format: int64 */
            lastOpenedAt: number;
            name: string;
            rootPath: string;
        };
        RenderSubtitleRequest: {
            entries: components["schemas"]["SubtitleEntryRequest"][];
            format: components["schemas"]["SubtitleFormatRequest"];
            /** @description Optional absolute output path. Defaults to `<source_stem>.<variant>.srt`. */
            output_path?: string | null;
            /** @description Whether an existing output file should be overwritten. Defaults to true. */
            overwrite?: boolean;
            /** @description Absolute path to the source video/audio file used for default output naming. */
            source_path: string;
            variant: components["schemas"]["SubtitleVariantRequest"];
        };
        RenderSubtitleResponse: {
            entry_count: number;
            format: string;
            output_path: string;
        };
        /** @description One raw rollout line, item JSON passed through verbatim. */
        RolloutLineEntry: {
            /** @description 0-based position of the line in the file. */
            index: number;
            item: Record<string, never>;
            /**
             * @description The `rolloutType` discriminant (`sessionMeta` / `turnItem` / `eventMsg`
             *     / `compacted` / `turnContext`).
             */
            rollout_type: string;
            timestamp: string;
        };
        RolloutLinesResponse: {
            limit: number;
            lines: components["schemas"]["RolloutLineEntry"][];
            offset: number;
            total: number;
            /** @description Whether more lines exist past the returned window. */
            truncated: boolean;
        };
        /** @description One rollout session (thread) discovered on disk. */
        RolloutSessionEntry: {
            file_name: string;
            /** @description Whether the rollout links to a trace bundle (`SessionMeta.trace_path`). */
            has_trace: boolean;
            role_name?: string | null;
            session_id: string;
            /** Format: int64 */
            size_bytes: number;
            started_at: string;
            thread_id: string;
        };
        /**
         * @description The rollout timeline projected into the harness `Thread` wire type (same
         *     projection `thread/resume` restores history with) plus every turn's final
         *     `TurnState` input messages — the exact prompt the model was sent.
         */
        RolloutTimelineResponse: {
            thread: Record<string, never>;
            /**
             * @description Per turn (indexed): the persisted `TurnState.input_messages`, or `null`
             *     when the turn has no state record.
             */
            turn_prompts: unknown[];
        };
        RolloutTraceResponse: {
            /**
             * @description The reducer's reconstruction of the conversation the model actually
             *     saw (L3 semantic replay). Empty on a reduction failure.
             */
            conversation: unknown[];
            /** @description Raw `trace.jsonl` events (paged, JSON passed through verbatim). */
            events: unknown[];
            manifest: Record<string, never>;
            total_events: number;
        };
        /** @description Default runtime parameters (request). */
        RuntimePresetsRequest: {
            /**
             * Format: int32
             * @description Maximum tokens to generate by default.
             */
            max_tokens?: number | null;
            /**
             * Format: float
             * @description Min-p sampling threshold.
             */
            min_p?: number | null;
            /**
             * Format: float
             * @description Presence penalty.
             */
            presence_penalty?: number | null;
            /**
             * Format: float
             * @description Repetition penalty.
             */
            repetition_penalty?: number | null;
            /**
             * Format: float
             * @description Sampling temperature.
             */
            temperature?: number | null;
            /**
             * Format: int32
             * @description Default thinking-token budget enforced on the local `<think>` segment
             *     when `reasoning_effort` is set; overridden per-effort by pack-provided
             *     `efforts.*.thinking_budget`. Unset = built-in effort table.
             */
            thinking_budget?: number | null;
            /**
             * Format: int32
             * @description Top-k sampling limit.
             */
            top_k?: number | null;
            /**
             * Format: float
             * @description Top-p nucleus sampling probability.
             */
            top_p?: number | null;
        };
        /** @description Default runtime parameters (response). */
        RuntimePresetsResponse: {
            /** Format: int32 */
            max_tokens?: number | null;
            /** Format: float */
            min_p?: number | null;
            /** Format: float */
            presence_penalty?: number | null;
            /** Format: float */
            repetition_penalty?: number | null;
            /** Format: float */
            temperature?: number | null;
            /** Format: int32 */
            thinking_budget?: number | null;
            /** Format: int32 */
            top_k?: number | null;
            /** Format: float */
            top_p?: number | null;
        };
        /** @enum {string} */
        ServerI18nKey: "server.errors.notFound" | "server.errors.badRequest" | "server.errors.forbidden" | "server.errors.conflict" | "server.errors.backendNotReady" | "server.errors.runtimeBusy" | "server.errors.runtimeUnavailable" | "server.errors.runtimeUnsupportedOperation" | "server.errors.runtimeDriverNotRegistered" | "server.errors.runtimeError" | "server.errors.databaseError" | "server.errors.internalError" | "server.errors.notImplemented" | "server.errors.tooManyRequests" | "server.errors.requestValidationFailed" | "server.agent.errors.invalidMessage" | "server.tasks.setup.selectingRuntimePayload" | "server.tasks.setup.usingInstalledRuntimePayload" | "server.tasks.setup.expandingRuntimePayload" | "server.tasks.setup.installingRuntimeLibraries" | "server.tasks.setup.checkingFfmpeg" | "server.tasks.setup.restartingRuntimeWorkers" | "server.tasks.setup.usingCachedPayload" | "server.tasks.setup.downloadingPayload" | "server.tasks.setup.downloadedPayload" | "server.tasks.setup.failedBeforeFinish" | "server.tasks.ffmpeg.audioExtraction" | "server.tasks.ffmpeg.starting" | "server.tasks.ffmpeg.completed" | "server.tasks.ffmpeg.unsupportedOutputFormat" | "server.tasks.ffmpeg.conversionFailed" | "server.tasks.ffmpeg.workerFailed" | "server.tasks.ffmpeg.remuxCompleted" | "server.tasks.ffmpeg.remuxFailed" | "server.tasks.ffmpeg.runtimeInitFailed" | "server.settings.sections.general.title" | "server.settings.sections.general.description" | "server.settings.sections.database.title" | "server.settings.sections.database.description" | "server.settings.sections.logging.title" | "server.settings.sections.logging.description" | "server.settings.sections.telemetry.title" | "server.settings.sections.telemetry.description" | "server.settings.sections.tools.title" | "server.settings.sections.tools.description" | "server.settings.sections.runtime.title" | "server.settings.sections.runtime.description" | "server.settings.sections.providers.title" | "server.settings.sections.providers.description" | "server.settings.sections.models.title" | "server.settings.sections.models.description" | "server.settings.sections.plugin.title" | "server.settings.sections.plugin.description" | "server.settings.sections.agent.title" | "server.settings.sections.agent.description" | "server.settings.sections.guardrails.title" | "server.settings.sections.guardrails.description" | "server.settings.sections.server.title" | "server.settings.sections.server.description" | "server.settings.subsections.general.general.title" | "server.settings.subsections.general.general.description" | "server.settings.subsections.database.general.description" | "server.settings.subsections.logging.general.description" | "server.settings.subsections.telemetry.general.description" | "server.settings.subsections.tools.ffmpeg.title" | "server.settings.subsections.tools.ffmpeg.description" | "server.settings.subsections.runtime.general.description" | "server.settings.subsections.runtime.ggml.title" | "server.settings.subsections.runtime.ggml.description" | "server.settings.subsections.runtime.llama.title" | "server.settings.subsections.runtime.llama.description" | "server.settings.subsections.runtime.whisper.title" | "server.settings.subsections.runtime.whisper.description" | "server.settings.subsections.runtime.diffusion.title" | "server.settings.subsections.runtime.diffusion.description" | "server.settings.subsections.runtime.candle.title" | "server.settings.subsections.runtime.candle.description" | "server.settings.subsections.runtime.onnx.title" | "server.settings.subsections.runtime.onnx.description" | "server.settings.subsections.providers.registry.title" | "server.settings.subsections.providers.registry.description" | "server.settings.subsections.models.general.description" | "server.settings.subsections.models.autoUnload.title" | "server.settings.subsections.models.autoUnload.description" | "server.settings.subsections.plugin.general.description" | "server.settings.subsections.agent.general.description" | "server.settings.subsections.agent.mcp.title" | "server.settings.subsections.agent.mcp.description" | "server.settings.subsections.agent.websearch.title" | "server.settings.subsections.agent.websearch.description" | "server.settings.subsections.agent.hooks.title" | "server.settings.subsections.agent.hooks.description" | "server.settings.subsections.agent.memories.title" | "server.settings.subsections.agent.memories.description" | "server.settings.subsections.guardrails.rollback.title" | "server.settings.subsections.guardrails.rollback.description" | "server.settings.subsections.server.general.description" | "server.settings.subsections.server.cors.title" | "server.settings.subsections.server.cors.description" | "server.settings.subsections.server.admin.title" | "server.settings.subsections.server.admin.description" | "server.settings.subsections.server.swagger.title" | "server.settings.subsections.server.swagger.description" | "server.settings.properties.label.interfaceLanguage" | "server.settings.properties.label.databaseUrl" | "server.settings.properties.label.logLevel" | "server.settings.properties.label.jsonLogs" | "server.settings.properties.label.logDirectory" | "server.settings.properties.label.telemetry" | "server.settings.properties.label.environment" | "server.settings.properties.label.serviceName" | "server.settings.properties.label.serviceVersion" | "server.settings.properties.label.metricsExporter" | "server.settings.properties.label.captureGenaiContent" | "server.settings.properties.label.spanAttributes" | "server.settings.properties.label.traceState" | "server.settings.properties.label.runtimeMode" | "server.settings.properties.label.transport" | "server.settings.properties.label.sessionStateDirectory" | "server.settings.properties.label.agentDebugTrace" | "server.settings.properties.label.agentSleepInhibitor" | "server.settings.properties.label.externalHooks" | "server.settings.properties.label.legacyHookScripts" | "server.settings.properties.label.agentMemories" | "server.settings.properties.label.memoryRecall" | "server.settings.properties.label.memoryRoot" | "server.settings.properties.label.phase1ScanLimit" | "server.settings.properties.label.phase1Concurrency" | "server.settings.properties.label.phase1IdleSeconds" | "server.settings.properties.label.phase1LeaseSeconds" | "server.settings.properties.label.phase1RetrySeconds" | "server.settings.properties.label.phase1MaxAttempts" | "server.settings.properties.label.phase1MaxAgeDays" | "server.settings.properties.label.phase2Limit" | "server.settings.properties.label.phase2LeaseSeconds" | "server.settings.properties.label.maxUnusedDays" | "server.settings.properties.label.extensionRetentionDays" | "server.settings.properties.label.mcpTools" | "server.settings.properties.label.defaultProvider" | "server.settings.properties.label.webSearchProviders" | "server.settings.properties.label.flashAttention" | "server.settings.properties.label.providerRegistry" | "server.settings.properties.label.modelCacheDirectory" | "server.settings.properties.label.modelConfigDirectory" | "server.settings.properties.label.modelSource" | "server.settings.properties.label.pluginInstallDirectory" | "server.settings.properties.label.jsRuntimeTransport" | "server.settings.properties.label.pythonRuntimeTransport" | "server.settings.properties.label.assistantSseResume" | "server.settings.properties.label.workspaceMonacoLazy" | "server.settings.properties.label.assistantErrorEnvelopeRendering" | "server.settings.properties.label.bindAddress" | "server.settings.properties.label.adminToken" | "server.settings.properties.label.allowedOrigins" | "server.settings.properties.label.cloudHttpTrace" | "server.settings.properties.label.agentMemoryModel" | "server.settings.properties.label.mcpServers" | "server.settings.properties.label.autoUnloadIdleMinutes" | "server.settings.properties.label.autoUnloadMinFreeSystemMemoryBytes" | "server.settings.properties.label.autoUnloadMinFreeGpuMemoryBytes" | "server.settings.properties.label.autoUnloadMaxPressureEvictionsPerLoad" | "server.settings.properties.label.genericEnabled" | "server.settings.properties.label.genericAutoDownload" | "server.settings.properties.label.genericInstallDirectory" | "server.settings.properties.label.genericLogLevel" | "server.settings.properties.label.genericJsonLogs" | "server.settings.properties.label.genericPath" | "server.settings.properties.label.genericQueue" | "server.settings.properties.label.genericConcurrentRequests" | "server.settings.properties.label.genericAddress" | "server.settings.properties.label.genericIpcPath" | "server.settings.properties.label.genericVersion" | "server.settings.properties.label.genericArtifact" | "server.settings.properties.label.genericContextLength" | "server.settings.properties.description.interfaceLanguage" | "server.settings.properties.description.databaseUrl" | "server.settings.properties.description.logLevel" | "server.settings.properties.description.jsonLogs" | "server.settings.properties.description.logDirectory" | "server.settings.properties.description.telemetry" | "server.settings.properties.description.environment" | "server.settings.properties.description.serviceName" | "server.settings.properties.description.serviceVersion" | "server.settings.properties.description.metricsExporter" | "server.settings.properties.description.captureGenaiContent" | "server.settings.properties.description.spanAttributes" | "server.settings.properties.description.traceState" | "server.settings.properties.description.ffmpegEnabled" | "server.settings.properties.description.ffmpegAutoDownload" | "server.settings.properties.description.ffmpegInstallDir" | "server.settings.properties.description.agentDebugTrace" | "server.settings.properties.description.agentSleepInhibitor" | "server.settings.properties.description.externalHooks" | "server.settings.properties.description.legacyHookScripts" | "server.settings.properties.description.agentMemories" | "server.settings.properties.description.memoryRecall" | "server.settings.properties.description.agentMemoryModel" | "server.settings.properties.description.memoryRoot" | "server.settings.properties.description.phase1ScanLimit" | "server.settings.properties.description.phase1Concurrency" | "server.settings.properties.description.phase1IdleSeconds" | "server.settings.properties.description.phase1LeaseSeconds" | "server.settings.properties.description.phase1RetrySeconds" | "server.settings.properties.description.phase1MaxAttempts" | "server.settings.properties.description.phase1MaxAgeDays" | "server.settings.properties.description.phase2Limit" | "server.settings.properties.description.phase2LeaseSeconds" | "server.settings.properties.description.maxUnusedDays" | "server.settings.properties.description.extensionRetentionDays" | "server.settings.properties.description.mcpTools" | "server.settings.properties.description.mcpServers" | "server.settings.properties.description.defaultProvider" | "server.settings.properties.description.webSearchProviders" | "server.settings.properties.description.runtimeMode" | "server.settings.properties.description.runtimeTransport" | "server.settings.properties.description.sessionStateDirectory" | "server.settings.properties.description.providerRegistry" | "server.settings.properties.description.modelCacheDirectory" | "server.settings.properties.description.modelConfigDirectory" | "server.settings.properties.description.modelSource" | "server.settings.properties.description.pluginInstallDirectory" | "server.settings.properties.description.jsRuntimeTransport" | "server.settings.properties.description.pythonRuntimeTransport" | "server.settings.properties.description.assistantSseResume" | "server.settings.properties.description.workspaceMonacoLazy" | "server.settings.properties.description.assistantErrorEnvelopeRendering" | "server.settings.properties.description.autoUnloadEnabled" | "server.settings.properties.description.autoUnloadIdleMinutes" | "server.settings.properties.description.autoUnloadMinFreeSystemMemoryBytes" | "server.settings.properties.description.autoUnloadMinFreeGpuMemoryBytes" | "server.settings.properties.description.autoUnloadMaxPressureEvictionsPerLoad" | "server.settings.properties.description.serverAddress" | "server.settings.properties.description.adminToken" | "server.settings.properties.description.allowedOrigins" | "server.settings.properties.description.swaggerEnabled" | "server.settings.properties.description.cloudHttpTrace" | "server.settings.properties.description.genericEnabled" | "server.settings.properties.description.genericFlashAttention" | "server.settings.properties.description.genericInstallDirectory" | "server.settings.properties.description.genericLogLevel" | "server.settings.properties.description.genericJsonLogs" | "server.settings.properties.description.genericPath" | "server.settings.properties.description.genericQueue" | "server.settings.properties.description.genericConcurrentRequests" | "server.settings.properties.description.genericAddress" | "server.settings.properties.description.genericIpcPath" | "server.settings.properties.description.genericVersion" | "server.settings.properties.description.genericArtifact" | "server.settings.properties.description.genericContextLength" | "server.settings.schemas.provider.entry.title" | "server.settings.schemas.provider.id.title" | "server.settings.schemas.provider.id.description" | "server.settings.schemas.provider.family.title" | "server.settings.schemas.provider.displayName.title" | "server.settings.schemas.provider.apiBase.title" | "server.settings.schemas.provider.apiStyle.title" | "server.settings.schemas.provider.apiStyle.description" | "server.settings.schemas.provider.auth.title" | "server.settings.schemas.provider.apiKey.title" | "server.settings.schemas.provider.apiKeyEnv.title" | "server.settings.schemas.provider.requestDefaults.title" | "server.settings.schemas.provider.headers.title" | "server.settings.schemas.provider.query.title" | "server.settings.schemas.webSearch.baseUrl.title" | "server.settings.schemas.webSearch.userAgent.title" | "server.settings.schemas.webSearch.useLite.title" | "server.settings.schemas.webSearch.searchEngineId.title" | "server.settings.schemas.webSearch.searchDepth.title" | "server.settings.schemas.webSearch.includeAnswer.title" | "server.settings.schemas.webSearch.includeImages.title" | "server.settings.schemas.webSearch.includeRawContent.title" | "server.settings.schemas.webSearch.includeContents.title" | "server.settings.schemas.webSearch.engine.title" | "server.settings.schemas.webSearch.model.title" | "server.settings.schemas.mcp.server.title" | "server.settings.schemas.mcp.enabled.title" | "server.settings.schemas.mcp.name.title" | "server.settings.schemas.mcp.name.description" | "server.settings.schemas.mcp.command.title" | "server.settings.schemas.mcp.command.description" | "server.settings.schemas.mcp.args.title" | "server.settings.schemas.mcp.cwd.title" | "server.settings.schemas.mcp.env.title" | "server.settings.schemas.mcp.env.description" | "server.settings.schemas.mcp.envReference.title" | "server.settings.schemas.mcp.envVar.title" | "server.settings.schemas.stringEntry.title" | "server.modelConfig.sections.summary.label" | "server.modelConfig.sections.summary.description" | "server.modelConfig.sections.source.label" | "server.modelConfig.sections.source.description" | "server.modelConfig.sections.load.label" | "server.modelConfig.sections.load.description" | "server.modelConfig.sections.load.nonRuntimeDescription" | "server.modelConfig.sections.inference.label" | "server.modelConfig.sections.inference.description" | "server.modelConfig.sections.advanced.label" | "server.modelConfig.sections.advanced.description" | "server.modelConfig.sections.advanced.nonRuntimeDescription" | "server.modelConfig.fields.modelId.label" | "server.modelConfig.fields.modelId.description" | "server.modelConfig.fields.displayName.label" | "server.modelConfig.fields.displayName.description" | "server.modelConfig.fields.backend.label" | "server.modelConfig.fields.backend.runtimeDescription" | "server.modelConfig.fields.backend.productDescription" | "server.modelConfig.fields.catalogStatus.label" | "server.modelConfig.fields.catalogStatus.description" | "server.modelConfig.fields.capabilities.label" | "server.modelConfig.fields.capabilities.description" | "server.modelConfig.fields.sourceKind.label" | "server.modelConfig.fields.sourceKind.description" | "server.modelConfig.fields.repoId.label" | "server.modelConfig.fields.repoId.description" | "server.modelConfig.fields.primaryArtifact.label" | "server.modelConfig.fields.primaryArtifact.description" | "server.modelConfig.fields.localPath.label" | "server.modelConfig.fields.localPath.description" | "server.modelConfig.fields.artifactPath.description" | "server.modelConfig.fields.temperature.label" | "server.modelConfig.fields.temperature.description" | "server.modelConfig.fields.topP.label" | "server.modelConfig.fields.topP.description" | "server.modelConfig.fields.workers.label" | "server.modelConfig.fields.workers.description" | "server.modelConfig.fields.contextLength.label" | "server.modelConfig.fields.contextLength.description" | "server.modelConfig.fields.chatTemplate.label" | "server.modelConfig.fields.chatTemplate.description" | "server.modelConfig.fields.gbnf.label" | "server.modelConfig.fields.gbnf.description" | "server.modelConfig.fields.diffusionAsset.label" | "server.modelConfig.fields.diffusionAsset.description" | "server.modelConfig.fields.flashAttention.label" | "server.modelConfig.fields.diffusionPerformance.description" | "server.modelConfig.fields.offloadParamsToCpu.label" | "server.modelConfig.fields.diffusionDevice.description" | "server.modelConfig.fields.vaeDevice.label" | "server.modelConfig.fields.clipDevice.label" | "server.modelConfig.fields.runtimeLoadSupported.label" | "server.modelConfig.fields.runtimeLoadSupported.description" | "server.modelConfig.fields.nonRuntimeProjection.label" | "server.modelConfig.fields.nonRuntimeProjection.description" | "server.modelConfig.fields.resolvedLoadJson.label" | "server.modelConfig.fields.resolvedLoadJson.description" | "server.modelConfig.fields.resolvedInferenceJson.label" | "server.modelConfig.fields.resolvedInferenceJson.description" | "server.modelConfig.fields.resolvedInferenceJson.nonRuntimeDescription";
        SessionIdPath: {
            id: string;
        };
        /** @description Response for a single chat session. */
        SessionResponse: {
            created_at: string;
            id: string;
            name: string;
            state_path?: string | null;
            updated_at: string;
        };
        /** @enum {string} */
        SettingChangeEffect: "none" | "live" | "needs_restart" | "needs_model_reload";
        SettingOverrideSource: {
            /** @enum {string} */
            type: "env";
            var_name: string;
            var_value_present: boolean;
        } | {
            pmid: string;
            /** @enum {string} */
            type: "parent";
        };
        SettingPropertySchema: {
            default_value?: components["schemas"]["SettingValue"];
            enum?: string[] | null;
            json_schema?: unknown;
            /** Format: int64 */
            maximum?: number | null;
            /** Format: int64 */
            minimum?: number | null;
            multiline?: boolean;
            /** Format: int32 */
            order?: number;
            pattern?: string | null;
            secret?: boolean;
            type: components["schemas"]["SettingValueType"];
        };
        SettingPropertyView: {
            change_effect?: components["schemas"]["SettingChangeEffect"];
            description_md?: string;
            editable: boolean;
            effective_value: components["schemas"]["SettingValue"];
            i18n?: components["schemas"]["I18nPayload"] | null;
            is_overridden: boolean;
            label: string;
            overridden_by?: components["schemas"]["SettingOverrideSource"] | null;
            override_value?: components["schemas"]["SettingValue"] | null;
            pmid: string;
            schema: components["schemas"]["SettingPropertySchema"];
            search_terms: string[];
        };
        SettingValidationErrorData: {
            message: string;
            path: string;
            pmid: string;
            type: string;
        };
        SettingValue: unknown;
        /** @enum {string} */
        SettingValueType: "boolean" | "integer" | "unsigned" | "float" | "string" | "array" | "object" | "tagged_union";
        SettingsDocumentView: {
            /** Format: int32 */
            schema_version: number;
            sections: components["schemas"]["SettingsSectionView"][];
            settings_path: string;
            warnings: string[];
        };
        SettingsSectionView: {
            description_md?: string;
            i18n?: components["schemas"]["I18nPayload"] | null;
            id: string;
            subsections: components["schemas"]["SettingsSubsectionView"][];
            title: string;
        };
        SettingsSubsectionView: {
            description_md?: string;
            i18n?: components["schemas"]["I18nPayload"] | null;
            id: string;
            properties: components["schemas"]["SettingPropertyView"][];
            title: string;
        };
        /** @description Response body for `GET /v1/setup/status`. */
        SetupStatusResponse: {
            /** @description AI backend library availability (one entry per backend). */
            backends: components["schemas"]["ComponentStatusResponse"][];
            /** @description FFmpeg binary availability. */
            ffmpeg: components["schemas"]["ComponentStatusResponse"];
            /** @description Whether the one-time setup wizard has been completed. */
            initialized: boolean;
            /** @description Whether the packaged runtime payload is already present under `resources/libs`. */
            runtime_payload_installed: boolean;
        };
        StopPluginRequest: {
            lastError?: string | null;
        };
        StopSequences: string | string[];
        SubtitleEntryRequest: {
            /** Format: int64 */
            end_ms: number;
            /** Format: int64 */
            start_ms: number;
            text: string;
        };
        /** @enum {string} */
        SubtitleFormatRequest: "srt";
        /** @enum {string} */
        SubtitleVariantRequest: "source" | "translated";
        /** @description Request body for `POST /v1/models/switch`. */
        SwitchModelRequest: {
            /** @description Legacy backend identifier, e.g. `"ggml.llama"`. */
            backend_id?: string | null;
            /** @description Catalog model id from `/v1/models`. Preferred for local lifecycle operations. */
            model_id?: string | null;
            /** @description Legacy path to the model weights file. */
            model_path?: string | null;
            /** Format: int32 */
            num_workers?: number | null;
        };
        /** @description One local filesystem path included in the diagnostics snapshot. */
        SystemDiagnosticPathResponse: {
            exists: boolean;
            label: string;
            path: string;
        };
        /** @description Read-only support snapshot for local desktop diagnostics. */
        SystemDiagnosticsResponse: {
            admin_token_configured: boolean;
            cloud_http_trace_enabled: boolean;
            cors_allowed_origins?: string | null;
            generated_at: string;
            paths: components["schemas"]["SystemDiagnosticPathResponse"][];
            status: string;
            swagger_enabled: boolean;
            transport_mode: string;
            version: string;
        };
        TaskProgressResponse: {
            /** Format: int64 */
            current: number;
            i18n?: components["schemas"]["I18nPayload"] | null;
            label?: string | null;
            logs?: string[] | null;
            message?: string | null;
            /** Format: int32 */
            step?: number | null;
            /** Format: int32 */
            step_count?: number | null;
            /** Format: int64 */
            total?: number | null;
            unit?: string | null;
        };
        TaskResponse: {
            created_at: string;
            error_msg?: string | null;
            i18n?: components["schemas"]["I18nPayload"] | null;
            id: string;
            progress?: components["schemas"]["TaskProgressResponse"] | null;
            status: components["schemas"]["TaskStatus"];
            task_type: string;
            updated_at: string;
        };
        /**
         * @description Result payload returned by `GET /v1/tasks/{id}/result`.
         *
         *     Fields are populated depending on the task type:
         *     - Single-image tasks: `image` contains a `data:image/png;base64,…` data URI.
         *     - Multi-image diffusion tasks: `images` contains an array of data URIs; `image`
         *       also holds the first one for backward compatibility.
         *     - Video tasks: `video_path` holds the path of the assembled MP4 file.
         *     - Text-producing tasks (whisper, etc.): `text` contains the UTF-8 result.
         */
        TaskResultPayload: {
            /**
             * @description Base64-encoded PNG data URI, present for single-image and as the first
             *     image for multi-image task results.
             */
            image?: string | null;
            /** @description Array of base64-encoded PNG data URIs for multi-image task results. */
            images?: string[] | null;
            /** @description Absolute output path for file-producing utility tasks such as FFmpeg conversion. */
            output_path?: string | null;
            /** @description Timed text segments, present for Whisper transcriptions with timestamps. */
            segments?: components["schemas"]["TimedTextSegmentResponse"][] | null;
            /** @description Text content, present for `whisper` and other text-producing task results. */
            text?: string | null;
            /** @description Absolute path to the assembled MP4 video file for video task results. */
            video_path?: string | null;
        };
        /** @enum {string} */
        TaskStatus: "pending" | "running" | "succeeded" | "failed" | "cancelled" | "interrupted";
        TaskTypeQuery: {
            type?: string | null;
        };
        TimedTextSegmentResponse: {
            /** Format: int64 */
            end_ms?: number | null;
            /** Format: int64 */
            start_ms?: number | null;
            text?: string | null;
        };
        TranscribeDecodeOptionsResponse: {
            /** Format: int32 */
            duration_ms?: number | null;
            /** Format: float */
            entropy_thold?: number | null;
            /** Format: float */
            logprob_thold?: number | null;
            /** Format: int32 */
            max_len?: number | null;
            /** Format: int32 */
            max_tokens?: number | null;
            no_context?: boolean | null;
            /** Format: float */
            no_speech_thold?: number | null;
            no_timestamps?: boolean | null;
            /** Format: int32 */
            offset_ms?: number | null;
            split_on_word?: boolean | null;
            suppress_nst?: boolean | null;
            tdrz_enable?: boolean | null;
            /** Format: float */
            temperature?: number | null;
            /** Format: float */
            temperature_inc?: number | null;
            token_timestamps?: boolean | null;
            /** Format: float */
            word_thold?: number | null;
        };
        TranscribeDecodeRequest: {
            /**
             * Format: int32
             * @description Duration in milliseconds to process (0 means full input).
             */
            duration_ms?: number | null;
            /**
             * Format: float
             * @description Entropy threshold.
             */
            entropy_thold?: number | null;
            /**
             * Format: float
             * @description Log probability threshold.
             */
            logprob_thold?: number | null;
            /**
             * Format: int32
             * @description Maximum segment length in characters.
             */
            max_len?: number | null;
            /**
             * Format: int32
             * @description Maximum tokens per segment.
             */
            max_tokens?: number | null;
            /** @description Do not use past transcription as prompt. */
            no_context?: boolean | null;
            /**
             * Format: float
             * @description No-speech threshold.
             */
            no_speech_thold?: number | null;
            /** @description Do not generate timestamps. */
            no_timestamps?: boolean | null;
            /**
             * Format: int32
             * @description Start offset in milliseconds.
             */
            offset_ms?: number | null;
            /** @description Split timestamps on words instead of tokens. */
            split_on_word?: boolean | null;
            /** @description Suppress non-speech tokens. */
            suppress_nst?: boolean | null;
            /** @description Enable tinydiarize speaker turn detection. */
            tdrz_enable?: boolean | null;
            /**
             * Format: float
             * @description Initial decoding temperature.
             */
            temperature?: number | null;
            /**
             * Format: float
             * @description Temperature increment for fallback decoding.
             */
            temperature_inc?: number | null;
            /** @description Enable token-level timestamps. */
            token_timestamps?: boolean | null;
            /**
             * Format: float
             * @description Word timestamp probability threshold.
             */
            word_thold?: number | null;
        };
        TranscribeVadOptionsResponse: {
            enabled: boolean;
            /** Format: float */
            max_speech_duration_s?: number | null;
            /** Format: int32 */
            min_silence_duration_ms?: number | null;
            /** Format: int32 */
            min_speech_duration_ms?: number | null;
            model_path?: string | null;
            /** Format: float */
            samples_overlap?: number | null;
            /** Format: int32 */
            speech_pad_ms?: number | null;
            /** Format: float */
            threshold?: number | null;
        };
        TranscribeVadRequest: {
            /** @description Enable VAD during whisper transcription. */
            enabled?: boolean;
            /**
             * Format: float
             * @description Maximum speech segment duration in seconds before auto-splitting.
             */
            max_speech_duration_s?: number | null;
            /**
             * Format: int32
             * @description Minimum silence duration in milliseconds used to split segments.
             */
            min_silence_duration_ms?: number | null;
            /**
             * Format: int32
             * @description Minimum speech segment duration in milliseconds.
             */
            min_speech_duration_ms?: number | null;
            /** @description Absolute path to the VAD model file. */
            model_path?: string | null;
            /**
             * Format: float
             * @description Overlap in seconds between adjacent VAD segments.
             */
            samples_overlap?: number | null;
            /**
             * Format: int32
             * @description Padding in milliseconds added around each detected speech segment.
             */
            speech_pad_ms?: number | null;
            /**
             * Format: float
             * @description Probability threshold used to classify speech.
             */
            threshold?: number | null;
        };
        /**
         * @description One entry in a batched UI-state read. `value`/`updatedAt` are `null` when
         *     the requested key is absent.
         */
        UiStateBatchEntryResponse: {
            key: string;
            updated_at?: string | null;
            value?: string | null;
        };
        UiStateBatchResponse: {
            entries: components["schemas"]["UiStateBatchEntryResponse"][];
        };
        UiStateDeleteResponse: {
            deleted: boolean;
            key: string;
        };
        UiStateKeyPath: {
            key: string;
        };
        UiStateValueResponse: {
            key: string;
            updated_at: string;
            value: string;
        };
        /** @description Unified model response returned by `/v1/models`. */
        UnifiedModelResponse: {
            /** @description Runtime backend identifier for local models, e.g. `"ggml.llama"`. */
            backend_id?: string | null;
            capabilities: components["schemas"]["ModelCapability"][];
            chat_capabilities?: components["schemas"]["ChatModelCapabilities"] | null;
            created_at: string;
            display_name: string;
            id: string;
            /** @description Whether this model is backed by the local runtime or a cloud provider. */
            kind: components["schemas"]["ModelKind"];
            runtime_presets?: components["schemas"]["RuntimePresetsResponse"] | null;
            runtime_state?: components["schemas"]["ModelRuntimeStateResponse"] | null;
            /**
             * Format: int64
             * @description Total bytes for locally materialized model artifacts, when known.
             */
            size_bytes?: number | null;
            spec: components["schemas"]["ModelSpecResponse"];
            /** @description Status: `"ready"`, `"not_downloaded"`, `"downloading"`, `"error"`. */
            status: string;
            updated_at: string;
        };
        /** @description Request body for `POST /v1/models/unload`. */
        UnloadModelRequest: {
            /** @description Legacy backend identifier for direct runtime unloads. */
            backend_id?: string | null;
            /** @description Catalog model id from `/v1/models`. Preferred for local lifecycle operations. */
            model_id?: string | null;
        };
        /** @description Request body for `PUT /v1/models/{id}/config-selection`. */
        UpdateModelConfigSelectionRequest: {
            /**
             * @description Inference parameter overrides (JSON object, e.g.
             *     `{"temperature":0.6}`). Same semantics as `load_overrides`.
             */
            inference_overrides?: unknown;
            /**
             * @description Load parameter overrides (JSON object, e.g. `{"num_workers":4}`). Omit
             *     to keep stored overrides; `{}` clears them back to pack defaults.
             */
            load_overrides?: unknown;
            selected_preset_id?: string | null;
            selected_variant_id?: string | null;
        };
        /** @description Request body for `PUT /v1/models/{id}`. */
        UpdateModelRequest: {
            /** @description Runtime backend identifier for local models, e.g. `"ggml.llama"`. */
            backend_id?: string | null;
            capabilities?: components["schemas"]["ModelCapability"][] | null;
            display_name?: string | null;
            kind?: components["schemas"]["ModelKind"] | null;
            runtime_presets?: components["schemas"]["RuntimePresetsRequest"] | null;
            spec?: components["schemas"]["ModelSpecRequest"] | null;
            status?: string | null;
        };
        /** @description Request body for `PUT /v1/sessions/{id}`. */
        UpdateSessionRequest: {
            name: string;
        };
        UpdateSettingCommand: {
            op: components["schemas"]["UpdateSettingOperation"];
            value?: components["schemas"]["SettingValue"] | null;
        };
        /** @enum {string} */
        UpdateSettingOperation: "set" | "unset";
        UpdateUiStateRequest: {
            value: string;
        };
        /** @description Request body for `POST /v1/video/generations`. */
        VideoGenerationRequest: {
            /**
             * Format: float
             * @description Classifier-Free Guidance scale (default `7.0`).
             */
            cfg_scale?: number | null;
            /**
             * Format: double
             * @description Output frames per second (default `8`).
             */
            fps?: number;
            /**
             * Format: float
             * @description Distilled guidance (default `3.5`).
             */
            guidance?: number | null;
            /**
             * Format: int32
             * @description Frame height in pixels (default `512`).
             */
            height?: number;
            /** @description Init-image for video2video (base64 data URI). */
            init_image?: string | null;
            /** @description The model identifier to use. */
            model: string;
            /** @description Optional catalog model identifier used for history attribution. */
            model_id?: string | null;
            /** @description Negative text prompt. */
            negative_prompt?: string | null;
            /** @description Text description of the desired video content. */
            prompt: string;
            /** @description Sampling method. */
            sample_method?: string | null;
            /** @description Sigma schedule. */
            scheduler?: string | null;
            /**
             * Format: int64
             * @description RNG seed (default `42`).
             */
            seed?: number | null;
            /**
             * Format: int32
             * @description Number of denoising steps (default `20`).
             */
            steps?: number | null;
            /**
             * Format: float
             * @description Strength for init-image influence (default `0.75`).
             */
            strength?: number | null;
            /**
             * Format: int32
             * @description Number of video frames to generate (default `16`).
             */
            video_frames?: number;
            /**
             * Format: int32
             * @description Frame width in pixels (default `512`).
             */
            width?: number;
        };
        VideoGenerationRequestData: {
            /** Format: float */
            cfg_scale?: number | null;
            /** Format: double */
            fps: number;
            /** Format: float */
            guidance?: number | null;
            /** Format: int32 */
            height: number;
            model: string;
            model_id?: string | null;
            negative_prompt?: string | null;
            prompt: string;
            reference_image_path?: string | null;
            sample_method?: string | null;
            scheduler?: string | null;
            /** Format: int64 */
            seed?: number | null;
            /** Format: int32 */
            steps?: number | null;
            /** Format: float */
            strength?: number | null;
            /** Format: int32 */
            video_frames: number;
            /** Format: int32 */
            width: number;
        };
        VideoGenerationResultData: {
            video_path?: string | null;
        };
        VideoGenerationTaskResponse: {
            backend_id: string;
            created_at: string;
            error_msg?: string | null;
            /** Format: double */
            fps: number;
            /** Format: int32 */
            frames: number;
            /** Format: int32 */
            height: number;
            model_id?: string | null;
            model_path: string;
            negative_prompt?: string | null;
            progress?: components["schemas"]["TaskProgressResponse"] | null;
            prompt: string;
            reference_image_url?: string | null;
            request_data: components["schemas"]["VideoGenerationRequestData"];
            result_data?: components["schemas"]["VideoGenerationResultData"] | null;
            status: components["schemas"]["TaskStatus"];
            task_id: string;
            task_type: string;
            updated_at: string;
            video_url?: string | null;
            /** Format: int32 */
            width: number;
        };
        WorkspaceConfigResponse: {
            plugins?: {
                [key: string]: components["schemas"]["WorkspacePluginConfig"];
            };
            /** Format: int32 */
            schemaVersion: number;
        };
        WorkspaceConsoleOutput: {
            command: string;
            /** Format: int32 */
            exitCode?: number | null;
            stderr: string;
            stdout: string;
            timedOut: boolean;
        };
        WorkspaceConsoleRunCommand: {
            command: string;
        };
        WorkspaceCreateDirectoryCommand: {
            relativePath: string;
        };
        WorkspaceCreateFileCommand: {
            relativePath: string;
        };
        WorkspaceDeletePathCommand: {
            recursive: boolean;
            relativePath: string;
        };
        WorkspaceDirectoryView: {
            entries: components["schemas"]["WorkspaceFileEntry"][];
            relativePath: string;
            truncated: boolean;
        };
        WorkspaceFileContent: {
            content: string;
            contentHash: string;
            name: string;
            relativePath: string;
            /** Format: int64 */
            sizeBytes: number;
        };
        WorkspaceFileEntry: {
            /** Format: int64 */
            createdAt?: number | null;
            hasChildren: boolean;
            id: string;
            kind: components["schemas"]["WorkspaceFileKind"];
            /** Format: int64 */
            modifiedAt?: number | null;
            name: string;
            relativePath: string;
            /** Format: int64 */
            sizeBytes?: number | null;
        };
        /** @enum {string} */
        WorkspaceFileKind: "directory" | "file";
        WorkspaceFileSearchView: {
            entries: components["schemas"]["WorkspaceFileEntry"][];
            query: string;
            truncated: boolean;
        };
        WorkspaceGitCommitCommand: {
            message: string;
        };
        WorkspaceGitDiffCommand: {
            path: string;
            staged: boolean;
        };
        WorkspaceGitDiffView: {
            diff: string;
            modifiedContent: string;
            originalContent: string;
            path: string;
            staged: boolean;
        };
        /** @enum {string} */
        WorkspaceGitFileStatus: "added" | "modified" | "deleted" | "renamed" | "copied" | "untracked" | "conflicted";
        WorkspaceGitOperationView: {
            status: components["schemas"]["WorkspaceGitStatusView"];
        };
        WorkspaceGitPathCommand: {
            path: string;
        };
        WorkspaceGitStatusEntry: {
            originalPath?: string | null;
            path: string;
            staged: boolean;
            status: components["schemas"]["WorkspaceGitFileStatus"];
        };
        WorkspaceGitStatusSummary: {
            added: number;
            conflicted: number;
            copied: number;
            deleted: number;
            modified: number;
            renamed: number;
            untracked: number;
        };
        WorkspaceGitStatusView: {
            available: boolean;
            branch?: string | null;
            entries: components["schemas"]["WorkspaceGitStatusEntry"][];
            isRepository: boolean;
            message?: string | null;
            repositoryRoot?: string | null;
            summary: components["schemas"]["WorkspaceGitStatusSummary"];
        };
        WorkspaceInfoResponse: {
            modelConfigDir: string;
            name: string;
            rootPath: string;
            sessionStateDir: string;
            settingsOverlayPath?: string | null;
            settingsPath: string;
            slabDir: string;
        };
        /**
         * @description Summary of the migration folded into a [`WorkspaceStateResponse`] when a
         *     workspace switch interrupted + snapshotted the originating workspace.
         */
        WorkspaceMigrationSummary: {
            projectId: string;
            /** Format: int32 */
            suspendedCount: number;
        };
        WorkspaceOpenCommand: {
            rootPath: string;
        };
        WorkspacePathMetadata: {
            /** Format: int64 */
            createdAt: number;
            kind: components["schemas"]["WorkspaceFileKind"];
            /** Format: int64 */
            modifiedAt: number;
            relativePath: string;
            /** Format: int64 */
            sizeBytes: number;
        };
        WorkspacePathView: {
            relativePath: string;
        };
        WorkspacePluginConfig: {
            enabled?: boolean | null;
        };
        WorkspacePluginPreferenceUpdate: {
            enabled?: boolean | null;
        };
        WorkspaceRenamePathCommand: {
            fromRelativePath: string;
            toRelativePath: string;
        };
        WorkspaceStateResponse: {
            config?: components["schemas"]["WorkspaceConfigResponse"] | null;
            current?: components["schemas"]["WorkspaceInfoResponse"] | null;
            migrated?: components["schemas"]["WorkspaceMigrationSummary"] | null;
            recent: components["schemas"]["RecentWorkspaceResponse"][];
        };
        WorkspaceTextSearchFileMatch: {
            lineMatches: components["schemas"]["WorkspaceTextSearchLineMatch"][];
            name: string;
            relativePath: string;
        };
        WorkspaceTextSearchLineMatch: {
            lineNumber: number;
            lineText: string;
            matchEnd: number;
            matchStart: number;
        };
        WorkspaceTextSearchView: {
            matches: components["schemas"]["WorkspaceTextSearchFileMatch"][];
            query: string;
            truncated: boolean;
        };
        /** @enum {string} */
        WorkspaceWatchEntryKind: "file" | "directory" | "unknown";
        WorkspaceWatchEvent: {
            kind: components["schemas"]["WorkspaceWatchEntryKind"];
            relativePath: string;
            /** Format: int64 */
            sequenceNumber: number;
            type: components["schemas"]["WorkspaceWatchEventType"];
        };
        /** @enum {string} */
        WorkspaceWatchEventType: "created" | "changed" | "deleted";
        WorkspaceWriteFileCommand: {
            content: string;
            expectedHash?: string | null;
            relativePath: string;
        };
        WorkspaceWriteFileView: {
            contentHash: string;
            relativePath: string;
            /** Format: int64 */
            sizeBytes: number;
        };
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    get_health: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Server is healthy */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["HealthResponse"];
                };
            };
        };
    };
    agent_harness: {
        parameters: {
            query?: {
                /** @description Slab session id (browsers cannot set WS headers) */
                session?: string;
                /** @description Deprecated alias of `session`; kept for clients predating the rename */
                token?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description WebSocket upgrade for the JSON-RPC 2.0 harness protocol */
            101: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description No session has this id; create one with POST /v1/sessions first */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    agent_responses_get: {
        parameters: {
            query?: {
                /** @description Use `sse` for the fallback event stream */
                transport?: string;
                /** @description Agent thread ID for SSE fallback */
                thread_id?: string;
                /** @description Slab session id for the WS mode */
                session?: string;
                /** @description Deprecated alias of `session` */
                token?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description WebSocket upgrade for bidirectional agent responses */
            101: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description SSE fallback stream of canonical Responses server events */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
        };
    };
    agent_responses_post: {
        parameters: {
            query?: {
                /** @description Slab session id */
                session?: string;
                /** @description Deprecated alias of `session` */
                token?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["OpenAICreateRequest"];
            };
        };
        responses: {
            /** @description OpenAI Responses-canonical Response object; an SSE stream of ResponseStreamEvent when `stream: true` */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
            /** @description Thread not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
            /** @description Thread is already running */
            429: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
            /** @description Internal error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
        };
    };
    list_rollout_sessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Rollout sessions on disk (debug viewer) */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RolloutSessionEntry"][];
                };
            };
            /** @description Agent debug tracing disabled */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    read_rollout_lines_endpoint: {
        parameters: {
            query?: {
                /** @description First line index (0-based, default 0) */
                offset?: number;
                /** @description Page size (default 1000, max 5000) */
                limit?: number;
            };
            header?: never;
            path: {
                /** @description Real slab thread id */
                thread_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Raw rollout lines (item JSON verbatim) */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RolloutLinesResponse"];
                };
            };
            /** @description Thread rollout not found, or debug tracing disabled */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    read_rollout_timeline: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Real slab thread id */
                thread_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Rollout timeline projected as a harness Thread + per-turn final prompts */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RolloutTimelineResponse"];
                };
            };
            /** @description Thread rollout not found, or debug tracing disabled */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    read_rollout_trace: {
        parameters: {
            query?: {
                /** @description First event index (0-based, default 0) */
                offset?: number;
                /** @description Event page size (default 1000, max 5000) */
                limit?: number;
            };
            header?: never;
            path: {
                /** @description Real slab thread id */
                thread_id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Trace bundle manifest + events + the reduced conversation the model saw */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RolloutTraceResponse"];
                };
            };
            /** @description No trace bundle for the thread, or debug tracing disabled */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_audio_transcriptions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Audio transcription tasks listed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AudioTranscriptionTaskResponse"][];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    transcribe: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Audio transcription request */
        requestBody: {
            content: {
                "application/json": components["schemas"]["AudioTranscriptionRequest"];
            };
        };
        responses: {
            /** @description Task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_audio_transcription: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Audio transcription task ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Audio transcription task detail */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AudioTranscriptionTaskResponse"];
                };
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_backends: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description List of all registered backends */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BackendListResponse"];
                };
            };
            /** @description Unauthorised (admin token required) */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    backend_status: {
        parameters: {
            query: {
                /** @description One of `"ggml.llama"`, `"ggml.whisper"`, or `"ggml.diffusion"`. */
                backend_id: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Backend worker is running */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["BackendStatusResponse"];
                };
            };
            /** @description Unknown model type */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Unauthorised (admin token required) */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    chat_completions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ChatCompletionRequest"];
            };
        };
        responses: {
            /** @description Completion generated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ChatCompletionResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
        };
    };
    list_chat_models: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Selectable chat model options */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ChatModelOption"][];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    completions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CompletionRequest"];
            };
        };
        responses: {
            /** @description Text completion generated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["CompletionResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OpenAiErrorResponse"];
                };
            };
        };
    };
    convert: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ConvertRequest"];
            };
        };
        responses: {
            /** @description Conversion task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_image_generations: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Image generation tasks listed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ImageGenerationTaskResponse"][];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    generate_images: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["ImageGenerationRequest"];
            };
        };
        responses: {
            /** @description Task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Bad request (invalid parameters) */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_image_generation: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Image generation task ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Image generation task detail */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ImageGenerationTaskResponse"];
                };
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_image_generation_artifact: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Image generation task ID */
                id: string;
                /** @description Artifact index */
                index: number;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Image artifact bytes */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Artifact not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_image_generation_reference: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Image generation task ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Reference image bytes */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Reference image not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_models: {
        parameters: {
            query?: {
                capability?: components["schemas"]["ModelCapability"] | null;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description List all models (local and cloud) */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnifiedModelResponse"][];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    create_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateModelRequest"];
            };
        };
        responses: {
            /** @description Model created */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnifiedModelResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_available_models: {
        parameters: {
            query: {
                repo_id: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description List of available files in a HuggingFace repo */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AvailableModelsResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    download_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["DownloadModelRequest"];
            };
        };
        responses: {
            /** @description Download task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Model not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    import_model_pack: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Upload a .slab model pack as a multipart file field named `file`. */
        requestBody: {
            content: {
                "multipart/form-data": components["schemas"]["ImportModelPackMultipartRequest"];
            };
        };
        responses: {
            /** @description Model pack imported and stored */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnifiedModelResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    load_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["LoadModelRequest"];
            };
        };
        responses: {
            /** @description Model load initiated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ModelStatusResponse"];
                };
            };
            /** @description Unknown backend or invalid paths */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    quantize_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["QuantizeModelRequest"];
            };
        };
        responses: {
            /** @description Quantize task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    switch_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["SwitchModelRequest"];
            };
        };
        responses: {
            /** @description Model switched successfully */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ModelStatusResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    unload_model: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UnloadModelRequest"];
            };
        };
        responses: {
            /** @description Model unloaded */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ModelStatusResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_model: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Model ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Model details */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnifiedModelResponse"];
                };
            };
            /** @description Model not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_model: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Model ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateModelRequest"];
            };
        };
        responses: {
            /** @description Model updated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnifiedModelResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Model not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    delete_model: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Model ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Model deleted */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DeleteModelResponse"];
                };
            };
            /** @description Model not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_model_config_document: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Model ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Model config document */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["ModelConfigDocumentResponse"];
                };
            };
            /** @description Model not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_model_config_selection: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Model ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateModelConfigSelectionRequest"];
            };
        };
        responses: {
            /** @description Model config selection updated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UnifiedModelResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Model not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_plugins: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description List discovered plugins */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"][];
                };
            };
        };
    };
    plugin_events: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description WebSocket upgrade for plugin UI events */
            101: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    import_plugin_pack: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        /** @description Upload a .plugin.slab plugin pack as a multipart file field named `file`. */
        requestBody: {
            content: {
                "multipart/form-data": components["schemas"]["ImportPluginPackMultipartRequest"];
            };
        };
        responses: {
            /** @description Imported plugin */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    install_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["InstallPluginRequest"];
            };
        };
        responses: {
            /** @description Installed plugin */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    plugin_rpc: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description WebSocket upgrade for JSON-RPC 2.0 plugin dispatch */
            101: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Plugin detail */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    delete_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Deleted plugin */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DeletePluginResponse"];
                };
            };
        };
    };
    plugin_api_request: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["PluginApiRequest"];
            };
        };
        responses: {
            /** @description Plugin Slab API bridge is only available through the desktop plugin WebView host */
            403: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    disable_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Disabled plugin */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    enable_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Enabled plugin */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    start_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Marked plugin as running */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    stop_plugin: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["StopPluginRequest"];
            };
        };
        responses: {
            /** @description Marked plugin as stopped */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["PluginResponse"];
                };
            };
        };
    };
    list_sessions: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Session list retrieved */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SessionResponse"][];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    create_session: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CreateSessionRequest"];
            };
        };
        responses: {
            /** @description Session created */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SessionResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_session: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateSessionRequest"];
            };
        };
        responses: {
            /** @description Session updated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SessionResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Session not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    delete_session: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Session deleted */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["DeleteSessionResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_session_agent_history: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Session agent history retrieved */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AgentHistoryResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_session_messages: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Session messages retrieved */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MessageResponse"][];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_settings: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Full settings document */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SettingsDocumentView"];
                };
            };
            /** @description Unauthorised (admin token required) */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_setting: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                pmid: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Get a single setting property by PMID */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SettingPropertyView"];
                };
            };
            /** @description Unauthorised (admin token required) */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Setting not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_setting: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                pmid: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateSettingCommand"];
            };
        };
        responses: {
            /** @description Set or unset a setting override */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SettingPropertyView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Unauthorised (admin token required) */
            401: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Setting not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    complete_setup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["CompleteSetupRequest"];
            };
        };
        responses: {
            /** @description Setup state saved; returns updated environment status */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SetupStatusResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Internal error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    provision_setup: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Provision task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Internal error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    setup_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Current environment status */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SetupStatusResponse"];
                };
            };
            /** @description Internal error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    render_subtitle: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["RenderSubtitleRequest"];
            };
        };
        responses: {
            /** @description Subtitle file rendered */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["RenderSubtitleResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    system_diagnostics: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Read-only local diagnostics snapshot */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["SystemDiagnosticsResponse"];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    agent_diagnostics: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Recent agent thread stats + failed tool calls */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["AgentDiagnosticsResponse"];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    memory_diagnostics: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Agent memory pipeline status: phase1 counts, phase2 locks, recent runs */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["MemoryDiagnosticsResponse"];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    gpu_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Current GPU telemetry snapshot */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["GpuStatusResponse"];
                };
            };
        };
    };
    gpu_ledger: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Resident model memory ledger (diagnostics) */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["GpuLedgerResponse"];
                };
            };
        };
    };
    list_tasks: {
        parameters: {
            query?: {
                type?: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Tasks listed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskResponse"][];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description ID of the task to retrieve */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Task retrieved */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    cancel_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description ID of the task to cancel */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Task cancelled */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    restart_task: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description ID of the task to restart */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Task restarted */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Task restart conflicts with active work */
            409: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_task_result: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description ID of the task to retrieve result for */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Task result retrieved */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["TaskResultPayload"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_ui_state_batch: {
        parameters: {
            query: {
                /** @description Comma-separated UI state keys (max 32). Keys must not contain commas. */
                keys: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Batched UI state values; absent keys have null value/updatedAt */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UiStateBatchResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_ui_state: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description UI state value */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UiStateValueResponse"];
                };
            };
            /** @description UI state not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_ui_state: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                key: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["UpdateUiStateRequest"];
            };
        };
        responses: {
            /** @description Updated UI state value */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UiStateValueResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    delete_ui_state: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                key: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Deleted UI state value */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["UiStateDeleteResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    list_video_generations: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Video generation tasks listed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VideoGenerationTaskResponse"][];
                };
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    generate_video: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["VideoGenerationRequest"];
            };
        };
        responses: {
            /** @description Task accepted */
            202: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["OperationAcceptedResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_video_generation: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Video generation task ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Video generation task detail */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["VideoGenerationTaskResponse"];
                };
            };
            /** @description Task not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_video_generation_artifact: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Video generation task ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Generated MP4 bytes */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Artifact not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    get_video_generation_reference: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Video generation task ID */
                id: string;
            };
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Reference image bytes */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Reference image not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Backend error */
            500: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    workspace_state: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Configured workspace state */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceStateResponse"];
                };
            };
            /** @description Configured workspace root is invalid */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    close_workspace: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace closed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceStateResponse"];
                };
            };
        };
    };
    console_run: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceConsoleRunCommand"];
            };
        };
        responses: {
            /** @description Workspace console command output */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceConsoleOutput"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    create_directory: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceCreateDirectoryCommand"];
            };
        };
        responses: {
            /** @description Workspace directory created */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspacePathView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    read_directory: {
        parameters: {
            query?: {
                /** @description Workspace-relative directory path. Empty or omitted reads the root. */
                relativePath?: string;
                /** @description Whether to include ignored and hidden workspace directories. */
                includeIgnored?: boolean;
                /** @description Directory levels to flatten into the response (default 1, capped at 128). Use a large depth (e.g. 128) to fetch the whole tree in one bulk request; flat listing is capped at 20000 entries with truncated=true. */
                depth?: number;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace directory listing */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceDirectoryView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
            /** @description Workspace path not found */
            404: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    read_file: {
        parameters: {
            query: {
                /** @description Workspace-relative file path. */
                relativePath: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace file content */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceFileContent"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    write_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceWriteFileCommand"];
            };
        };
        responses: {
            /** @description Workspace file written */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceWriteFileView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    create_file: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceCreateFileCommand"];
            };
        };
        responses: {
            /** @description Workspace file created */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspacePathView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    git_commit: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceGitCommitCommand"];
            };
        };
        responses: {
            /** @description Workspace Git commit created */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceGitOperationView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    git_diff: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceGitDiffCommand"];
            };
        };
        responses: {
            /** @description Workspace Git path diff */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceGitDiffView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    git_discard: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceGitPathCommand"];
            };
        };
        responses: {
            /** @description Workspace Git path discarded */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceGitOperationView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    git_stage: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceGitPathCommand"];
            };
        };
        responses: {
            /** @description Workspace Git path staged */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceGitOperationView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    git_status: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace Git status */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceGitStatusView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    git_unstage: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceGitPathCommand"];
            };
        };
        responses: {
            /** @description Workspace Git path unstaged */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceGitOperationView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    open_workspace: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceOpenCommand"];
            };
        };
        responses: {
            /** @description Workspace opened */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceStateResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    delete_path: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceDeletePathCommand"];
            };
        };
        responses: {
            /** @description Workspace path deleted */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspacePathView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    rename_path: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspaceRenamePathCommand"];
            };
        };
        responses: {
            /** @description Workspace path renamed */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspacePathView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    stat_path: {
        parameters: {
            query: {
                /** @description Workspace-relative file or directory path. */
                relativePath: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace path metadata */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspacePathMetadata"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    validate_path: {
        parameters: {
            query: {
                /** @description Workspace-relative path to validate without requiring it to exist. */
                relativePath: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Validated workspace-relative path */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspacePathView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    update_plugin_preference: {
        parameters: {
            query?: never;
            header?: never;
            path: {
                /** @description Plugin manifest id. */
                plugin_id: string;
            };
            cookie?: never;
        };
        requestBody: {
            content: {
                "application/json": components["schemas"]["WorkspacePluginPreferenceUpdate"];
            };
        };
        responses: {
            /** @description Workspace plugin preference updated */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceStateResponse"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    search_files: {
        parameters: {
            query: {
                /** @description File-name search query. */
                query: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace file search results */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceFileSearchView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    search_text: {
        parameters: {
            query: {
                /** @description Text search query. */
                query: string;
            };
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace text search results */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceTextSearchView"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
    watch_workspace: {
        parameters: {
            query?: never;
            header?: never;
            path?: never;
            cookie?: never;
        };
        requestBody?: never;
        responses: {
            /** @description Workspace file-system watch stream */
            200: {
                headers: {
                    [name: string]: unknown;
                };
                content: {
                    "application/json": components["schemas"]["WorkspaceWatchEvent"];
                };
            };
            /** @description Bad request */
            400: {
                headers: {
                    [name: string]: unknown;
                };
                content?: never;
            };
        };
    };
}
