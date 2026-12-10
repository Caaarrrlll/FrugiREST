// Turns engine event batches into what the response pane shows. Memory stays bounded for
// endless streams: raw text keeps its last MAX_RAW characters, the row view its last MAX_ROWS.

import { computed, signal } from '@angular/core';

import { Outcome, StreamEvent } from '../engine';
import { StreamMode } from '../model';

export const MAX_RAW = 4 * 1024 * 1024;
export const MAX_ROWS = 1000;
/** Raw text is trimmed only once it is this far over the cap, so trimming stays rare. */
const RAW_SLACK = 1024 * 1024;

export interface ResponseHead {
  status: number;
  reason: string;
  version: string;
  headers: [string, string][];
  mode: StreamMode;
  ttfbMs: number;
}

export interface ResponseEnd {
  outcome: Outcome;
  error?: string;
  totalMs: number;
  bytes: number;
}

/** One SSE event or NDJSON / JSON-seq record. */
export interface StreamRow {
  /** 1-based number of the row in the whole stream. */
  n: number;
  /** Local time the batch arrived, HH:MM:SS.mmm. */
  time: string;
  /** SSE event name and id; empty for records. */
  label: string;
  text: string;
}

export class ResponseState {
  readonly sent = signal('');
  readonly head = signal<ResponseHead | null>(null);
  readonly end = signal<ResponseEnd | null>(null);
  readonly bytes = signal(0);
  readonly rows = signal<StreamRow[]>([]);
  readonly rowCount = signal(0);
  /** Bumped whenever raw text changes; read `rawText` and `rawStart` after it. */
  readonly rawVersion = signal(0);

  readonly running = computed(() => this.end() === null);

  /** The kept window of the raw body. */
  rawText = '';
  /** Offset of `rawText` in the whole body (characters dropped from the start). */
  rawStart = 0;

  readonly startedAt = Date.now();

  apply(events: StreamEvent[]): void {
    const time = clockTime(new Date());
    const newRows: StreamRow[] = [];
    let raw = '';

    for (const event of events) {
      switch (event.kind) {
        case 'sent':
          this.sent.update((text) => text + event.text);
          break;
        case 'head':
          this.head.set({
            status: event.status,
            reason: event.reason,
            version: event.version,
            headers: event.headers,
            mode: event.mode,
            ttfbMs: event.ttfbMs,
          });
          break;
        case 'chunk':
          raw += event.text;
          break;
        case 'item':
          newRows.push({ n: 0, time, label: '', text: event.text });
          break;
        case 'sse':
          newRows.push({
            n: 0,
            time,
            label: event.id ? `${event.event} id=${event.id}` : event.event,
            text: event.data,
          });
          break;
        case 'progress':
          this.bytes.set(event.bytes);
          break;
        case 'end':
          this.bytes.set(event.bytes);
          this.end.set({
            outcome: event.outcome,
            error: event.error,
            totalMs: event.totalMs,
            bytes: event.bytes,
          });
          break;
      }
    }

    if (raw) {
      this.appendRaw(raw);
    }
    if (newRows.length > 0) {
      this.appendRows(newRows);
    }
  }

  private appendRaw(text: string): void {
    this.rawText += text;
    if (this.rawText.length > MAX_RAW + RAW_SLACK) {
      const drop = this.rawText.length - MAX_RAW;
      this.rawText = this.rawText.slice(drop);
      this.rawStart += drop;
    }
    this.rawVersion.update((version) => version + 1);
  }

  private appendRows(newRows: StreamRow[]): void {
    let n = this.rowCount();
    for (const row of newRows) {
      row.n = ++n;
    }
    this.rowCount.set(n);
    this.rows.update((rows) => {
      const all = rows.concat(newRows);
      return all.length > MAX_ROWS ? all.slice(all.length - MAX_ROWS) : all;
    });
  }
}

function clockTime(date: Date): string {
  const pad = (value: number, size = 2) => String(value).padStart(size, '0');
  return (
    `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}` +
    `.${pad(date.getMilliseconds(), 3)}`
  );
}
