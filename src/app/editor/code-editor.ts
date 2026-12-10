// CodeMirror 6 editor or read-only viewer. CodeMirror renders only the visible lines, so large
// bodies stay fast.

import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  OnDestroy,
  OnInit,
  effect,
  inject,
  input,
  output,
} from '@angular/core';
import { json } from '@codemirror/lang-json';
import { xml } from '@codemirror/lang-xml';
import { Compartment, EditorState, Extension } from '@codemirror/state';
import { oneDark } from '@codemirror/theme-one-dark';
import { EditorView, lineNumbers } from '@codemirror/view';
import { basicSetup, minimalSetup } from 'codemirror';

import { RawLanguage } from '../model';

const fill = EditorView.theme({
  '&': { height: '100%' },
  '.cm-scroller': { fontFamily: 'var(--font-mono)', fontSize: 'var(--font-size-code)' },
});

function languageSupport(language: RawLanguage): Extension {
  switch (language) {
    case 'json':
      return json();
    case 'xml':
      return xml();
    case 'text':
      return [];
  }
}

@Component({
  selector: 'app-code-editor',
  template: '',
  styles: ':host { display: block; height: 100%; min-height: 0; overflow: hidden; }',
  host: { class: 'selectable' },
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class CodeEditor implements OnInit, OnDestroy {
  /** Document text. Changes from outside replace the document. */
  readonly value = input('');
  readonly language = input<RawLanguage>('text');
  readonly readOnly = input(false);
  readonly valueChange = output<string>();

  private readonly host = inject(ElementRef<HTMLElement>);
  private readonly languageSlot = new Compartment();
  private view?: EditorView;

  constructor() {
    effect(() => {
      const extension = languageSupport(this.language());
      this.view?.dispatch({ effects: this.languageSlot.reconfigure(extension) });
    });
    effect(() => {
      const value = this.value();
      if (this.view && value !== this.view.state.doc.toString()) {
        this.setText(value);
      }
    });
  }

  ngOnInit(): void {
    const readOnly = this.readOnly();
    this.view = new EditorView({
      parent: this.host.nativeElement,
      state: EditorState.create({
        doc: this.value(),
        extensions: [
          readOnly ? [minimalSetup, lineNumbers(), EditorState.readOnly.of(true)] : basicSetup,
          oneDark,
          fill,
          this.languageSlot.of(languageSupport(this.language())),
          EditorView.updateListener.of((update) => {
            if (update.docChanged && !readOnly) {
              this.valueChange.emit(update.state.doc.toString());
            }
          }),
        ],
      }),
    });
  }

  ngOnDestroy(): void {
    this.view?.destroy();
  }

  setText(text: string): void {
    this.view?.dispatch({ changes: { from: 0, to: this.view.state.doc.length, insert: text } });
  }

  append(text: string): void {
    if (this.view) {
      const end = this.view.state.doc.length;
      this.view.dispatch({ changes: { from: end, insert: text } });
    }
  }

  /** Removes `count` characters from the start of the document. */
  dropStart(count: number): void {
    if (this.view && count > 0) {
      this.view.dispatch({
        changes: { from: 0, to: Math.min(count, this.view.state.doc.length) },
      });
    }
  }

  /** True when the view is scrolled to (near) the bottom. */
  atBottom(): boolean {
    const scroller = this.view?.scrollDOM;
    return !scroller || scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 8;
  }

  scrollToEnd(): void {
    const scroller = this.view?.scrollDOM;
    if (scroller) {
      scroller.scrollTop = scroller.scrollHeight;
    }
  }
}
