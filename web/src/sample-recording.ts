// A synthetic recording of the Harbourline berth server, as a browser would save it (HAR).
// The token is fictional and assembled here so that no secret-shaped text is stored.
const token = `sk-${'h4rbourL1ne'.repeat(3)}`;
const berths = [
  { berth: 1, vessel: 'Open', length: 0 },
  { berth: 2, vessel: 'Kittiwake', note: 'sailed 05:10', length: 72 },
  { berth: 3, vessel: 'Gannet', note: 'arrived 05:35', length: 55 },
  { berth: 4, vessel: 'Maren', note: 'alongside', length: 64 },
  { berth: 5, vessel: 'Pilot launch', note: 'standing by', length: 38, radioToken: token },
];

export const sampleRecording = (): Uint8Array =>
  new TextEncoder().encode(JSON.stringify({
    log: {
      version: '1.2',
      entries: [{
        _resourceType: 'fetch',
        request: { method: 'GET', url: 'http://localhost:8787/api/berths.json', headers: [{ name: 'Authorization', value: `Bearer ${token}` }] },
        response: { status: 200, headers: [], content: { mimeType: 'application/json', text: JSON.stringify(berths) } },
      }],
    },
  }));
