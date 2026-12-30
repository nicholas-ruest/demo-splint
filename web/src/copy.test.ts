import { describe, expect, it } from 'vitest';
import { choice, label, problem } from './copy';

describe('presentation copy', () => {
  it('describes a fault in plain words', () => {
    expect(problem({ id: 'a|b', file: 'a.html', raw: 'b', base: 'a.html', group: null, kind: 'Script', defect: 'RemoteOnline' })).toBe('a.html loads a script from the internet.');
  });
  it('names each repair action', () => {
    expect(choice({ action: 'embed', file: 'data/x.json' }).label).toBe('Build in x.json');
    expect(choice({ action: 'point', target: '../css/A.css' }).label).toBe('Use A.css');
    expect(choice({ action: 'remove' }).label).toBe('Remove it');
  });
  it('does not present a partly checked step as fully working', () => {
    const step = { title: 't', page: 'p', truth: 'Works' as const, blockers: [], resources: 1, unchecked: ['a.js'] };
    expect(label(step)).toBe('Loads, partly unchecked');
  });
});
