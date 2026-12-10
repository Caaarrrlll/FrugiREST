// The collection tree of the open space: folders, controllers and their requests, as one flat
// list of rows. Inline rename, hover actions, and drag and drop to reorder or move.

import { ChangeDetectionStrategy, Component, computed, inject, signal } from '@angular/core';

import { Autofocus } from '../autofocus';
import { FolderNode } from '../model';
import { Workspace, parentPart } from '../workspace';

type RowKind = 'folder' | 'controller' | 'request';

interface Row {
  kind: RowKind;
  depth: number;
  /** Item path; for a request, its controller's path. */
  path: string;
  /** Request id, for request rows. */
  id: string;
  name: string;
  method: string;
  collapsed: boolean;
}

@Component({
  selector: 'app-sidebar',
  imports: [Autofocus],
  templateUrl: './sidebar.html',
  styleUrl: './sidebar.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class Sidebar {
  protected readonly workspace = inject(Workspace);

  /** Folder and controller paths the user has collapsed. */
  protected readonly collapsed = signal(new Set<string>());
  /** Key (`path` or request id) of the row being renamed. */
  protected readonly renaming = signal<string | null>(null);
  protected readonly dropTarget = signal<string | null>(null);
  private dragging: Row | null = null;

  protected readonly rows = computed(() => {
    const space = this.workspace.space();
    const rows: Row[] = [];
    if (space) {
      this.addRows(space.root, 0, rows);
    }
    return rows;
  });

  protected key(row: Row): string {
    return row.kind === 'request' ? row.id : row.path;
  }

  private addRows(folder: FolderNode, depth: number, rows: Row[]): void {
    const collapsed = this.collapsed();
    for (const child of folder.children) {
      const closed = collapsed.has(child.path);
      if (child.kind === 'folder') {
        rows.push(makeRow('folder', depth, child.path, '', child.name, '', closed));
        if (!closed) {
          this.addRows(child, depth + 1, rows);
        }
      } else {
        rows.push(makeRow('controller', depth, child.path, '', child.controller.name, '', closed));
        if (!closed) {
          for (const request of child.controller.requests) {
            rows.push(
              makeRow('request', depth + 1, child.path, request.id, request.name, request.method, false),
            );
          }
        }
      }
    }
  }

  // ---- Clicks and actions ----

  protected activate(row: Row): void {
    if (row.kind === 'request') {
      this.workspace.selectedId.set(row.id);
    } else {
      this.collapsed.update((set) => {
        const next = new Set(set);
        if (next.has(row.path)) {
          next.delete(row.path);
        } else {
          next.add(row.path);
        }
        return next;
      });
    }
  }

  protected async addController(folder: string): Promise<void> {
    const path = await this.workspace.addController(folder);
    if (path) {
      this.renaming.set(path);
    }
  }

  protected async addFolder(parent: string): Promise<void> {
    const path = await this.workspace.addFolder(parent);
    if (path) {
      this.renaming.set(path);
    }
  }

  protected addRequest(row: Row): void {
    this.workspace.addRequest(row.path);
    const id = this.workspace.selectedId();
    if (id) {
      this.renaming.set(id);
    }
  }

  protected duplicate(row: Row): void {
    switch (row.kind) {
      case 'request':
        this.workspace.duplicateRequest(row.id);
        break;
      case 'controller':
        void this.workspace.duplicateController(row.path);
        break;
      case 'folder':
        void this.workspace.duplicateFolder(row.path);
        break;
    }
  }

  protected remove(row: Row): void {
    const what = row.kind === 'request' ? 'request' : row.kind;
    const extra = row.kind === 'request' ? '' : ' It goes to the recycle bin.';
    if (!confirm(`Delete the ${what} "${row.name}"?${extra}`)) {
      return;
    }
    if (row.kind === 'request') {
      this.workspace.deleteRequest(row.id);
    } else {
      void this.workspace.deleteItem(row.path);
    }
  }

  protected finishRename(row: Row, event: Event): void {
    if (this.renaming() !== this.key(row)) {
      return; // already finished (Enter, then blur)
    }
    this.renaming.set(null);
    const name = (event.target as HTMLInputElement).value.trim();
    if (!name || name === row.name) {
      return;
    }
    if (row.kind === 'request') {
      const requests = this.workspace.controllerAt(row.path)?.controller.requests ?? [];
      const request = requests.find((item) => item.id === row.id);
      if (request) {
        this.workspace.updateRequest({ ...request, name });
      }
    } else {
      void this.workspace.renameItem(row.path, name);
    }
  }

  protected renameKey(event: KeyboardEvent): void {
    if (event.key === 'Enter') {
      (event.target as HTMLInputElement).blur();
    } else if (event.key === 'Escape') {
      this.renaming.set(null);
    }
  }

  // ---- Drag and drop ----

  protected dragStart(row: Row, event: DragEvent): void {
    this.dragging = row;
    event.dataTransfer?.setData('text/plain', row.name);
  }

  protected dragOver(row: Row | null, event: DragEvent): void {
    if (this.dragging && this.canDrop(this.dragging, row)) {
      event.preventDefault();
      event.stopPropagation();
      this.dropTarget.set(row ? this.key(row) : '');
    }
  }

  protected dragEnd(): void {
    this.dragging = null;
    this.dropTarget.set(null);
  }

  /** Drop on a row, or on the empty space below the tree (`row` null: the root). */
  protected async drop(row: Row | null, event: DragEvent): Promise<void> {
    const dragged = this.dragging;
    this.dragEnd();
    if (!dragged || !this.canDrop(dragged, row)) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();

    if (dragged.kind === 'request') {
      // Onto a request: before it. Onto a controller: at its end.
      this.workspace.moveRequest(dragged.id, row!.path, row!.kind === 'request' ? row!.id : null);
      return;
    }

    if (row === null) {
      await this.moveInto(dragged.path, '');
    } else if (row.kind === 'folder' && !this.upperThird(event)) {
      await this.moveInto(dragged.path, row.path);
    } else {
      // Before the target, in the target's folder.
      const path = await this.moveInto(dragged.path, parentPart(row.path));
      if (path) {
        await this.workspace.reorder(path, row.path);
      }
    }
  }

  private async moveInto(path: string, folder: string): Promise<string | null> {
    return parentPart(path) === folder ? path : this.workspace.moveItem(path, folder);
  }

  private canDrop(dragged: Row, target: Row | null): boolean {
    if (dragged.kind === 'request') {
      return !!target && target.kind !== 'folder' && !(target.kind === 'request' && target.id === dragged.id);
    }
    if (!target) {
      return true;
    }
    if (target.kind === 'request' || target.path === dragged.path) {
      return false;
    }
    // A folder can't go into itself or below itself.
    return !target.path.startsWith(`${dragged.path}/`);
  }

  private upperThird(event: DragEvent): boolean {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return event.clientY < box.top + box.height / 3;
  }
}

function makeRow(
  kind: RowKind,
  depth: number,
  path: string,
  id: string,
  name: string,
  method: string,
  collapsed: boolean,
): Row {
  return { kind, depth, path, id, name, method, collapsed };
}
