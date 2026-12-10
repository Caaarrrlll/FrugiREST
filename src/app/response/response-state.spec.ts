import { MAX_RAW, MAX_ROWS, ResponseState } from './response-state';

describe('ResponseState', () => {
  it('collects head, sent text, raw body and end', () => {
    const state = new ResponseState();
    state.apply([
      { kind: 'sent', text: 'GET / HTTP/1.1\r\n' },
      {
        kind: 'head',
        status: 200,
        reason: 'OK',
        version: 'HTTP/1.1',
        headers: [['Content-Type', 'text/plain']],
        mode: 'raw',
        ttfbMs: 2,
      },
      { kind: 'chunk', text: 'hello ' },
    ]);
    expect(state.running()).toBe(true);

    state.apply([
      { kind: 'chunk', text: 'world' },
      { kind: 'end', outcome: 'complete', totalMs: 5, bytes: 11 },
    ]);
    expect(state.head()?.status).toBe(200);
    expect(state.sent()).toBe('GET / HTTP/1.1\r\n');
    expect(state.rawText).toBe('hello world');
    expect(state.bytes()).toBe(11);
    expect(state.running()).toBe(false);
    expect(state.end()?.outcome).toBe('complete');
  });

  it('numbers SSE and record rows across batches', () => {
    const state = new ResponseState();
    state.apply([
      { kind: 'sse', event: 'tick', data: '{"n":1}', id: '1' },
      { kind: 'sse', event: 'message', data: 'x', id: '' },
    ]);
    state.apply([{ kind: 'item', text: '{"a":1}' }]);

    const rows = state.rows();
    expect(rows.map((row) => row.n)).toEqual([1, 2, 3]);
    expect(rows.map((row) => row.label)).toEqual(['tick id=1', 'message', '']);
  });

  it('keeps only the last MAX_ROWS rows but counts them all', () => {
    const state = new ResponseState();
    const batch = Array.from({ length: MAX_ROWS + 10 }, (_, i) => ({
      kind: 'item' as const,
      text: String(i),
    }));
    state.apply(batch);

    expect(state.rows().length).toBe(MAX_ROWS);
    expect(state.rowCount()).toBe(MAX_ROWS + 10);
    expect(state.rows()[0].n).toBe(11);
  });

  it('drops the start of raw text past the cap and tracks the offset', () => {
    const state = new ResponseState();
    const megabyte = 'x'.repeat(1024 * 1024);
    for (let i = 0; i < 6; i++) {
      state.apply([{ kind: 'chunk', text: megabyte }]);
    }

    expect(state.rawText.length).toBeLessThanOrEqual(MAX_RAW + 1024 * 1024);
    expect(state.rawStart + state.rawText.length).toBe(6 * 1024 * 1024);
    expect(state.rawStart).toBeGreaterThan(0);
  });
});
