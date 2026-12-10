// Calls into the Rust space commands (src-tauri/src/lib.rs, src-tauri/src/spaces.rs).
// Item paths are relative to the space's collections folder, with `/`.

import { invoke } from '@tauri-apps/api/core';

import { ControllerFile, FolderFile, LoadedSpace, SpaceSummary } from './model';

export interface SpaceList {
  spacesFolder: string;
  spaces: SpaceSummary[];
  lastSpace?: string;
}

export const spacesApi = {
  list: () => invoke<SpaceList>('list_spaces'),
  create: (name: string) => invoke<SpaceSummary>('create_space', { name }),
  rename: (path: string, name: string) => invoke<SpaceSummary>('rename_space', { path, name }),
  remove: (path: string) => invoke<void>('delete_space', { path }),
  open: (path: string) => invoke<LoadedSpace>('open_space', { path }),

  saveController: (spacePath: string, path: string, controller: ControllerFile) =>
    invoke<void>('save_controller', { spacePath, path, controller }),
  saveFolder: (spacePath: string, path: string, folder: FolderFile) =>
    invoke<void>('save_folder', { spacePath, path, folder }),
  createController: (spacePath: string, folder: string, name: string) =>
    invoke<string>('create_controller', { spacePath, folder, name }),
  createFolder: (spacePath: string, parent: string, name: string) =>
    invoke<string>('create_folder', { spacePath, parent, name }),
  renameItem: (spacePath: string, path: string, name: string) =>
    invoke<string>('rename_item', { spacePath, path, name }),
  moveItem: (spacePath: string, path: string, toFolder: string) =>
    invoke<string>('move_item', { spacePath, path, toFolder }),
  deleteItem: (spacePath: string, path: string) =>
    invoke<void>('delete_item', { spacePath, path }),
};
