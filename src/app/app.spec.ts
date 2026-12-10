import { TestBed } from '@angular/core/testing';

import { App } from './app';
import { Workspace } from './workspace';

describe('App', () => {
  beforeEach(async () => {
    // No Tauri backend in unit tests: start with no spaces.
    const workspace = new Workspace();
    workspace.start = async () => workspace.loaded.set(true);

    await TestBed.configureTestingModule({
      imports: [App],
      providers: [{ provide: Workspace, useValue: workspace }],
    }).compileComponents();
  });

  it('offers to create a space when there is none', async () => {
    const fixture = TestBed.createComponent(App);
    await fixture.whenStable();
    const element = fixture.nativeElement as HTMLElement;

    expect(element.textContent).toContain('Welcome to FrugiREST');
    expect(element.querySelector('button.primary')?.textContent).toContain('Create a space');
  });
});
