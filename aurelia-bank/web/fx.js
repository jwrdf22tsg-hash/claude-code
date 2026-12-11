// Shared motion layer: quantum-lattice background, scroll reveals, glass light, tilt, counters.
(() => {
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const cv = document.getElementById('bg');
  if (cv && !reduce) {
    const ctx = cv.getContext('2d'); let W, H, pts = [], mx = -999, my = -999, t = 0;
    const size = () => { W = cv.width = innerWidth; H = cv.height = innerHeight;
      const n = Math.min(110, Math.floor(W * H / 14000));
      pts = Array.from({ length: n }, () => ({ x: Math.random() * W, y: Math.random() * H, vx: (Math.random() - .5) * .35, vy: (Math.random() - .5) * .35, p: Math.random() * 6 })); };
    addEventListener('resize', size); size();
    addEventListener('pointermove', e => { mx = e.clientX; my = e.clientY; });
    (function loop() {
      t += .01; ctx.clearRect(0, 0, W, H);
      for (const p of pts) {
        p.x += p.vx; p.y += p.vy; if (p.x < 0 || p.x > W) p.vx *= -1; if (p.y < 0 || p.y > H) p.vy *= -1;
        const dx = p.x - mx, dy = p.y - my, d = Math.hypot(dx, dy);
        if (d < 140) { p.x += dx / d * 1.4; p.y += dy / d * 1.4; }
      }
      for (let i = 0; i < pts.length; i++) {
        const a = pts[i];
        for (let j = i + 1; j < pts.length; j++) {
          const b = pts[j], d = Math.hypot(a.x - b.x, a.y - b.y);
          if (d < 150) { ctx.strokeStyle = `rgba(139,160,255,${(1 - d / 150) * .28})`; ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke(); }
        }
        const g = .5 + .5 * Math.sin(t * 3 + a.p);
        ctx.fillStyle = `rgba(${a.p > 3 ? '255,138,216' : '124,245,255'},${.35 + g * .5})`;
        ctx.beginPath(); ctx.arc(a.x, a.y, 1.3 + g, 0, 7); ctx.fill();
      }
      requestAnimationFrame(loop);
    })();
  }
  // Scroll reveal
  const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); } }), { threshold: .12 });
  window.observeReveal = (root = document) => root.querySelectorAll('.rv:not(.in)').forEach(el => io.observe(el));
  observeReveal();
  // Liquid-glass specular light follows the pointer
  addEventListener('pointermove', e => {
    const g = e.target.closest?.('.glass'); if (!g) return;
    const r = g.getBoundingClientRect(); g.style.setProperty('--mx', (e.clientX - r.left) + 'px'); g.style.setProperty('--my', (e.clientY - r.top) + 'px');
  });
  // 3D tilt
  document.querySelectorAll('[data-tilt]').forEach(el => {
    el.addEventListener('pointermove', e => { const r = el.getBoundingClientRect(), x = (e.clientX - r.left) / r.width - .5, y = (e.clientY - r.top) / r.height - .5;
      el.style.transform = `perspective(900px) rotateY(${x * 14}deg) rotateX(${-y * 14}deg) translateZ(10px)`; });
    el.addEventListener('pointerleave', () => el.style.transform = '');
  });
  // Magnetic buttons
  document.querySelectorAll('.btn.primary').forEach(b => {
    b.addEventListener('pointermove', e => { const r = b.getBoundingClientRect(); b.style.transform = `translate(${(e.clientX - r.left - r.width / 2) * .15}px,${(e.clientY - r.top - r.height / 2) * .25}px)`; });
    b.addEventListener('pointerleave', () => b.style.transform = '');
  });
  // Counters
  window.countUp = (el, to, dur = 1600, fmt = v => Math.round(v).toLocaleString('en-GB')) => {
    if (reduce) { el.textContent = fmt(to); return; }
    const s = performance.now(); (function f(n) { const k = Math.min(1, (n - s) / dur), e = 1 - Math.pow(1 - k, 4); el.textContent = fmt(to * e); if (k < 1) requestAnimationFrame(f); })(s);
  };
  const cio = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { countUp(e.target, +e.target.dataset.count); cio.unobserve(e.target); } }));
  document.querySelectorAll('[data-count]').forEach(el => cio.observe(el));
})();
