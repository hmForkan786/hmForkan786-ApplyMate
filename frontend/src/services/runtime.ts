import { invoke } from '@tauri-apps/api/core';

export interface RuntimeStatusResponse {
    ok: boolean;
    code: string;
    message: string;
    data: string;
}

export interface RuntimeCommandResult {
    command: 'status' | 'preflight' | 'health' | 'logs' | 'start' | 'stop';
    result: RuntimeStatusResponse;
}

async function call(command: string): Promise<RuntimeStatusResponse> {
    return invoke<RuntimeStatusResponse>(`runtime_${command}`);
}

export const runtimeService = {
    status: () => call('status'),
    preflight: () => call('preflight'),
    health: () => call('health'),
    logs: () => call('logs'),
    start: () => call('start'),
    stop: () => call('stop'),
    firstRunComplete: () => call('first_run_complete'),
};
