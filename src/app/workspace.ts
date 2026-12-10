// The open space and everything done to it. Request edits change the space in memory and are
// saved to their controller file after a short pause. Structural changes (create, rename,
// move, delete) go to the backend and the space is reloaded, so the tree always matches disk.

import { Injectable, computed, signal } from '@angular/core';

import {
  ControllerNode,
  FolderNode,
  LoadedSpace,
  NameValue,
  Request,
  SpaceSummary,
  TreeNode,
  copyRequest,
  newRequest,
} from './model';
import { spacesApi } from './spaces';

/** Pause after the last edit before a controller file is written. */
const SAVE_DELAY_MS = 500;

@Injectable({ providedIn: 'root' })
export class Workspace {
  readonly spaces = signal<SpaceSummary[]>([]);
  readonly spacesFolder = signal('');
  readonly space = signal<LoadedSpace | null>(null);
  /** Id of the request open in the editor. */
  readonly selectedId = signal<string | null>(null);
  /** Last error from the backend, shown until dismissed. */
  readonly error = signal<string | null>(null);
  readonly loaded = signal(false);

  readonly selected = computed(() => {
    const space = this.space();
    const id = this.selectedId();
    if (!space || !id) {
      return null;
    }
    for (const node of controllers(space.root)) {
      const request = node.controller.requests.find((item) => item.id === id);
      if (request) {
        return { controller: node, request };
      }
    }
    return null;
  });

  private readonly pendingSaves = new Map<string, ReturnType<typeof setTimeout>>();

  // ---- Spaces ----

  /** Lists the spaces and reopens the last one. */
  async start(): Promise<void> {
    await this.run(async () => {
      const list = await spacesApi.list();
      this.spaces.set(list.spaces);
      this.spacesFolder.set(list.spacesFolder);
      const last = list.spaces.find((space) => space.path === list.lastSpace) ?? list.spaces[0];
      if (last) {
        await this.openSpace(last.path);
      }
    });
    this.loaded.set(true);
  }

  async openSpace(path: string): Promise<void> {
    await this.flushSaves();
    await this.run(async () => {
      const loaded = await spacesApi.open(path);
      if (this.space()?.path !== loaded.path) {
        this.selectedId.set(firstRequestId(loaded.root));
      }
      this.space.set(loaded);
    });
  }

  async createSpace(name: string): Promise<void> {
    await this.run(async () => {
      const created = await spacesApi.create(name);
      await this.refreshSpaces();
      await this.openSpace(created.path);
    });
  }

  async renameSpace(name: string): Promise<void> {
    const space = this.space();
    if (!space || !name.trim() || name === space.space.name) {
      return;
    }
    await this.flushSaves();
    await this.run(async () => {
      const renamed = await spacesApi.rename(space.path, name);
      await this.refreshSpaces();
      await this.openSpace(renamed.path);
    });
  }

  /** Moves the open space to the recycle bin and opens another one. */
  async deleteSpace(): Promise<void> {
    const space = this.space();
    if (!space) {
      return;
    }
    await this.flushSaves();
    await this.run(async () => {
      await spacesApi.remove(space.path);
      this.space.set(null);
      this.selectedId.set(null);
      await this.refreshSpaces();
      const next = this.spaces()[0];
      if (next) {
        await this.openSpace(next.path);
      }
    });
  }

  private async refreshSpaces(): Promise<void> {
    const list = await spacesApi.list();
    this.spaces.set(list.spaces);
  }

  // ---- Requests (saved to their controller file) ----

  /** Applies an edit to a request and saves its controller shortly after. */
  updateRequest(request: Request): void {
    const node = this.controllerOf(request.id);
    if (!node) {
      return;
    }
    const index = node.controller.requests.findIndex((item) => item.id === request.id);
    node.controller.requests[index] = request;
    this.changed(node);
  }

  addRequest(controllerPath: string): void {
    const node = this.controllerAt(controllerPath);
    if (node) {
      const request = newRequest();
      node.controller.requests.push(request);
      this.changed(node);
      this.selectedId.set(request.id);
    }
  }

