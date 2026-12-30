// Shapes serialized by splint-app. Presentation only: no rules live on this side.
export type Truth = 'Works' | 'Broken' | 'Open';
export type Fix = { action: 'recorded'; endpoint: string; sha256: string; signed_in: boolean; redacted: number; lacks: string[] } | { action: 'point'; target: string } | { action: 'embed'; file: string } | { action: 'classic'; target: string } | { action: 'remove' } | { action: 'keep' };
export interface Finding { id: string; file: string; base: string; raw: string; kind: string; group: number | null; defect: string }
export interface Proposal { finding: Finding; options: Fix[]; automatic: Fix | null }
export interface Step { title: string; page: string; truth: Truth; blockers: string[]; resources: number; unchecked: string[] }
export interface View {
  source_sha256: string;
  files: number;
  journey_origin: string;
  before: Step[];
  after: Step[];
  proposals: Proposal[];
  questions: string[];
  skippable: number;
  automatic: number;
  decided: Record<string, Fix>;
  issues: { file: string; message: string }[];
  removed: string[];
  secrets: Secrets;
}
export interface Secrets { judged: boolean; hits: { id: number; kept: boolean; file: string; line: number; preview: string; embedded: boolean }[]; mask: boolean | null; unread: string[] }
export interface Check { code: string; matching: number; changed: string[]; missing: string[]; added: string[] }
