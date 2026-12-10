import { ChangeDetectionStrategy, Component, signal } from '@angular/core';

import { SendSpec, cancelRequest, sendRequest } from './engine';
import { RequestDraft, newRequest } from './model';
import { RequestPane } from './request/request-pane';
import { ResponsePane } from './response/response-pane';
import { ResponseState } from './response/response-state';

@Component({
  selector: 'app-root',
  imports: [RequestPane, ResponsePane],
  templateUrl: './app.html',
  styleUrl: './app.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    '(keydown.control.enter)': 'sendOrCancel()',
    '[style.--split]': 'split() + "%"',
  },
})
export class App {
  protected readonly draft = signal<RequestDraft>(newRequest());
  protected readonly response = signal<ResponseState | null>(null);
  /** Width of the request pane, in percent of the work area. */
  protected readonly split = signal(50);

  private requestId: number | null = null;

  protected sendOrCancel(): void {
    if (this.response()?.running()) {
      this.cancel();
    } else {
      this.send();
    }
  }

  protected send(): void {
    const draft = this.draft();
    if (!draft.url.trim()) {
      return;
    }
    const spec: SendSpec = {
      method: draft.method,
      url: draft.url.trim(),
      headers: draft.headers.filter((row) => row.name.trim()),
      body: draft.body.type === 'raw' ? draft.body.text : undefined,
      httpVersion: draft.options.httpVersion,
      verifyTls: draft.options.verifyTls ?? true,
      streamMode: draft.options.streamMode,
    };

    const state = new ResponseState();
    this.response.set(state);
    this.requestId = sendRequest(spec, (events) => state.apply(events));
  }

  protected cancel(): void {
    if (this.requestId !== null) {
      void cancelRequest(this.requestId);
    }
  }

  /** Drag the divider between the request and response panes. */
  protected startResize(event: PointerEvent): void {
    const divider = event.target as HTMLElement;
    const area = divider.parentElement!.getBoundingClientRect();
    divider.setPointerCapture(event.pointerId);

    const move = (moveEvent: PointerEvent) => {
      const percent = ((moveEvent.clientX - area.left) / area.width) * 100;
      this.split.set(Math.min(80, Math.max(20, percent)));
    };
    const stop = () => {
      divider.removeEventListener('pointermove', move);
      divider.removeEventListener('pointerup', stop);
    };
    divider.addEventListener('pointermove', move);
    divider.addEventListener('pointerup', stop);
  }
}
