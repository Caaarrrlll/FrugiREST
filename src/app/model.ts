// Frontend mirror of the file formats in src-tauri/src/model.rs (see docs/file-formats.md).
// Only the parts the UI uses so far.

export interface NameValue {
  name: string;
  value: string;
  enabled: boolean;
}

export type HttpVersion = 'auto' | 'http1.1' | 'http2';
export type StreamMode = 'sse' | 'ndjson' | 'json-seq' | 'raw';
export type RawLanguage = 'json' | 'xml' | 'text';

// Form, multipart and file bodies come with the next engine step.
export type Body = { type: 'none' } | { type: 'raw'; language: RawLanguage; text: string };

export interface RequestOptions {
  httpVersion: HttpVersion;
  /** Unset uses the app setting (on). */
  verifyTls?: boolean;
  /** Unset detects the mode from the response's Content-Type. */
  streamMode?: StreamMode;
}

export interface RequestDraft {
  name: string;
  method: string;
  url: string;
  headers: NameValue[];
  body: Body;
  options: RequestOptions;
}

export const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'QUERY', 'HEAD', 'OPTIONS'];

export const CONTENT_TYPES: Record<RawLanguage, string> = {
  json: 'application/json',
  xml: 'application/xml',
  text: 'text/plain',
};

export function newRequest(): RequestDraft {
  return {
    name: 'New request',
    method: 'GET',
    url: '',
    headers: [],
    body: { type: 'none' },
    options: { httpVersion: 'auto' },
  };
}
