import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  input,
  signal,
} from '@angular/core';

import { CodeEditor } from '../editor/code-editor';
import { RawLanguage } from '../model';
import { prettyText } from './highlight';
import { RawViewer } from './raw-viewer';
import { MAX_RAW, ResponseState } from './response-state';
import { StreamRows } from './stream-rows';

type Tab = 'body' | 'headers' | 'sent';

@Component({
  selector: 'app-response-pane',
  imports: [CodeEditor, RawViewer, StreamRows],
  templateUrl: './response-pane.html',
  styleUrl: './response-pane.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class ResponsePane {
  readonly state = input<ResponseState | null>(null);

  protected readonly tab = signal<Tab>('body');
  /** Pretty-printed body, when the user switched to the pretty view. */
  protected readonly pretty = signal<string | null>(null);
  /** Ticks while a request runs, for the live elapsed time. */
  protected readonly now = signal(Date.now());

  protected readonly language = computed<RawLanguage>(() => {
    const type = this.header('content-type').toLowerCase();
    if (type.includes('json')) {
      return 'json';
    }
    if (type.includes('xml')) {
      return 'xml';
    }
    return 'text';
  });

  protected readonly elapsedMs = computed(() => {
    const state = this.state();
    if (!state) {
      return 0;
    }
    return state.end()?.totalMs ?? this.now() - state.startedAt;
  });

  /** Pretty view only for a complete JSON body that was kept in full. */
  protected readonly canPretty = computed(() => {
    const state = this.state();
    return (
      !!state &&
      state.end()?.outcome === 'complete' &&
      state.head()?.mode === 'raw' &&
      this.language() === 'json' &&
      state.rawStart === 0
    );
  });

  protected readonly maxRawMb = MAX_RAW / 1024 / 1024;

  constructor() {
    // A new response starts in the raw view.
    effect(() => {
      this.state();
      this.pretty.set(null);
    });
    effect((onCleanup) => {
      if (this.state()?.running()) {
        const timer = setInterval(() => this.now.set(Date.now()), 200);
        onCleanup(() => clearInterval(timer));
      }
    });
  }

  protected togglePretty(): void {
    const state = this.state();
    if (this.pretty() !== null || !state) {
      this.pretty.set(null);
    } else {
      this.pretty.set(prettyText(state.rawText).text);
    }
  }

  protected statusClass(status: number): string {
    if (status >= 500) {
      return 'status-error';
    }
    if (status >= 400) {
      return 'status-warn';
    }
    if (status >= 300) {
      return 'status-redirect';
    }
    return 'status-ok';
  }

  protected size(bytes: number): string {
    if (bytes < 1024) {
      return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
      return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }

  protected ms(value: number): string {
    return value < 1000 ? `${value.toFixed(0)} ms` : `${(value / 1000).toFixed(2)} s`;
  }

  private header(name: string): string {
    const headers = this.state()?.head()?.headers ?? [];
    return headers.find(([key]) => key.toLowerCase() === name)?.[1] ?? '';
  }
}
