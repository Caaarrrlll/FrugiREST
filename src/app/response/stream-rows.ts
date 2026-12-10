// SSE events and NDJSON / JSON-seq records as rows. Clicking a row opens its payload below the
// row info, pretty-printed and highlighted, with a copy button.

import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  afterRenderEffect,
  input,
  signal,
  viewChild,
} from '@angular/core';

import { Span, highlightJson, prettyText } from './highlight';
import { StreamRow } from './response-state';

/** Longest preview shown on a closed row; the full text is in the opened view. */
const PREVIEW = 300;

interface OpenRow {
  text: string;
  spans: Span[] | null;
}

@Component({
  selector: 'app-stream-rows',
  templateUrl: './stream-rows.html',
  styleUrl: './stream-rows.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class StreamRows {
  readonly rows = input.required<StreamRow[]>();
  readonly running = input(false);

  protected readonly open = signal(new Map<number, OpenRow>());
  protected readonly copied = signal<number | null>(null);

  private readonly list = viewChild.required<ElementRef<HTMLElement>>('list');
  private follow = true;

  constructor() {
    // Keep following the newest row while the user stays at the bottom.
    afterRenderEffect(() => {
      this.rows();
      if (this.follow && this.running()) {
        const element = this.list().nativeElement;
        element.scrollTop = element.scrollHeight;
      }
    });
  }

  protected preview(text: string): string {
    return text.length > PREVIEW ? text.slice(0, PREVIEW) + '…' : text;
  }

  protected toggle(row: StreamRow): void {
    this.open.update((open) => {
      const next = new Map(open);
      if (next.has(row.n)) {
        next.delete(row.n);
      } else {
        const pretty = prettyText(row.text);
        next.set(row.n, {
          text: pretty.text,
          spans: pretty.json ? highlightJson(pretty.text) : null,
        });
      }
      return next;
    });
  }

  protected async copy(n: number, text: string): Promise<void> {
    await navigator.clipboard.writeText(text);
    this.copied.set(n);
    setTimeout(() => {
      if (this.copied() === n) {
        this.copied.set(null);
      }
    }, 1200);
  }

  protected onScroll(): void {
    const element = this.list().nativeElement;
    this.follow = element.scrollHeight - element.scrollTop - element.clientHeight < 8;
  }
}
