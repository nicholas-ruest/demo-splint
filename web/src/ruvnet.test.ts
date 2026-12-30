// Real success, rejection and ablation for the vendored ruvnet libraries, plus their pins.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { REDACTION, inventory, judge, redactAnswers } from './ruvnet';

const exchange = (id: number, url: string, headers: Record<string, string> = {}) => ({
  id,
  resourceType: 'fetch',
  request: { method: 'GET', url, headers },
  response: { status: 200, headers: {}, contentType: 'application/json', body: '{"ok":true}' },
});
const capture = (exchanges: unknown[]) => JSON.stringify({ id: 'cdemo', at: '1970-01-01T00:00:00Z', url: '', finalUrl: '', cookies: [], exchanges });
// Assembled at run time so no secret-shaped literal is committed.
const fakeKey = `sk-${'a1B2'.repeat(8)}`;

describe('pins', () => {
  for (const name of ['site-harness', 'metaharness']) {
    it(`${name} sources match their recorded upstream digests`, () => {
      const root = new URL(`../vendor/${name}/`, import.meta.url);
      const pin = JSON.parse(readFileSync(new URL('UPSTREAM.json', root), 'utf8')) as { revision: string; files: Record<string, { sha256: string }> };
      expect(pin.revision).toMatch(/^[0-9a-f]{40}$/);
      for (const [file, { sha256 }] of Object.entries(pin.files)) {
        expect(createHash('sha256').update(readFileSync(new URL(file, root))).digest('hex'), file).toBe(sha256);
      }
    });
  }
});

describe('site-harness inventory', () => {
  it('groups recorded requests, templates ids and notices sign-in', () => {
    const out = JSON.parse(inventory(capture([
      exchange(0, 'http://localhost:8787/api/berths/1', { cookie: 'session=abcdef' }),
      exchange(1, 'http://localhost:8787/api/berths/2'),
    ]))) as { endpoints: { path: string; requestIds: number[]; auth: { observed: boolean } }[] };
    expect(out.endpoints).toHaveLength(1);
    expect(out.endpoints[0]!.path).toBe('/api/berths/{segment3}');
    expect(out.endpoints[0]!.requestIds).toEqual([0, 1]);
    expect(out.endpoints[0]!.auth.observed).toBe(true);
    expect(JSON.stringify(out)).not.toContain('abcdef');
  });
  it('lists nothing for requests it cannot model', () => {
    const out = JSON.parse(inventory(capture([exchange(0, 'not a url')]))) as { endpoints: unknown[]; overview: { invalidRequests: number } };
    expect(out.endpoints).toEqual([]);
    expect(out.overview.invalidRequests).toBe(1);
  });
});

describe('metaharness redaction', () => {
  it('removes secrets by key name and by value shape', () => {
    const [out] = redactAnswers([{ raw: 'r', endpoint: 'GET /a', signed_in: false, scrubbed: 0, local: '[{"berth":1}]', body: JSON.stringify({ apiKey: 'x', note: fakeKey, berth: 4 }) }]);
    expect(out!.redacted).toBe(2);
    expect(JSON.parse(out!.body)).toEqual({ apiKey: REDACTION, note: REDACTION, berth: 4 });
  });
  it('leaves ordinary keys and exact numbers alone', () => {
    const body = '{"sessions":[1],"secretary":"Ada","tokens_used":3,"id":9007199254740993}';
    const [out] = redactAnswers([{ raw: 'r', endpoint: '', signed_in: false, body, scrubbed: 0, local: null }]);
    expect(out!.body).toBe(body);
    expect(out!.redacted).toBe(0);
  });
  it('blanks plural secret names', () => {
    const [out] = redactAnswers([{ raw: 'r', endpoint: '', signed_in: false, scrubbed: 0, local: null, body: '{"secrets":{"db":"hunter2"},"tokens":["a"]}' }]);
    expect(out!.body).not.toContain('hunter2');
    expect(out!.redacted).toBe(2);
  });
  it('flags a provider token and leaves ordinary identifiers alone', () => {
    const verdicts = JSON.parse(judge(JSON.stringify([fakeKey, 'a3839bd1315b83e09b828625ec38f827600fdb7b', 'assets/index-controls.js']))) as boolean[];
    expect(verdicts).toEqual([true, false, false]);
  });
});
