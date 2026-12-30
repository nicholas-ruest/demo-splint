import type { Finding, Fix, Step } from './types';

const what: Record<string, string> = { Script: 'a script', Style: 'a stylesheet', Image: 'an image', Font: 'a font', Media: 'a media file', Data: 'data', Navigation: 'a linked page', Hint: 'a connection hint', Module: 'a module or worker', ModuleScript: 'a module script' };
const why: Record<string, string> = {
  Missing: 'that is not in the ZIP',
  CaseMismatch: 'whose name differs only in capital letters',
  RootedPath: 'from a server root, which breaks outside its original folder',
  Backslash: 'with a Windows-style backslash path',
  RemoteOnline: 'from the internet',
  Loopback: 'from a server on the author’s own computer',
  Unresolvable: 'from an address a browser cannot read',
  NeedsServer: 'that browsers block when the page is opened from a folder',
};

export const problem = (f: Finding): string => `${f.file} loads ${what[f.kind] ?? 'a file'} ${why[f.defect] ?? ''}.`;

export function choice(fix: Fix): { label: string; detail: string } {
  if (fix.action === 'recorded') {
    const hidden = fix.redacted ? ` ${fix.redacted} secret ${fix.redacted === 1 ? 'value was' : 'values were'} blanked.` : '';
    const signed = fix.signed_in ? ' The request was signed in, so check it holds nothing private.' : '';
    const lacks = fix.lacks.length ? ` Your ZIP’s copy has fields this answer lacks: ${fix.lacks.join(', ')}.` : '';
    return { label: 'Use the recorded server answer', detail: `What ${fix.endpoint} returned in your recording, built into the script.${hidden}${signed}${lacks}` };
  }
  if (fix.action === 'point') return { label: `Use ${fix.target.split('/').pop() ?? fix.target}`, detail: `Already in the ZIP, at ${fix.target}` };
  if (fix.action === 'embed') return { label: `Build in ${fix.file.split('/').pop() ?? fix.file}`, detail: `Copies ${fix.file} into the script, so it works from a folder` };
  if (fix.action === 'classic') return { label: 'Run it as a classic script', detail: `${fix.target.split('/').pop() ?? fix.target} imports nothing, so it can load from a folder` };
  if (fix.action === 'remove') return { label: 'Remove it', detail: 'The page loads without this feature' };
  return { label: 'Leave it broken', detail: 'Keep the reference unchanged' };
}

const state = { Works: 'Loads offline', Broken: 'Broken', Open: 'Needs your call' } as const;
export const label = (s: Step): string => (s.truth === 'Works' && s.unchecked.length ? 'Loads, partly unchecked' : state[s.truth]);