  duplicateRequest(id: string): void {
    const node = this.controllerOf(id);
    if (!node) {
      return;
    }
    const requests = node.controller.requests;
    const index = requests.findIndex((item) => item.id === id);
    const copy = copyRequest(requests[index], `${requests[index].name} copy`);
    requests.splice(index + 1, 0, copy);
    this.changed(node);
    this.selectedId.set(copy.id);
  }

  deleteRequest(id: string): void {
    const node = this.controllerOf(id);
    if (!node) {
      return;
    }
    node.controller.requests = node.controller.requests.filter((item) => item.id !== id);
    if (this.selectedId() === id) {
      this.selectedId.set(null);
    }
    this.changed(node);
  }

  /** Moves a request before `beforeId`, or to the end of `toController` when null. */
  moveRequest(id: string, toController: string, beforeId: string | null): void {
    const from = this.controllerOf(id);
    const to = this.controllerAt(toController);
    if (!from || !to || id === beforeId) {
      return;
    }
    const request = from.controller.requests.find((item) => item.id === id)!;
    from.controller.requests = from.controller.requests.filter((item) => item.id !== id);
    const index = beforeId ? to.controller.requests.findIndex((item) => item.id === beforeId) : -1;
    to.controller.requests.splice(index < 0 ? to.controller.requests.length : index, 0, request);
    this.changed(from);
    if (to !== from) {
      this.changed(to);
    }
  }

  /** Headers sent with a request: root folder, then each folder down, controller, request. */
  headersFor(request: Request): NameValue[] {
    const space = this.space();
    const node = this.controllerOf(request.id);
    if (!space || !node) {
      return request.headers;
    }
    const headers: NameValue[] = [];
    let folder: FolderNode | undefined = space.root;
    headers.push(...folder.folder.headers);
    for (const part of parentParts(node.path)) {
      folder = folder?.children.find(
        (child): child is FolderNode => child.kind === 'folder' && lastPart(child.path) === part,
      );
      headers.push(...(folder?.folder.headers ?? []));
    }
    headers.push(...node.controller.headers, ...request.headers);
    return headers;
  }

  // ---- Controllers and folders (backend, then reload) ----

  async addController(folder: string, name = 'New controller'): Promise<string | null> {
    return this.structural((spacePath) => spacesApi.createController(spacePath, folder, name));
  }

  async addFolder(parent: string, name = 'New folder'): Promise<string | null> {
    return this.structural((spacePath) => spacesApi.createFolder(spacePath, parent, name));
  }

  async renameItem(path: string, name: string): Promise<void> {
    await this.structural((spacePath) => spacesApi.renameItem(spacePath, path, name));
  }

  /** Moves a controller or folder into another folder; returns its new path. */
  async moveItem(path: string, toFolder: string): Promise<string | null> {
    return this.structural((spacePath) => spacesApi.moveItem(spacePath, path, toFolder));
  }

  async deleteItem(path: string): Promise<void> {
    await this.structural((spacePath) => spacesApi.deleteItem(spacePath, path));
  }

  /** Puts `path` before `beforePath` among its folder's children (null: at the end). */
  async reorder(path: string, beforePath: string | null): Promise<void> {
    const folder = this.folderAt(parentPart(path));
    if (!folder || path === beforePath) {
      return;
    }
    const names = folder.children.map((child) => lastPart(child.path)).filter((name) => name !== lastPart(path));
    const index = beforePath ? names.indexOf(lastPart(beforePath)) : -1;
    names.splice(index < 0 ? names.length : index, 0, lastPart(path));
    const updated = { ...folder.folder, order: names };
    await this.structural((spacePath) => spacesApi.saveFolder(spacePath, folder.path, updated));
  }

  async duplicateController(path: string): Promise<void> {
    const node = this.controllerAt(path);
    if (!node) {
      return;
    }
    await this.structural(async (spacePath) => {
      await copyController(spacePath, node, parentPart(path), `${node.controller.name} copy`);
    });
  }

  async duplicateFolder(path: string): Promise<void> {
    const folder = this.folderAt(path);
    if (!folder) {
      return;
    }
    await this.structural(async (spacePath) => {
      await copyFolder(spacePath, folder, parentPart(path), `${folder.name} copy`);
    });
  }

