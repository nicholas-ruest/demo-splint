import type { Finding, Fix, Truth } from './types';

const what: Record<string, string> = { Script: 'a script', Style: 'a stylesheet', Image: 'an image', Font: 'a font', Media: 'a media file', Data: 'data', Navigation: 'a linked page', Hint: 'a connection hint' };
const why: Record<string, string> = {
  Missing: 'that is not in the ZIP',
  CaseMismatch: 'whose name differs only in capital letters',
  RootedPath: 'from a server root, which breaks outside its original folder',
  Backslash: 'with a Windows-style backslash path',
  RemoteOnline: 'from the internet',
  Loopback: 'from a server on the author’s own computer',
  Unresolvable: 'from an address a browser cannot read',
};

export const problem = (f: Finding): string => `${f.file} loads ${what[f.kind] ?? 'a file'} ${why[f.defect] ?? ''}.`;

export function choice(fix: Fix): { label: string; detail: string } {
  if (fix.action === 'point') return { label: `Use ${fix.target.split('/').pop() ?? fix.target}`, detail: `Already in the ZIP, at ${fix.target}` };
  if (fix.action === 'remove') return { label: 'Remove it', detail: 'The page loads without this feature' };
  return { label: 'Leave it broken', detail: 'Keep the reference unchanged' };
}

export const state: Record<Truth, string> = { Works: 'Loads offline', Broken: 'Broken', Open: 'Needs your call' };
