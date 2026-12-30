import './style.css';
import init, { Session } from './wasm/splint_wasm';
import { choice, label, problem } from './copy';
import { judge } from './ruvnet';
import { checkCopy, recover, showSecrets } from './panels';
import { sampleRecording } from './sample-recording';
import type { Fix, Step, View } from './types';

const el = <T extends HTMLElement = HTMLElement>(id: string): T => document.getElementById(id) as T;
const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = '', cls = ''): HTMLElementTagNameMap[K] => {
  const node = document.createElement(tag);
  node.textContent = text;
  if (cls) node.className = cls;
  return node;
};
const frame = el<HTMLIFrameElement>('preview');
const MAX_BYTES = 8 * 1024 * 1024;
const MAX_RECORDING = 12 * 1024 * 1024;
const MAX_COPY = 24 * 1024 * 1024;

let session: Session | undefined;
let view: View;
let name = '';
let step = 0;
let repaired = true;
let timer: number | undefined;
let resumable: string | null = null;
let isSample = false;
/** The receipt of this tab's last export, so a copy can be checked without choosing it again. */
let lastReceipt: string | null = null;

const key = () => `demo-splint:v1:${view.source_sha256}`;
/** Every view of a copy has been through the secret judge; export is refused otherwise. */
function read(of: Session = session!): View {
  of.judge_secrets(judge(of.secret_candidates()));
  return JSON.parse(of.view()) as View;
}

function notice(message: string, action?: { label: string; run: () => void }) {
  const box = el('notice');
  box.replaceChildren(make('span', message));
  if (action) {
    const b = make('button', action.label);
    b.type = 'button';
    b.onclick = action.run;
    box.append(b);
  }
  const close = make('button', 'Dismiss');
  close.type = 'button';
  close.onclick = () => (box.hidden = true);
  box.append(close);
  box.hidden = false;
}

function persist() {
  try {
    // With every choice undone there is nothing to offer to restore.
    if (Object.keys(read().decided).length === 0) localStorage.removeItem(key());
    else localStorage.setItem(key(), session!.save());
  } catch {
    notice('This browser is not saving your choices. Export before closing the tab.');
  }
}

/** Swap in a new demo only after it has fully opened; otherwise keep the current one. */
function open(bytes: Uint8Array, label: string) {
  let next: Session | undefined;
  try {
    next = new Session(bytes);
    read(next);
  } catch (error) {
    next?.free();
    notice(`Could not open ${label}: ${(error as Error).message}.${session ? ` ${name} is still loaded.` : ''}`);
    return;
  }
  stop();
  session?.free();
  session = next;
  name = label;
  repaired = true;
  isSample = false;
  lastReceipt = null;
  el('recover-status').textContent = '';
  el('check-result').replaceChildren();
  el('notice').hidden = true;
  view = read();
  step = Math.max(0, view.after.findIndex((s) => s.truth !== 'Works'));
  try {
    resumable = localStorage.getItem(key());
  } catch {
    resumable = null;
  }
  if (resumable && !resumable.includes('"Decided"')) resumable = null;
  offerRestore();
  render();
}

/** A choice that used a recording can only come back once the same recording has been added. */
function offerRestore() {
  if (!resumable) return;
  notice('You made repair choices on this demo earlier.', {
    label: 'Restore them',
    run: () => {
      try {
        session!.restore(resumable!);
        resumable = null;
        el('notice').hidden = true;
        refresh();
      } catch (error) {
        offerRestore();
        const why = resumable!.includes('"recorded"') ? ' Add the same recording first, then restore.' : '';
        el('notice').querySelector('span')!.textContent = `Those choices could not be restored: ${(error as Error).message}.${why}`;
      }
    },
  });
}

function refresh() {
  view = read();
  render();
}

function sealed(index: number, after: boolean): string | null {
  try {
    return session!.preview(index, after);
  } catch {
    return null;
  }
}

function still(index: number): string | null {
  try {
    return session!.thumbnail(index, repaired);
  } catch {
    return null;
  }
}