  // ---- Helpers ----

  controllerAt(path: string): ControllerNode | undefined {
    const space = this.space();
    return space ? controllers(space.root).find((node) => node.path === path) : undefined;
  }

  folderAt(path: string): FolderNode | undefined {
    const space = this.space();
    return space ? folders(space.root).find((node) => node.path === path) : undefined;
  }

  private controllerOf(requestId: string): ControllerNode | undefined {
    const space = this.space();
    return space
      ? controllers(space.root).find((node) =>
          node.controller.requests.some((item) => item.id === requestId),
        )
      : undefined;
  }

  /** Marks a controller as edited: refreshes the view and schedules its save. */
  private changed(node: ControllerNode): void {
    const space = this.space();
    if (!space) {
      return;
    }
    this.space.set({ ...space });

    clearTimeout(this.pendingSaves.get(node.path));
    this.pendingSaves.set(
      node.path,
      setTimeout(() => void this.save(space.path, node), SAVE_DELAY_MS),
    );
  }

  private async save(spacePath: string, node: ControllerNode): Promise<void> {
    this.pendingSaves.delete(node.path);
    await this.run(() => spacesApi.saveController(spacePath, node.path, node.controller));
  }

  /** Writes every pending edit now (before paths can change, or the space closes). */
  async flushSaves(): Promise<void> {
    const space = this.space();
    const paths = [...this.pendingSaves.keys()];
    for (const path of paths) {
      clearTimeout(this.pendingSaves.get(path));
      const node = this.controllerAt(path);
      if (space && node) {
        await this.save(space.path, node);
      }
    }
    this.pendingSaves.clear();
  }

  /** Runs a backend change on the open space, then reloads it. */
  private async structural<T>(change: (spacePath: string) => Promise<T>): Promise<T | null> {
    const space = this.space();
    if (!space) {
      return null;
    }
    await this.flushSaves();
    let result: T | null = null;
    await this.run(async () => {
      result = await change(space.path);
    });
    await this.openSpace(space.path);
    return result;
  }

  private async run(action: () => Promise<unknown>): Promise<void> {
    try {
      await action();
    } catch (error) {
      this.error.set(String(error));
    }
  }
}

// ---- Tree walking ----

export function controllers(folder: FolderNode): ControllerNode[] {
  return folder.children.flatMap((child) =>
    child.kind === 'controller' ? [child] : controllers(child),
  );
}

export function folders(folder: FolderNode): FolderNode[] {
  return [
    folder,
    ...folder.children.flatMap((child: TreeNode) => (child.kind === 'folder' ? folders(child) : [])),
  ];
}

function firstRequestId(root: FolderNode): string | null {
  return controllers(root).find((node) => node.controller.requests.length)?.controller.requests[0].id ?? null;
}

export function lastPart(path: string): string {
  return path.slice(path.lastIndexOf('/') + 1);
}

export function parentPart(path: string): string {
  const slash = path.lastIndexOf('/');
  return slash < 0 ? '' : path.slice(0, slash);
}

/** Folder names from the root down to a controller's folder. */
function parentParts(path: string): string[] {
  const parent = parentPart(path);
  return parent ? parent.split('/') : [];
}

async function copyController(
  spacePath: string,
  node: ControllerNode,
  folder: string,
  name: string,
): Promise<void> {
  const path = await spacesApi.createController(spacePath, folder, name);
  await spacesApi.saveController(spacePath, path, {
    ...structuredClone(node.controller),
    name,
    requests: node.controller.requests.map((request) => copyRequest(request, request.name)),
  });
}

async function copyFolder(
  spacePath: string,
  folder: FolderNode,
  parent: string,
  name: string,
): Promise<void> {
  const path = await spacesApi.createFolder(spacePath, parent, name);
  // The new folder.json gets children appended in creation order, which keeps the order.
  await spacesApi.saveFolder(spacePath, path, {
    ...structuredClone(folder.folder),
    name,
    order: [],
  });
  for (const child of folder.children) {
    if (child.kind === 'controller') {
      await copyController(spacePath, child, path, child.controller.name);
    } else {
      await copyFolder(spacePath, child, path, child.name);
    }
  }
}
