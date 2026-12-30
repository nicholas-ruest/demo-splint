// Demo Splint: the type network.ts imports from API Anything's heal.ts (MIT), without its runtime.
import type { CaptureResult } from './types.js';
export interface CaptureFile extends CaptureResult {
  id: string;
  at: string;
  url: string;
}