function show(index: number) {
  step = Math.max(0, Math.min(index, view.after.length - 1));
  const list = repaired ? view.after : view.before;
  const current = list[step]!;
  el('step-title').textContent = `${step + 1}. ${current.title}`;
  const html = sealed(step, repaired);
  const empty = el('screen-empty');
  empty.hidden = html !== null;
  empty.textContent = current.resources ? `${current.page} is too large to preview here.` : `${current.page} is not in this ZIP, so there is nothing to show for this step.`;
  frame.hidden = html === null;
  frame.srcdoc = html ?? '';
  const verdict = el('verdict');
  verdict.textContent = `${label(current)} · ${current.page}`;
  verdict.dataset.truth = current.truth;
  document.querySelector('.screen')!.setAttribute('data-truth', current.truth);
  el<HTMLButtonElement>('prev').disabled = step === 0;
  el<HTMLButtonElement>('next').disabled = step === view.after.length - 1;
  el('reel').querySelectorAll('button').forEach((b, i) => {
    if (i === step) b.setAttribute('aria-current', 'step');
    else b.removeAttribute('aria-current');
  });
  // Scroll only the filmstrip; scrollIntoView would move the whole page on small screens.
  const strip = el('reel');
  const active = strip.querySelector<HTMLElement>('[aria-current]')?.parentElement;
  if (active) strip.scrollLeft = active.offsetLeft - strip.offsetLeft - (strip.clientWidth - active.clientWidth) / 2;
  fault(current);
  panel();
}

function fault(current: Step) {
  const box = el('fault');
  box.hidden = current.truth === 'Works';
  if (box.hidden) return;
  box.dataset.truth = current.truth;
  const findings = view.proposals.filter((p) => current.blockers.includes(p.finding.id));
  const first = findings[0]?.finding;
  const rest = current.blockers.length - 1;
  box.querySelector('p')!.textContent = first
    ? `${current.truth === 'Open' ? 'This step will not load yet.' : 'This step is broken.'} ${problem(first)}${rest > 0 ? ` And ${rest} more.` : ''}`
    : `This step is broken. ${current.page} is not in the ZIP.`;
  el('fix').hidden = !(repaired && current.truth === 'Open');
}

function reel() {
  const list = repaired ? view.after : view.before;
  el('reel').replaceChildren(
    ...list.map((s: Step, i) => {
      const item = make('li');
      const button = make('button');
      button.type = 'button';
      button.dataset.truth = s.truth;
      button.onclick = () => {
        stop();
        show(i);
      };
      const thumb = make('span', '', 'thumb');
      thumb.setAttribute('aria-hidden', 'true');
      // Only a step that loads runs its scripts; a failing one stays a still picture.
      const live = s.truth === 'Works';
      const html = i < 12 && s.resources > 0 ? (live ? sealed(i, repaired) : still(i)) : null;
      if (html) {
        const mini = make('iframe');
        mini.setAttribute('sandbox', live ? 'allow-scripts' : '');
        mini.tabIndex = -1;
        mini.title = '';
        mini.srcdoc = html;
        thumb.append(mini);
      }
      button.append(thumb, make('span', `${i + 1}. ${s.title}`, 'name'), make('span', label(s), 'state'));
      item.append(button);
      return item;
    }),
  );
}

function decide(id: string, fix: Fix) {
  try {
    session!.decide(id, JSON.stringify(fix));
  } catch (error) {
    notice((error as Error).message);
    return;
  }
  repaired = true;
  // A new choice replaces any earlier session that was still waiting to be restored.
  if (resumable) {
    resumable = null;
    el('notice').hidden = true;
  }
  persist();
  view = read();
  // Stay on the step while it still needs you; otherwise move to the next one that does.
  if (view.after[step]?.truth !== 'Open') {
    const open = view.after.findIndex((s) => s.truth === 'Open');
    if (open >= 0) step = open;
  }
  render();
  (el('ask').querySelector('button') ?? el('export')).focus();
}

function replayButton() {
  const b = make('button', 'Replay the repaired demo', 'primary');
  b.type = 'button';
  b.onclick = () => {
    repaired = true;
    stop();
    render();
    play();
    // The button that had focus is rebuilt by render; hand focus to the transport.
    el('play').focus({ preventScroll: true });
    document.querySelector('.stage')!.scrollIntoView({ block: 'start' });
  };
  return b;
}

