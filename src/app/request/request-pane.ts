import {
  ChangeDetectionStrategy,
  Component,
  computed,
  input,
  model,
  output,
  signal,
} from '@angular/core';

import { CodeEditor } from '../editor/code-editor';
import {
  Body,
  CONTENT_TYPES,
  HttpVersion,
  METHODS,
  NameValue,
  RawLanguage,
  Request,
  StreamMode,
} from '../model';
import { NameValueTable } from './name-value-table';

type Tab = 'headers' | 'body' | 'options';
type BodyChoice = 'none' | RawLanguage;

/** Methods whose semantics don't define a body; a body is still sent, with a warning. */
const BODY_UNUSUAL = ['GET', 'HEAD', 'DELETE', 'OPTIONS'];

@Component({
  selector: 'app-request-pane',
  imports: [CodeEditor, NameValueTable],
  templateUrl: './request-pane.html',
  styleUrl: './request-pane.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class RequestPane {
  readonly draft = model.required<Request>();
  readonly running = input(false);
  readonly send = output<void>();
  readonly cancel = output<void>();

  protected readonly tab = signal<Tab>('headers');
  protected readonly methods = METHODS;

  protected readonly enabledHeaders = computed(
    () => this.draft().headers.filter((row) => row.enabled && row.name.trim()).length,
  );

  /** Body types saved in the file that this editor can't change yet (form, multipart, file). */
  protected readonly lockedBody = computed(() => {
    const type = this.draft().body.type;
    return type === 'none' || type === 'raw' ? null : type;
  });

  protected readonly bodyChoice = computed<BodyChoice>(() => {
    const body = this.draft().body;
    return body.type === 'raw' ? body.language : 'none';
  });

  protected readonly bodyText = computed(() => {
    const body = this.draft().body;
    return body.type === 'raw' ? body.text : '';
  });

  protected readonly bodyWarning = computed(() => {
    const method = this.draft().method.trim().toUpperCase();
    return this.draft().body.type !== 'none' && BODY_UNUSUAL.includes(method)
      ? `${method} requests don't usually carry a body; some servers and proxies ignore or ` +
          `reject it. It will be sent as written.`
      : '';
  });

  protected update(change: Partial<Request>): void {
    this.draft.update((draft) => ({ ...draft, ...change }));
  }

  protected setHeaders(headers: NameValue[]): void {
    this.update({ headers });
  }

  protected setBodyChoice(choice: BodyChoice): void {
    if (choice === 'none') {
      this.update({ body: { type: 'none' } });
      return;
    }

    const body: Body = { type: 'raw', language: choice, text: this.bodyText() };
    // Add the matching Content-Type as a visible header row, unless one is already there.
    const headers = this.draft().headers;
    const hasType = headers.some((row) => row.name.trim().toLowerCase() === 'content-type');
    this.update({
      body,
      headers: hasType
        ? headers
        : [...headers, { name: 'Content-Type', value: CONTENT_TYPES[choice], enabled: true }],
    });
  }

  protected setBodyText(text: string): void {
    const body = this.draft().body;
    if (body.type === 'raw') {
      this.update({ body: { ...body, text } });
    }
  }

  protected setHttpVersion(httpVersion: string): void {
    this.update({ options: { ...this.draft().options, httpVersion: httpVersion as HttpVersion } });
  }

  protected setVerifyTls(verify: boolean): void {
    // Unset means "use the app setting" (on); only an explicit off is stored.
    this.update({ options: { ...this.draft().options, verifyTls: verify ? undefined : false } });
  }

  protected setStreamMode(mode: string): void {
    const streamMode = mode === 'auto' ? undefined : (mode as StreamMode);
    this.update({ options: { ...this.draft().options, streamMode } });
  }

  protected text(event: Event): string {
    return (event.target as HTMLInputElement | HTMLSelectElement).value;
  }

  protected checked(event: Event): boolean {
    return (event.target as HTMLInputElement).checked;
  }
}
