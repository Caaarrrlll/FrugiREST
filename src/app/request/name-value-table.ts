// Editable name/value rows with an enable checkbox each. There is always one empty row at the
// end; typing in it adds a real row.

import { ChangeDetectionStrategy, Component, computed, input, model } from '@angular/core';

import { NameValue } from '../model';

@Component({
  selector: 'app-name-value-table',
  templateUrl: './name-value-table.html',
  styleUrl: './name-value-table.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class NameValueTable {
  readonly rows = model.required<NameValue[]>();
  readonly namePlaceholder = input('Name');
  readonly valuePlaceholder = input('Value');

  /** The real rows plus the empty row at the end. */
  protected readonly shown = computed(() => [
    ...this.rows(),
    { name: '', value: '', enabled: true },
  ]);

  protected edit(index: number, change: Partial<NameValue>): void {
    const rows = [...this.rows()];
    if (index === rows.length) {
      rows.push({ name: '', value: '', enabled: true, ...change });
    } else {
      rows[index] = { ...rows[index], ...change };
    }
    this.rows.set(rows);
  }

  protected remove(index: number): void {
    this.rows.set(this.rows().filter((_, i) => i !== index));
  }

  protected text(event: Event): string {
    return (event.target as HTMLInputElement).value;
  }

  protected checked(event: Event): boolean {
    return (event.target as HTMLInputElement).checked;
  }
}
