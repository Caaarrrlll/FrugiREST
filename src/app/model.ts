// Frontend mirror of the file formats in src-tauri/src/model.rs (see docs/file-formats.md).

export interface NameValue {
  name: string;
  value: string;
  enabled: boolean;
}

export type HttpVersion = 'auto' | 'http1.1' | 'http2';
export type StreamMode = 'sse' | 'ndjson' | 'json-seq' | 'raw';
export type RawLanguage = 'json' | 'xml' | 'text';

export type Body =
  | { type: 'none' }
  | { type: 'raw'; language: RawLanguage; text: string }
  | { type: 'formUrlEncoded'; fields: NameValue[] }
  | { type: 'multipart'; parts: unknown[] }
  | { type: 'file'; path: string };

export type Auth =
  | { type: 'inherit' }
  | { type: 'none' }
  | { type: 'basic'; username: string; password: string }
  | { type: 'bearer'; token: string }
  | { type: 'apiKey'; name: string; value: string; location: 'header' | 'query' };

export interface RequestOptions {
  httpVersion: HttpVersion;
  /** Unset uses the app setting (on). */
  verifyTls?: boolean;
  /** Unset detects the mode from the response's Content-Type. */
  streamMode?: StreamMode;
}

export interface Request {
  /** GUID; stays the same through renames and moves. */
  id: string;
  name: string;
  method: string;
  url: string;
  headers: NameValue[];
  body: Body;
  auth: Auth;
  options: RequestOptions;
}

export interface ControllerFile {
  schemaVersion: number;
  name: string;
  headers: NameValue[];
  auth: Auth;
  requests: Request[];
}

export interface FolderFile {
  schemaVersion: number;
  name: string;
  order: string[];
  headers: NameValue[];
  auth: Auth;
}

export interface SpaceFile {
  schemaVersion: number;
  id: string;
  name: string;
  defaultEnvironment?: string;
  globals: { key: string; secret: boolean }[];
}

// ---- What the backend returns when loading a space ----

export interface SpaceSummary {
  id: string;
  name: string;
  /** Folder of the space on disk. */
  path: string;
}

export interface FolderNode {
  kind: 'folder';
  /** Relative to the space's collections folder; empty for the root. */
  path: string;
  name: string;
  folder: FolderFile;
  children: TreeNode[];
}

export interface ControllerNode {
  kind: 'controller';
  path: string;
  controller: ControllerFile;
}

export type TreeNode = FolderNode | ControllerNode;

export interface LoadedSpace {
  path: string;
  space: SpaceFile;
  root: FolderNode;
  /** Files that could not be read; left untouched on disk. */
  problems: string[];
}

// ---- Defaults ----

export const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'QUERY', 'HEAD', 'OPTIONS'];

export const CONTENT_TYPES: Record<RawLanguage, string> = {
  json: 'application/json',
  xml: 'application/xml',
  text: 'text/plain',
};

export function newRequest(name = 'New request'): Request {
  return {
    id: crypto.randomUUID(),
    name,
    method: 'GET',
    url: '',
    headers: [],
    body: { type: 'none' },
    auth: { type: 'inherit' },
    options: { httpVersion: 'auto' },
  };
}

/** A deep copy with a new id, for "duplicate". */
export function copyRequest(request: Request, name: string): Request {
  return { ...structuredClone(request), id: crypto.randomUUID(), name };
}
