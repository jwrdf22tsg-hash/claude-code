(() => {
  const $ = id => document.getElementById(id);
  const eur = c => (c < 0 ? '−' : '') + '€' + (Math.abs(c) / 100).toLocaleString('en-GB', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const date = t => new Date(t * 1000).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' });
  const api = async (path, body) => {
    const r = await fetch('/api/' + path, body === undefined ? {} : { method: 'POST', headers: { 'content-type': 'application/json', 'x-requested-with': 'aurelia' }, body: JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) throw Object.assign(new Error(j.error || 'Request failed'), { status: r.status });
    return j;
  };
  // Safe DOM builder: text is never parsed as HTML (user-supplied names reach the admin console).
  const el = (tag, props = {}, ...kids) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) k === 'class' ? e.className = v : k.startsWith('on') ? e.addEventListener(k.slice(2), v) : e.setAttribute(k, v);
    kids.flat().forEach(c => e.append(c instanceof Node ? c : document.createTextNode(c ?? '')));
    return e;
  };
  const msg = (t, cls) => { const m = $('msg'); if (m) { m.textContent = t; m.className = 'msg ' + (cls || ''); } };
  const page = document.body.dataset.page;
  const statusTag = s => el('span', { class: 'tag ' + (s === 'completed' ? 'ok' : s === 'pending' ? 'warn' : 'bad') }, s);
  $('logout')?.addEventListener('click', async e => { e.preventDefault(); await api('logout', {}).catch(() => {}); location.href = '/login'; });

  if (!page) { // legal tabs
    const tabs = $('tabs'); if (!tabs) return;
    const show = t => { document.querySelectorAll('.doc').forEach(d => d.hidden = d.id !== t); tabs.querySelectorAll('button').forEach(b => b.classList.toggle('on', b.dataset.t === t)); };
    tabs.addEventListener('click', e => { const t = e.target.dataset?.t; if (t) { show(t); history.replaceState(null, '', '#' + t); } });
    if (location.hash) show(location.hash.slice(1));
  }

  if (page === 'login') {
    let reg = location.hash === '#register';
    const sync = () => {
      $('name-wrap').hidden = $('terms-wrap').hidden = !reg; $('go').textContent = reg ? 'Create demo account' : 'Sign in';
      $('t-login').classList.toggle('on', !reg); $('t-reg').classList.toggle('on', reg);
      $('pwhint').textContent = reg ? '(min. 12 characters)' : ''; $('pw').autocomplete = reg ? 'new-password' : 'current-password'; msg('');
    };
    $('t-login').onclick = e => { e.preventDefault(); reg = false; sync(); };
    $('t-reg').onclick = e => { e.preventDefault(); reg = true; sync(); };
    sync();
    $('f').addEventListener('submit', async e => {
      e.preventDefault(); $('go').disabled = true; msg(reg ? 'Creating account…' : 'Verifying…');
      try {
        const body = { email: $('email').value, password: $('pw').value };
        if (reg) { if (!$('agree').checked) throw new Error('Please accept the demo terms.'); body.name = $('name').value; await api('register', body); }
        await api('login', { email: body.email, password: body.password }); msg('Welcome ✓', 'ok');
        const me = await api('me'); location.href = me.admin ? '/admin' : '/dashboard';
      } catch (x) { msg(x.message, 'bad'); }
      $('go').disabled = false;
    });
  }

  if (page === 'dashboard') {
    const guard = x => { if (x.status === 401) location.href = '/login'; else throw x; };
    ['EUR','USD','GBP','CHF','JPY','AED','CAD','AUD','SEK','NOK','PLN','TRY','INR','SGD','BRL','ZAR'].forEach(c => $('cur').append(el('option', { value: c }, c)));
    let shown = null;
    const load = async () => {
      const me = await api('me').catch(guard); const a = me.accounts[0];
      $('who').textContent = me.name; $('iban').textContent = a.iban.replace(/(.{4})/g, '$1 ').trim(); $('frozen').hidden = !me.frozen;
      if (shown !== a.balance) { const from = shown ?? 0; shown = a.balance; countUp($('bal'), 1, 900, k => eur(from + (a.balance - from) * k)); setTimeout(() => $('bal').textContent = eur(a.balance), 950); }
      const t = await api('transactions');
      $('tx').replaceChildren(...t.entries.map((e, i) => el('tr', { class: 'row', style: `--i:${Math.min(i, 12)}` }, el('td', {}, date(e.ts)), el('td', {}, e.desc), el('td', { class: 'mono ' + (e.amount < 0 ? 'neg' : 'pos'), style: 'text-align:right' }, eur(e.amount)), el('td', { class: 'mono', style: 'text-align:right' }, eur(e.balance_after)))));
      $('tr').replaceChildren(...[...t.transfers].reverse().map((x, i) => el('tr', { class: 'row', style: `--i:${Math.min(i, 12)}` }, el('td', {}, date(x.created)), el('td', {}, x.to_name), el('td', {}, x.kind), el('td', {}, statusTag(x.status)), el('td', { class: 'mono', style: 'text-align:right' }, eur(x.amount)))));
      observeReveal();
    };
    let qt;
    const quote = () => { clearTimeout(qt); qt = setTimeout(async () => {
      const amt = +$('amount').value; if (!(amt > 0) || !$('to_iban').value) { $('quote').textContent = ''; return; }
      try { const q = await api('quote', { to_name: 'x', to_iban: $('to_iban').value, amount: amt, currency: $('cur').value });
        $('quote').textContent = `${q.kind} · fee ${eur(q.fee)} · recipient gets ${(q.target_amount / 100).toLocaleString('en-GB', { minimumFractionDigits: 2 })} ${$('cur').value}`; } catch {}
    }, 250); };
    ['amount', 'to_iban', 'cur'].forEach(i => $(i).addEventListener('input', quote));
    $('send').addEventListener('submit', async e => {
      e.preventDefault(); msg('Signing and sending…');
      try {
        const r = await api('transfer', { to_name: $('to_name').value, to_iban: $('to_iban').value, amount: +$('amount').value, currency: $('cur').value, note: $('note').value });
        msg(r.status === 'completed' ? 'Sent instantly ✓' : 'Submitted — awaiting operations review ✓', 'ok'); $('send').reset(); $('quote').textContent = ''; load();
      } catch (x) { x.status === 401 ? guard(x) : msg(x.message, 'bad'); }
    });
    load(); setInterval(load, 8000);
  }

  if (page === 'admin') {
    const act = async (path, body) => { try { await api(path, body); msg('Done ✓', 'ok'); load(); } catch (x) { msg(x.message, 'bad'); } };
    const load = async () => {
      let o; try { o = await api('admin/overview'); } catch { location.href = '/login'; return; }
      $('s-users').textContent = o.users.filter(u => !u.admin).length; $('s-total').textContent = eur(o.total_balance); $('s-pend').textContent = o.pending;
      $('trs').replaceChildren(...o.transfers.map(t => el('tr', {}, el('td', {}, '#' + t.id), el('td', {}, t.from_user || ''), el('td', {}, t.to_name + ' · ' + t.to_iban),
        el('td', {}, t.kind + (t.target_currency !== 'EUR' ? ' → ' + t.target_currency : '')), el('td', { class: 'mono' }, eur(t.amount)), el('td', {}, statusTag(t.status)),
        el('td', {}, t.status === 'pending' ? [el('button', { class: 'btn sm primary', onclick: () => act(`admin/transfer/${t.id}/approve`, {}) }, 'Approve'), ' ', el('button', { class: 'btn sm danger', onclick: () => act(`admin/transfer/${t.id}/reject`, {}) }, 'Reject')] : ''))));
      $('usr').replaceChildren(...o.users.filter(u => !u.admin).map(u => {
        const a = u.accounts[0], amt = el('input', { type: 'number', step: '0.01', placeholder: '+100 / -50', style: 'width:110px;padding:8px' }), why = el('input', { placeholder: 'reason', style: 'width:140px;padding:8px' });
        return el('tr', {}, el('td', {}, u.name + ' ', el('span', { class: 'mono', style: 'color:var(--mut)' }, u.email), u.frozen ? el('span', { class: 'tag bad' }, 'frozen') : ''),
          el('td', { class: 'mono' }, a ? a.iban : ''), el('td', { class: 'mono' }, a ? eur(a.balance) : ''),
          el('td', {}, a ? [amt, ' ', why, ' ', el('button', { class: 'btn sm', onclick: () => act(`admin/account/${a.id}/adjust`, { amount: +amt.value, reason: why.value }) }, 'Apply')] : ''),
          el('td', {}, el('button', { class: 'btn sm danger', onclick: () => act(`admin/user/${u.id}/freeze`, { frozen: !u.frozen }) }, u.frozen ? 'Unfreeze' : 'Freeze')));
      }));
      const l = await fetch('/api/admin/ledger').then(r => r.json());
      $('chain').textContent = l.valid ? `✓ ${l.total} blocks verified (SHA3-256 + ML-DSA-65)` : `✗ chain broken at block ${l.first_bad}`; $('chain').className = 'tag ' + (l.valid ? 'ok' : 'bad');
      $('led').replaceChildren(...l.blocks.map(b => el('tr', {}, el('td', {}, '#' + b.idx), el('td', {}, date(b.ts)), el('td', {}, b.event), el('td', { style: 'color:var(--mut)' }, b.hash.slice(0, 16) + '…'), el('td', { style: 'color:var(--c1)' }, 'sig ' + b.sig_len + ' B'))));
      $('who').textContent = 'Operations'; observeReveal();
    };
    load(); setInterval(load, 8000);
  }
})();
