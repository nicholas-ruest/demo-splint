// The recording, secret and copy-check panels. Presentation and transport only.
import { inventory, redactAnswers, type Answer } from './ruvnet';
import { Session } from './wasm/splint_wasm';
import type { Check, View } from './types';

const el = <T extends HTMLElement = HTMLElement>(id: string): T => document.getElementById(id) as T;
const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = '', cls = ''): HTMLElementTagNameMap[K] => {
  const node = document.createElement(tag);
  node.textContent = text;
  if (cls) node.className = cls;
  return node;
};

export function showSecrets(view: View, keep: (id: number, keep: boolean) => void) {
  const box = el('secrets');
  const { hits, mask } = view.secrets;
  box.hidden = hits.length === 0;
  if (box.hidden) return;
  box.querySelector('h3')!.textContent = `${hits.length} ${hits.length === 1 ? 'value looks' : 'values look'} like a secret`;
  box.querySelector('ul')!.replaceChildren(
    ...hits.slice(0, 500).map((h) => {
      const row = make('li', `${h.file}, line ${h.line}: ${h.preview}${h.embedded ? ' (inside built-in data)' : ''} `);
      const label = make('label');
      const check = make('input');
      check.type = 'checkbox';
      check.checked = h.kept;
      check.onchange = () => keep(h.id, check.checked);
      label.append(check, ' keep this one');
      row.append(label);
      return row;
    }),
    ...(hits.length > 500 ? [make('li', `and ${hits.length - 500} more; ship them all or remove them from the demo`)] : []),
  );
  el('mask').setAttribute('aria-pressed', String(mask === true));
  el('ship').setAttribute('aria-pressed', String(mask === false));
}

/** site-harness catalogues the recording, metaharness blanks secrets, Rust decides what is offered. */
export function recover(session: Session, bytes: Uint8Array, source: string): boolean {
  const status = el('recover-status');
  try {
    const capture = session.open_recording(bytes);
    const answers = JSON.parse(session.recorded_answers(inventory(capture))) as Answer[];
    const offered = session.attach_answers(JSON.stringify(redactAnswers(answers)));
    status.textContent = offered
      ? `${source}: ${offered} ${offered === 1 ? 'request can' : 'requests can'} now use the recorded answer. Choose it above, or under the step it affects.`
      : `${source}: no successful JSON answer in it matches a request this demo still needs (or two servers answered the same address).`;
    return true;
  } catch (error) {
    status.textContent = `Could not use ${source}: ${(error as Error).message}. Nothing changed.`;
    return false;
  }
}

export function checkCopy(receipt: string, zip: Uint8Array) {
  const out = el('check-result');
  try {
    const r = JSON.parse(Session.check_copy(receipt, zip)) as Check;
    const intact = !r.changed.length && !r.missing.length && !r.added.length;
    const rows = [['Changed', r.changed], ['Missing', r.missing], ['Added', r.added]] as const;
    out.replaceChildren(
      make('p', intact ? `All ${r.matching} files match seal ${r.code}.` : `This copy does not match seal ${r.code}.`, 'problem'),
      ...rows.filter(([, files]) => files.length).map(([what, files]) => make('p', `${what}: ${files.join(', ')}`)),
    );
    out.dataset.intact = String(intact);
  } catch (error) {
    out.replaceChildren(make('p', `Could not check: ${(error as Error).message}.`));
    delete out.dataset.intact;
  }
}
