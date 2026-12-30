// Demo Splint: only `redact` from ruvnet/site-harness src/policy.ts (MIT), copied unchanged.
// network.ts imports it; the rest of policy.ts guards live requests, which this app never makes.
/** Do not allow tokens to reach logs, audits, or CLI/MCP envelopes. */
export function redact(value: unknown, secrets: string[] = []): unknown {
  const configured = ['PRODUCTHUNT_TOKEN', 'REDDIT_ACCESS_TOKEN'].map(k => process.env[k]).filter((s): s is string => !!s);
  const all = [...new Set([...configured, ...secrets].filter(s => s.length >= 4).flatMap(s => [s, encodeURIComponent(s)]))];
  const walk = (v: unknown, depth: number): unknown => {
    if (depth > 40) return '[depth limited]';
    if (typeof v === 'string') {
      let out = v.replace(/([?&](?:access_token|token|api_key|secret|csrf|session|password)=)[^&#\s]+/gi, '$1[redacted]');
      for (const secret of all) out = out.split(secret).join('[redacted]');
      return out;
    }
    if (Array.isArray(v)) return v.map(x => walk(x, depth + 1));
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, /cookie|authorization|password|secret|token|session|credential|csrf|api.?key/i.test(k) && (typeof x === 'string' || typeof x === 'number') ? '[redacted]' : walk(x, depth + 1)]));
    return v;
  };
  return walk(value, 0);
}
