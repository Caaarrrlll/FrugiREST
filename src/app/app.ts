import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';

import { Autofocus } from './autofocus';
import { SendSpec, cancelRequest, sendRequest } from './engine';
import { Request } from './model';
import { RequestPane } from './request/request-pane';
import { ResponsePane } from './response/response-pane';
import { ResponseState } from './response/response-state';
import { Sidebar } from './sidebar/sidebar';
import { Workspace } from './workspace';

const NEW_SPACE = '__new__';

@Component({
  selector: 'app-root',
  imports: [Autofocus, RequestPane, ResponsePane, Sidebar],
  templateUrl: './app.html',
  styleUrl: './app.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    '(keydown.control.enter)': 'sendOrCancel()',
    '[style.--split]': 'split() + "%"',
  },
})
export class App {
  protected readonly workspace = inject(Workspace);
  protected readonly newSpace = NEW_SPACE;

  /** Width of the request pane, in percent of the work area. */
  protected readonly split = signal(50);
  protected readonly renamingSpace = signal(false);

  /** Last response of each request, kept while the app runs. */
  private readonly responses = signal(new Map<string, ResponseState>());
  private readonly running = new Map<string, number>();

  protected readonly response = computed(() => {
    const id = this.workspace.selectedId();
    return id ? (this.responses().get(id) ?? null) : null;
  });

  constructor() {
    void this.workspace.start();
  }

  // ---- Spaces ----

  protected async pickSpace(event: Event): Promise<void> {
    const select = event.target as HTMLSelectElement;
    if (select.value === NEW_SPACE) {
      await this.workspace.createSpace('New space');
      this.renamingSpace.set(true);
    } else {
      await this.workspace.openSpace(select.value);
    }
    select.value = this.workspace.space()?.path ?? '';
  }

  protected async createFirstSpace(): Promise<void> {
    await this.workspace.createSpace('My space');
    this.renamingSpace.set(true);
  }

  protected finishSpaceRename(event: Event): void {
    if (!this.renamingSpace()) {
      return;
    }
    this.renamingSpace.set(false);
    void this.workspace.renameSpace((event.target as HTMLInputElement).value.trim());
  }

  protected spaceRenameKey(event: KeyboardEvent): void {
    if (event.key === 'Enter') {
      (event.target as HTMLInputElement).blur();
    } else if (event.key === 'Escape') {
      this.renamingSpace.set(false);
    }
  }

  protected deleteSpace(): void {
    const name = this.workspace.space()?.space.name;
    if (name && confirm(`Delete the space "${name}"? Its folder goes to the recycle bin.`)) {
      void this.workspace.deleteSpace();
    }
  }

  // ---- Sending ----

  protected sendOrCancel(): void {
    if (this.response()?.running()) {
      this.cancel();
    } else {
      this.send();
    }
  }

  protected send(): void {
    const request = this.workspace.selected()?.request;
    if (!request?.url.trim()) {
      return;
    }

    const state = new ResponseState();
    this.responses.update((responses) => new Map(responses).set(request.id, state));

    const body = bodyText(request);
    if (body === undefined && request.body.type !== 'none') {
      state.apply([
        {
          kind: 'end',
          outcome: 'failed',
          error: `Sending a ${request.body.type} body isn't supported yet.`,
          totalMs: 0,
          bytes: 0,
        },
      ]);
      return;
    }

    const spec: SendSpec = {
      method: request.method,
      url: request.url.trim(),
      headers: this.workspace.headersFor(request).filter((row) => row.name.trim()),
      body,
      httpVersion: request.options.httpVersion,
      verifyTls: request.options.verifyTls ?? true,
      streamMode: request.options.streamMode,
    };
    this.running.set(request.id, sendRequest(spec, (events) => state.apply(events)));
  }

  protected cancel(): void {
    const id = this.workspace.selectedId();
    const requestId = id ? this.running.get(id) : undefined;
    if (requestId !== undefined) {
      void cancelRequest(requestId);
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

/** The body text to send, or undefined for none (or a type that can't be sent yet). */
function bodyText(request: Request): string | undefined {
  const body = request.body;
  switch (body.type) {
    case 'raw':
      return body.text;
    case 'formUrlEncoded':
      return new URLSearchParams(
        body.fields.filter((field) => field.enabled).map((field) => [field.name, field.value]),
      ).toString();
    default:
      return undefined;
  }
}
