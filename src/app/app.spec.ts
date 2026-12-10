import { TestBed } from '@angular/core/testing';
import { App } from './app';

describe('App', () => {
  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [App],
    }).compileComponents();
  });

  it('shows the request line and an empty response pane', async () => {
    const fixture = TestBed.createComponent(App);
    await fixture.whenStable();
    const element = fixture.nativeElement as HTMLElement;

    expect(element.querySelector<HTMLInputElement>('input.method')?.value).toBe('GET');
    expect(element.querySelector('button.primary')?.textContent).toContain('Send');
    expect(element.textContent).toContain('Send a request to see the response here.');
  });
});
