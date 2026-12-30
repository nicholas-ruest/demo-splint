// Transport to the two vendored ruvnet libraries. Which requests can be recovered, whether a
// value is used and whether export may proceed are all decided in Rust.
import { inferSchema, inventoryCapture } from '../vendor/site-harness/src/network';
import type { CaptureFile } from '../vendor/site-harness/vendor/api-anything/src/heal';
import { looksLikeSecretValue, redactSecretsDeep } from '../vendor/metaharness/redact';

/** The inventory measures bodies with Node's `Buffer.byteLength`; this is its browser equivalent. */
const scope = globalThis as unknown as { Buffer?: { byteLength(text: string): number } };
scope.Buffer ??= { byteLength: (text) => new TextEncoder().encode(text).length };

// Whole endings only: `sessions`, `secretary` and `tokens_used` are ordinary demo data.
const SENSITIVE_KEY = /(cookies?|authorization|passwords?|passwd|pwd|secrets?|tokens?|credentials?|csrf|api[_-]?key|private[_-]?key|session[_-]?(id|key))$/i;
export const REDACTION = 'REDACTED-BY-DEMO-SPLINT';

export interface Answer { raw: string; endpoint: string; signed_in: boolean; body: string; scrubbed: number; local: string | null }
export interface Redacted { raw: string; body: string; redacted: number; shape: unknown; local_shape: unknown }

/** site-harness catalogues the recording's endpoints. Returns the inventory as JSON. */
export function inventory(capture: string): string {
  const parsed = JSON.parse(capture) as CaptureFile;
  return JSON.stringify(inventoryCapture({ site: 'demo', capture: parsed, includeStatic: true }));
}

const count = (value: unknown): number => {
  if (value === REDACTION) return 1;
  if (value && typeof value === 'object') return Object.values(value).reduce<number>((n, v) => n + count(v), 0);
  return 0;
};

const shapeOf = (json: string | null): unknown => {
  try {
    return json === null ? null : inferSchema(JSON.parse(json));
  } catch {
    return null;
  }
};

/** metaharness blanks secrets in each recorded answer; site-harness describes its shape. */
export function redactAnswers(answers: Answer[]): Redacted[] {
  return answers.map(({ raw, body, local }) => {
    const clean = redactSecretsDeep(JSON.parse(body), { keyRe: SENSITIVE_KEY, replacement: REDACTION });
    const redacted = count(clean);
    // Re-serializing can round very large numbers, so untouched answers keep their exact text.
    return { raw, body: redacted ? JSON.stringify(clean) : body, redacted, shape: shapeOf(body), local_shape: shapeOf(local) };
  });
}

/** metaharness judges each candidate value found in the repaired copy. */
export function judge(candidates: string): string {
  return JSON.stringify((JSON.parse(candidates) as string[]).map(looksLikeSecretValue));
}