function panel() {
  const ask = el('ask');
  const done = el('done');
  const byId = new Map(view.proposals.map((p) => [p.finding.id, p]));
  const fine = view.after.filter((s) => s.truth === 'Works').length;
  const total = view.after.length;
  // Ask about the step on screen first.
  const id = view.questions.find((q) => view.after[step]?.blockers.includes(q)) ?? view.questions[0];
  if (id) {
    const p = byId.get(id)!;
    const n = view.questions.length;
    const block = [
      make('h2', n === 1 ? 'One choice left' : `${n} choices to make`),
      make('p', problem(p.finding), 'problem'),
      make('code', p.finding.raw),
    ];
    const options = make('div', '', 'options');
    for (const fix of p.options) {
      const { label, detail } = choice(fix);
      const b = make('button', '', 'option');
      b.type = 'button';
      b.append(make('strong', label), make('span', detail));
      b.onclick = () => decide(id, fix);
      options.append(b);
    }
    const affected = view.after.filter((s) => s.blockers.includes(id)).map((s) => view.after.indexOf(s) + 1);
    ask.replaceChildren(...block, options, make('p', `Affects step ${affected.join(', ')}.`, 'aside'));
  } else if (fine === total) {
    const removed = view.removed.length;
    ask.replaceChildren(
      make('h2', total === 1 ? 'The demo step loads offline' : `All ${total} steps load offline`),
      make('p', `Replay the demo once to check it, then export.${removed ? ` ${removed} ${removed === 1 ? 'dependency was' : 'dependencies were'} removed, so check those features by hand.` : ''}`, 'problem'),
      replayButton(),
    );
  } else {
    ask.replaceChildren(
      make('h2', `${total - fine} of ${total} steps still broken`),
      make('p', 'No choices are left that could fix them. Undo a choice, or add the missing files to the ZIP and open it again. You can still export; the receipt lists what is broken.', 'problem'),
    );
  }
  const applied = view.proposals.flatMap((p) => {
    const mine = view.decided[p.finding.id];
    const chosen = mine ?? p.automatic;
    if (!chosen) return [];
    const row = make('li');
    const label = chosen.action === 'remove' ? 'Removed' : chosen.action === 'keep' ? 'Left broken' : choice(chosen).label;
    row.append(make('strong', label), make('span', `${p.finding.file}: ${p.finding.raw}`));
    return [{ mine: Boolean(mine), row }];
  });
  const group = (title: string, rows: HTMLElement[], openByDefault: boolean) => {
    const box = make('details');
    box.open = openByDefault;
    const list = make('ul');
    list.append(...rows);
    box.append(make('summary', `${title} (${rows.length})`), list);
    return box;
  };
  const yours = applied.filter((a) => a.mine).map((a) => a.row);
  const automatic = applied.filter((a) => !a.mine).map((a) => a.row);
  const extra: HTMLElement[] = [];
  const swaps = recordedChoices();
  if (swaps.length) extra.push(make('h3', 'From your recording'), ...swaps);
  if (yours.length) extra.push(group('Your choices', yours, true));
  if (automatic.length) extra.push(group('Fixed automatically', automatic, false));
  if (view.skippable) extra.push(make('p', `${view.skippable} unresolved ${view.skippable === 1 ? 'reference cannot' : 'references cannot'} change whether any step loads, so you are not asked about ${view.skippable === 1 ? 'it' : 'them'}.`, 'aside'));
  if (view.secrets.unread.length) extra.push(make('p', `Not checked for secrets (binary): ${view.secrets.unread.join(', ')}`, 'aside'));
  for (const issue of view.issues) extra.push(make('p', `Not checked: ${issue.file}: ${issue.message}`, 'aside'));
  done.replaceChildren(...extra);
}

/** Recorded answers for requests that are not currently being asked about are offered as swaps. */
function recordedChoices(): HTMLElement[] {
  return view.proposals.flatMap((p) => {
    const fix = p.options.find((o) => o.action === 'recorded');
    if (!fix || view.decided[p.finding.id]?.action === 'recorded' || view.questions.includes(p.finding.id)) return [];
    const b = make('button', '', 'option');
    b.type = 'button';
    const { label, detail } = choice(fix);
    b.append(make('strong', label), make('span', `${p.finding.file}: ${detail}`));
    b.onclick = () => decide(p.finding.id, fix);
    return [b];
  });
}

function render() {
  const broken = view.before.filter((s) => s.truth !== 'Works').length;
  el('bundle').textContent = `${name} · ${view.files} files · ${broken ? `${broken} of ${view.before.length} steps failed as received` : `all ${view.before.length} steps loaded as received`} · path ${view.journey_origin === 'authored' ? 'from demo-journey.json' : 'followed from links'}`;
  el<HTMLButtonElement>('export').disabled = false;
  el<HTMLButtonElement>('receipt').disabled = false;
  el<HTMLButtonElement>('undo').disabled = Object.keys(view.decided).length === 0;
  el('as-received').setAttribute('aria-pressed', String(!repaired));
  el('repaired').setAttribute('aria-pressed', String(repaired));
  showSecrets(view, (id, keep) => {
    session!.keep_secret(id, keep);
    refresh();
  });
  reel();
  show(step);
}

