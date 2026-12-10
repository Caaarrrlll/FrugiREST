import { Directive, ElementRef, afterNextRender, inject } from '@angular/core';

/** Focuses (and selects the text of) an input once, when it appears. */
@Directive({ selector: '[appAutofocus]' })
export class Autofocus {
  constructor() {
    const element = inject<ElementRef<HTMLInputElement>>(ElementRef).nativeElement;
    afterNextRender(() => {
      element.focus();
      element.select();
    });
  }
}
