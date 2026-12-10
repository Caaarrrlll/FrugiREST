// Calls into the Rust HTTP engine (src-tauri/src/http.rs). Events arrive in batches on a
// Tauri channel; every request ends with exactly one `end` event.

import { Channel, invoke } from '@tauri-apps/api/core';

import { HttpVersion, NameValue, StreamMode } from './model';

/** A request ready to send: variables resolved, folder headers and auth applied. */
export interface SendSpec {
  method: string;
  url: string;
  headers: NameValue[];
  body?: string;
  httpVersion: HttpVersion;
  verifyTls: boolean;
  streamMode?: StreamMode;
}

export type Outcome = 'complete' | 'cancelled' | 'failed';

export type StreamEvent =
  | { kind: 'sent'; text: string }
  | {
      kind: 'head';
      status: number;
      reason: string;
      version: string;
      headers: [string, string][];
      mode: StreamMode;
      ttfbMs: number;
    }
  | { kind: 'chunk'; text: string }
  | { kind: 'item'; text: string }
  | { kind: 'sse'; event: string; data: string; id: string }
  | { kind: 'progress'; bytes: number }
  | { kind: 'end'; outcome: Outcome; error?: string; totalMs: number; bytes: number };

let nextId = 1;

/** Starts a request and returns its id for `cancelRequest`. */
export function sendRequest(spec: SendSpec, onBatch: (events: StreamEvent[]) => void): number {
  const id = nextId++;
  const channel = new Channel<StreamEvent[]>();
  channel.onmessage = onBatch;

  // The command itself returns at once; it only fails when the spec can't be read.
  invoke('send_request', { id, spec, onEvent: channel }).catch((error: unknown) => {
    onBatch([{ kind: 'end', outcome: 'failed', error: String(error), totalMs: 0, bytes: 0 }]);
  });
  return id;
}

/** Asks a running request to stop; its `end` event will say `cancelled`. */
export function cancelRequest(id: number): Promise<boolean> {
  return invoke<boolean>('cancel_request', { id });
}
