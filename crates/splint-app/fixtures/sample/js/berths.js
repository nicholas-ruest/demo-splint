fetch('http://localhost:8787/api/berths.json')
  .then((r) => r.json())
  .then((berths) => {
    document.getElementById('berths').innerHTML = berths
      .map((b) => `<li><strong>Berth ${b.berth}</strong><span>${b.vessel}${b.note ? ', ' + b.note : ''}</span></li>`)
      .join('');
    // Draw each moored hull to scale along its berth.
    const rows = berths.map((b, i) => {
      const y = 12 + i * 58;
      const w = b.length * 4;
      const hull = b.length
        ? `<path d="M34 ${y + 8}h${w - 24}l24 16-24 16H34z" fill="${b.berth === 4 ? '#b4432f' : '#1d6070'}"/><text x="42" y="${y + 29}" fill="#fff">${b.vessel}</text>`
        : `<text x="42" y="${y + 29}" fill="#17694c">free</text>`;
      return `<rect x="30" y="${y}" width="320" height="48" fill="none" stroke="#7fa3a8" stroke-dasharray="5 5"/><text x="6" y="${y + 29}">${b.berth}</text>${hull}`;
    });
    document.getElementById('plan').innerHTML =
      `<svg viewBox="0 0 360 300" role="img" aria-label="Berth positions drawn to scale" font-size="14">${rows.join('')}</svg>`;
  })
  .catch(() => {
    document.getElementById('berths').innerHTML = '<li class="pending">Berth server unreachable</li>';
  });
