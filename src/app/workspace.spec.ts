import { ControllerFile, FolderFile, LoadedSpace, NameValue, Request, newRequest } from './model';
import { Workspace, controllers } from './workspace';

function header(name: string): NameValue {
  return { name, value: '1', enabled: true };
}

function folderFile(headers: NameValue[] = []): FolderFile {
  return { schemaVersion: 1, name: '', order: [], headers, auth: { type: 'inherit' } };
}

function controller(name: string, requests: Request[], headers: NameValue[] = []): ControllerFile {
  return { schemaVersion: 1, name, headers, auth: { type: 'inherit' }, requests };
}

/** Root (X-Root) > Admin (X-Admin) > Users.json (X-Controller), plus Folders.json at the root. */
function space(): { loaded: LoadedSpace; list: Request; create: Request; users: Request } {
  const list = { ...newRequest('List'), headers: [header('X-Request')] };
  const create = newRequest('Create');
  const users = newRequest('Users');
  const loaded: LoadedSpace = {
    path: 'C:/spaces/Docs',
    space: { schemaVersion: 1, id: 'space-id', name: 'Docs', globals: [] },
    problems: [],
    root: {
      kind: 'folder',
      path: '',
      name: '',
      folder: folderFile([header('X-Root')]),
      children: [
        {
          kind: 'controller',
          path: 'Folders.json',
          controller: controller('Folders', [list, create]),
        },
        {
          kind: 'folder',
          path: 'Admin',
          name: 'Admin',
          folder: folderFile([header('X-Admin')]),
          children: [
            {
              kind: 'controller',
              path: 'Admin/Users.json',
              controller: controller('Users', [users], [header('X-Controller')]),
            },
          ],
        },
      ],
    },
  };
  return { loaded, list, create, users };
}

function names(workspace: Workspace, path: string): string[] {
  return workspace.controllerAt(path)!.controller.requests.map((request) => request.name);
}

describe('Workspace', () => {
  it('finds the selected request and its controller', () => {
    const { loaded, users } = space();
    const workspace = new Workspace();
    workspace.space.set(loaded);
    workspace.selectedId.set(users.id);

    expect(workspace.selected()?.controller.path).toBe('Admin/Users.json');
    expect(workspace.selected()?.request.name).toBe('Users');
  });

  it('sends folder headers outermost first, then controller, then request', () => {
    const { loaded, list, users } = space();
    const workspace = new Workspace();
    workspace.space.set(loaded);

    const usersHeaders = workspace.headersFor({ ...users, headers: [header('X-Request')] });
    expect(usersHeaders.map((row) => row.name)).toEqual([
      'X-Root',
      'X-Admin',
      'X-Controller',
      'X-Request',
    ]);
    expect(workspace.headersFor(list).map((row) => row.name)).toEqual(['X-Root', 'X-Request']);
  });

  it('moves requests within and between controllers', () => {
    const { loaded, list, create, users } = space();
    const workspace = new Workspace();
    workspace.space.set(loaded);

    workspace.moveRequest(create.id, 'Folders.json', list.id);
    expect(names(workspace, 'Folders.json')).toEqual(['Create', 'List']);

    workspace.moveRequest(list.id, 'Admin/Users.json', null);
    expect(names(workspace, 'Folders.json')).toEqual(['Create']);
    expect(names(workspace, 'Admin/Users.json')).toEqual(['Users', 'List']);

    workspace.moveRequest(create.id, 'Admin/Users.json', users.id);
    expect(names(workspace, 'Admin/Users.json')).toEqual(['Create', 'Users', 'List']);
  });

  it('duplicates a request right after it with a new id and selects it', () => {
    const { loaded, list } = space();
    const workspace = new Workspace();
    workspace.space.set(loaded);

    workspace.duplicateRequest(list.id);
    const requests = workspace.controllerAt('Folders.json')!.controller.requests;
    expect(requests.map((request) => request.name)).toEqual(['List', 'List copy', 'Create']);
    expect(requests[1].id).not.toBe(list.id);
    expect(workspace.selectedId()).toBe(requests[1].id);
    expect(controllers(loaded.root).length).toBe(2);
  });
});
