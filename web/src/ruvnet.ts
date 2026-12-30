// Transport to the two vendored ruvnet libraries. Which requests can be recovered, whether a
// value is used and whether export may proceed are all decided in Rust.
import { inventoryCapture } from '../vendor/site-harness/src/network';
import type { CaptureFile } from '../vendor/site-harness/vendor/api-anything/src/heal';
import { looksLikeSecretValue, redactSecretsDeep } from '../vendor/metaharness/redact';

/** The inventory measures bodies with Node's `Buffer.byteLength`; this is its browser equivalent. */
const scope = globalThis as unknown as { Buffer?: { byteLength(text: string): number } };
scope.Buffer ??= { byteLength: (text) => new TextEncoder().encode(text).length };

const SENSITIVE_KEY = /cookie|authorization|password|secret|token|session|credential|csrf|api.?key/i;
export const REDACTION = 'REDACTED-BY-DEMO-SPLINT';

export interface Answer { raw: string; endpoint: string; signed_in: boolean; body: string }
export interface Redacted { raw: string; body: string; redacted: number }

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

/** metaharness removes secrets from each recorded answer before it can reach the export. */
export function redactAnswers(answers: Answer[]): Redacted[] {
  return answers.map(({ raw, body }) => {
    const clean = redactSecretsDeep(JSON.parse(body), { keyRe: SENSITIVE_KEY, replacement: REDACTION });
    return { raw, body: JSON.stringify(clean), redacted: count(clean) };
  });
}

/** metaharness judges each candidate value found in the repaired copy. */
export function judge(candidates: string): string {
  return JSON.stringify((JSON.parse(candidates) as string[]).map(looksLikeSecretValue));
}
