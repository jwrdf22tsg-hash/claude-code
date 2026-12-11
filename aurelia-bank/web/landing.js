(() => {
  // Loader: logo draws itself while a counter climbs, then the page unveils.
  const L = document.getElementById('loader'), bar = L.querySelector('.bar i'), pct = L.querySelector('.pct b');
  let p = 0; const iv = setInterval(() => { p = Math.min(100, p + 3 + Math.random() * 6); bar.style.width = p + '%'; pct.textContent = String(Math.floor(p)).padStart(3, '0');
    if (p >= 100) { clearInterval(iv); setTimeout(() => { L.classList.add('done'); document.body.classList.add('ready'); }, 250); } }, 60);
  // Split headline into animated letters; the highlighted <em> gets a per-letter gradient colour.
  const mix = (a, b, k) => a.map((v, i) => Math.round(v + (b[i] - v) * k));
  const grad = k => { const s = [[124, 245, 255], [139, 123, 255], [255, 138, 216]]; const c = k < .5 ? mix(s[0], s[1], k * 2) : mix(s[1], s[2], (k - .5) * 2); return `rgb(${c})`; };
  document.querySelectorAll('.split').forEach(h => {
    let d = 0; const total = h.textContent.length;
    const word = (w, tint) => `<span style="display:inline-block;white-space:nowrap">${[...w].map(c => { const i = d++; return `<span style="--d:${i}${tint ? ';color:' + grad(Math.min(1, (i - tint) / 18)) : ''}">${c}</span>`; }).join('')}</span>`;
    h.innerHTML = [...h.childNodes].map(n => { const tint = n.nodeType === 1 ? d : 0; const t = n.textContent; return t.split(/(\s+)/).map(w => /^\s+$/.test(w) ? (d += w.length, ' ') : word(w, tint)).join(''); }).join('');
    h.setAttribute('aria-label', h.textContent.replace(/\s+/g, ' '));
  });
  // Live quantum-security attestation
  fetch('/api/security').then(r => r.json()).then(s => {
    const set = (id, v) => { const e = document.getElementById(id); if (e) e.textContent = v; };
    set('sec-blocks', s.blocks); set('sec-head', (s.head || '—').slice(0, 24) + '…'); set('sec-fp', s.key_fingerprint.slice(0, 24) + '…');
    set('sec-valid', s.chain_valid ? 'VERIFIED' : 'TAMPERED'); set('sec-sig', s.signature);
  }).catch(() => {});
  // Globe
  const cv = document.getElementById('globe'); if (!cv) return;
  const ctx = cv.getContext('2d'); let W, H, R, rot = 0, drag = false, lx = 0, vel = .003;
  const rad = d => d * Math.PI / 180;
  const city = (n, la, lo) => ({ n, la: rad(la), lo: rad(lo) });
  const HOME = city('Luxembourg', 49.6, 6.1);
  const DEST = [city('New York', 40.7, -74), city('São Paulo', -23.5, -46.6), city('Dubai', 25.2, 55.3), city('Mumbai', 19, 72.8), city('Singapore', 1.35, 103.8), city('Tokyo', 35.7, 139.7), city('Sydney', -33.9, 151.2), city('Lagos', 6.5, 3.4), city('Johannesburg', -26.2, 28), city('Toronto', 43.7, -79.4), city('Istanbul', 41, 29), city('Mexico City', 19.4, -99.1), city('Nairobi', -1.3, 36.8)];
  const dots = []; const N = 1400; for (let i = 0; i < N; i++) { const y = 1 - 2 * (i + .5) / N, r = Math.sqrt(1 - y * y), th = i * 2.399963; dots.push([Math.asin(y), th % (2 * Math.PI)]); }
  const size = () => { const r = cv.getBoundingClientRect(), d = devicePixelRatio || 1; W = cv.width = r.width * d; H = cv.height = r.height * d; R = Math.min(W, H) * .4; }; size(); addEventListener('resize', size);
  const proj = (la, lo, k = 1) => { const l = lo + rot, x = Math.cos(la) * Math.sin(l), y = Math.sin(la), z = Math.cos(la) * Math.cos(l); const tilt = .35, y2 = y * Math.cos(tilt) - z * Math.sin(tilt), z2 = y * Math.sin(tilt) + z * Math.cos(tilt); return [W / 2 + x * R * k, H / 2 - y2 * R * k, z2]; };
  cv.addEventListener('pointerdown', e => { drag = true; lx = e.clientX; }); addEventListener('pointerup', () => drag = false);
  addEventListener('pointermove', e => { if (drag) { vel = (e.clientX - lx) * .0006; rot += (e.clientX - lx) * .006; lx = e.clientX; } });
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches; let t = 0;
  (function draw() {
    t += .012; if (!drag) { vel += (.003 - vel) * .02; rot += reduce ? 0 : vel; }
    ctx.clearRect(0, 0, W, H);
    const gr = ctx.createRadialGradient(W / 2, H / 2, R * .6, W / 2, H / 2, R * 1.35); gr.addColorStop(0, 'rgba(139,123,255,.12)'); gr.addColorStop(1, 'transparent'); ctx.fillStyle = gr; ctx.fillRect(0, 0, W, H);
    for (const [la, lo] of dots) { const [x, y, z] = proj(la, lo); if (z > 0) { ctx.fillStyle = `rgba(150,190,255,${.15 + z * .5})`; ctx.fillRect(x, y, 1.6, 1.6); } }
    const h = proj(HOME.la, HOME.lo);
    DEST.forEach((c, i) => {
      const a = proj(HOME.la, HOME.lo), b = proj(c.la, c.lo); const steps = 40, pts = [];
      const v = (la, lo) => [Math.cos(la) * Math.sin(lo), Math.sin(la), Math.cos(la) * Math.cos(lo)];
      const A = v(HOME.la, HOME.lo), B = v(c.la, c.lo), om = Math.acos(Math.max(-1, Math.min(1, A[0] * B[0] + A[1] * B[1] + A[2] * B[2])));
      for (let s = 0; s <= steps; s++) { const k = s / steps, f = Math.sin((1 - k) * om) / Math.sin(om), g = Math.sin(k * om) / Math.sin(om), lift = 1 + .28 * Math.sin(Math.PI * k) * Math.min(1, om);
        const x = (f * A[0] + g * B[0]) * lift, y = (f * A[1] + g * B[1]) * lift, z = (f * A[2] + g * B[2]) * lift;
        const l = Math.atan2(x, z) , la = Math.asin(Math.max(-1, Math.min(1, y / Math.hypot(x, y, z)))); const q = proj(la, l, Math.hypot(x, y, z)); pts.push(q); }
      ctx.lineWidth = 1.2; ctx.strokeStyle = 'rgba(124,245,255,.35)'; ctx.beginPath(); let on = false;
      pts.forEach(q => { if (q[2] > -.05) { on ? ctx.lineTo(q[0], q[1]) : ctx.moveTo(q[0], q[1]); on = true; } else on = false; }); ctx.stroke();
      const k = ((t * .35 + i * .17) % 1), q = pts[Math.floor(k * steps)];
      if (q && q[2] > 0) { ctx.fillStyle = '#fff'; ctx.shadowColor = '#7cf5ff'; ctx.shadowBlur = 14; ctx.beginPath(); ctx.arc(q[0], q[1], 2.6, 0, 7); ctx.fill(); ctx.shadowBlur = 0; }
      if (b[2] > 0) { ctx.fillStyle = '#ff8ad8'; ctx.beginPath(); ctx.arc(b[0], b[1], 3.2, 0, 7); ctx.fill(); ctx.fillStyle = 'rgba(255,255,255,.75)'; ctx.font = `${12 * (devicePixelRatio || 1)}px sans-serif`; ctx.fillText(c.n, b[0] + 8, b[1] + 4); }
    });
    if (h[2] > 0) { const pulse = 6 + 5 * Math.sin(t * 4); ctx.strokeStyle = 'rgba(124,245,255,.6)'; ctx.beginPath(); ctx.arc(h[0], h[1], pulse, 0, 7); ctx.stroke(); ctx.fillStyle = '#7cf5ff'; ctx.beginPath(); ctx.arc(h[0], h[1], 4, 0, 7); ctx.fill(); }
    requestAnimationFrame(draw);
  })();
})();
