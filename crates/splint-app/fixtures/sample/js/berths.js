fetch('http://localhost:8787/api/berths.json')
  .then((r) => r.json())
  .then((berths) => {
    document.getElementById('berths').innerHTML = berths
      .map((b) => `<li><strong>Berth ${b.berth}</strong><span>${b.vessel}</span></li>`)
      .join('');
  })
  .catch(() => {
    document.getElementById('berths').innerHTML = '<li class="pending">Berth server unreachable</li>';
  });
