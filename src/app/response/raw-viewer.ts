// Shows the raw response body as it streams in: appends new text to the editor and drops text
// that the response state no longer keeps, instead of replacing the whole document.

import {
  ChangeDetectionStrategy,
  Component,
  afterRenderEffect,
  input,
  viewChild,
} from '@angular/core';

import { CodeEditor } from '../editor/code-editor';
import { RawLanguage } from '../model';
import { ResponseState } from './response-state';

@Component({
  selector: 'app-raw-viewer',
  imports: [CodeEditor],
  template: '<app-code-editor [readOnly]="true" [language]="language()" />',
  styles: ':host { display: block; height: 100%; min-height: 0; }',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class RawViewer {
  readonly state = input.required<ResponseState>();
  readonly language = input<RawLanguage>('text');

  private readonly editor = viewChild.required(CodeEditor);
  private shownFor?: ResponseState;
  /** Offsets in the whole body of the first and past-the-last shown character. */
  private shownStart = 0;
  private shownEnd = 0;

  constructor() {
    afterRenderEffect(() => {
      const state = this.state();
      state.rawVersion();
      this.sync(state, state.running());
    });
  }

  private sync(state: ResponseState, running: boolean): void {
    const editor = this.editor();
    const end = state.rawStart + state.rawText.length;

    if (this.shownFor !== state) {
      editor.setText(state.rawText);
      this.shownFor = state;
      this.shownStart = state.rawStart;
      this.shownEnd = end;
      return;
    }

    const follow = running && editor.atBottom();
    if (state.rawStart > this.shownStart) {
      editor.dropStart(state.rawStart - this.shownStart);
      this.shownStart = state.rawStart;
    }
    if (end > this.shownEnd) {
      editor.append(state.rawText.slice(this.shownEnd - state.rawStart));
      this.shownEnd = end;
    }
    if (follow) {
      editor.scrollToEnd();
    }
  }
}