function stop() {
  window.clearInterval(timer);
  timer = undefined;
  el('play').textContent = 'Replay demo';
}

/** Walk the path like a presenter would, stopping at the first step that fails. */
function play() {
  if (timer !== undefined) return stop();
  const list = () => (repaired ? view.after : view.before);
  show(0);
  if (list()[0]!.truth !== 'Works') return;
  el('play').textContent = 'Stop';
  timer = window.setInterval(() => {
    if (step >= view.after.length - 1) return stop();
    show(step + 1);
    if (list()[step]!.truth !== 'Works') stop();
  }, 1600);
}

function download(data: BlobPart, type: string, file: string) {
  const a = make('a');
  a.href = URL.createObjectURL(new Blob([data], { type }));
  a.download = file;
  a.click();
  window.setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

function addRecording(bytes: Uint8Array, source: string) {
  if (!recover(session!, bytes, source)) return;
  refresh();
  offerRestore();
}

async function main() {
  await init();
  const loadSample = () => {
    open(Session.sample_zip(), 'Harbourline sample');
    isSample = true;
    el('har-sample').hidden = false;
  };
  el('sample').onclick = loadSample;
  el<HTMLInputElement>('file').onchange = async (event) => {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (file.size > MAX_BYTES) return notice(`${file.name} is over the 8 MB limit. ${name} is still loaded.`);
    open(new Uint8Array(await file.arrayBuffer()), file.name);
    el('har-sample').hidden = !isSample;
  };
  el<HTMLInputElement>('har').onchange = async (event) => {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (file.size > MAX_RECORDING) return void (el('recover-status').textContent = `${file.name} is over the 12 MB limit.`);
    addRecording(new Uint8Array(await file.arrayBuffer()), file.name);
  };
  el('har-sample').onclick = () => addRecording(sampleRecording(), 'Sample recording');
  el<HTMLInputElement>('check').onchange = async (event) => {
    const input = event.target as HTMLInputElement;
    const files = [...(input.files ?? [])];
    input.value = '';
    const zip = files.find((f) => f.name.toLowerCase().endsWith('.zip'));
    const chosen = files.find((f) => f.name.toLowerCase().endsWith('.json'));
    const receipt = chosen ? await chosen.text() : lastReceipt;
    if (!zip || !receipt || zip.size > MAX_COPY) return void el('check-result').replaceChildren(make('p', 'Choose a ZIP under 24 MB and its receipt.'));
    checkCopy(receipt, new Uint8Array(await zip.arrayBuffer()));
  };
  for (const [id, mask] of [['mask', true], ['ship', false]] as const) {
    el(id).onclick = () => {
      session!.mask_secrets(mask);
      el('notice').hidden = true;
      refresh();
    };
  }
  el('as-received').onclick = () => {
    stop();
    repaired = false;
    render();
  };
  el('repaired').onclick = () => {
    stop();
    repaired = true;
    render();
  };
  el('fix').onclick = () => {
    const option = el('ask').querySelector<HTMLElement>('button');
    option?.scrollIntoView({ block: 'center' });
    option?.focus({ preventScroll: true });
  };
  el('prev').onclick = () => (stop(), show(step - 1));
  el('next').onclick = () => (stop(), show(step + 1));
  el('play').onclick = play;
  el('undo').onclick = () => {
    stop();
    if (session!.undo()) {
      persist();
      refresh();
    }
  };
  const guarded = (produce: () => void) => () => {
    try {
      produce();
    } catch (error) {
      notice(`Not exported: ${(error as Error).message}.`);
      if (!el('secrets').hidden) el('mask').focus();
    }
  };
  el('export').onclick = guarded(() => {
    const bytes = session!.export_zip() as Uint8Array<ArrayBuffer>;
    lastReceipt = session!.receipt();
    const { seal } = JSON.parse(lastReceipt) as { seal: { root: string } };
    download(bytes, 'application/zip', 'demo-repaired.zip');
    notice(`Exported. Seal code ${seal.root.slice(0, 12)}. Download the receipt to check copies later.`);
  });
  el('receipt').onclick = guarded(() => download((lastReceipt = session!.receipt()), 'application/json', 'demo-splint-receipt.json'));
  loadSample();
}

main().catch((error: Error) => {
  notice(`Demo Splint could not start: ${error.message}. It needs a browser with WebAssembly.`);
  el('step-title').textContent = 'Not running';
});
