/* TalkTalk — single-page app (no framework, no build step, no third parties). */
(function () {
  'use strict';

  // ---------------------------------------------------------------------------
  // Constants
  // ---------------------------------------------------------------------------

  var AVATARS = ['🔥', '👀', '🦋', '🍒', '🌙', '⚡', '🫧', '🐈', '🍋', '💌', '🌻', '🎧'];
  var ACCENTS = [
    { id: 'ember', label: 'Ember', hex: '#ff5a1f' },
    { id: 'butter', label: 'Butter', hex: '#e2a100' },
    { id: 'moss', label: 'Moss', hex: '#2f6b4f' },
    { id: 'sky', label: 'Sky', hex: '#2d7fd3' },
    { id: 'lilac', label: 'Lilac', hex: '#7c5ce0' },
    { id: 'rose', label: 'Rose', hex: '#e05676' }
  ];
  var RESERVED = ['admin', 'api', 'login', 'join', 'inbox', 'settings', 'wall', 'u', 'demo', 'privacy', 'about', 'help', 'support', 'talktalk', 'root', 'null', 'undefined'];

  var ICON_PATHS = {
    arrow: '<path d="M4 10h12M11 5l5 5-5 5"/>',
    check: '<path d="M4 10.5l4 4 8-9"/>',
    lock: '<rect x="4.5" y="9" width="11" height="8" rx="2.5"/><path d="M7 9V6.8a3 3 0 0 1 6 0V9"/>',
    copy: '<rect x="7" y="7" width="9" height="9" rx="2"/><path d="M4 13V6a2 2 0 0 1 2-2h7"/>',
    share: '<path d="M10 13V3M6.5 6.5L10 3l3.5 3.5M4 11v4a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2v-4"/>',
    trash: '<path d="M4 6h12M8 6V4h4v2M6 6l.7 10h6.6L14 6M8.5 9v4M11.5 9v4"/>',
    send: '<path d="M3 10l14-6-4.5 13-3-5.5L3 10z"/><path d="M9.5 11.5L17 4"/>',
    spark: '<path d="M10 2.5c1.6 2.8 4.8 4.5 4.8 8.2a4.8 4.8 0 0 1-9.6 0c0-2.2 1.4-3.7 2.2-6 .9 1.2 1.5 2.2 1.7 3.5.6-1.8.9-3.6.9-5.7z"/>',
    info: '<circle cx="10" cy="10" r="7.5"/><path d="M10 9v5M10 6.2v.1"/>',
    external: '<path d="M8 4H4v12h12v-4M11 4h5v5M16 4l-7 7"/>',
    pause: '<rect x="5" y="4" width="3.5" height="12" rx="1"/><rect x="11.5" y="4" width="3.5" height="12" rx="1"/>',
    inbox: '<path d="M3 11l2-6h10l2 6v4a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 15v-4z"/><path d="M3 11h4l1 2h4l1-2h4"/>',
    sliders: '<path d="M4 6h8M15 6h1M4 14h1M8 14h8"/><circle cx="13.5" cy="6" r="2"/><circle cx="6.5" cy="14" r="2"/>',
    close: '<path d="M5 5l10 10M15 5L5 15"/>',
    link: '<path d="M8.5 11.5a3 3 0 0 0 4.2 0l2.4-2.4a3 3 0 0 0-4.2-4.2L9.7 6"/><path d="M11.5 8.5a3 3 0 0 0-4.2 0l-2.4 2.4a3 3 0 0 0 4.2 4.2l1.2-1.2"/>'
  };

  // ---------------------------------------------------------------------------
  // DOM helpers
  // ---------------------------------------------------------------------------

  function h(tag, attrs) {
    var el = document.createElement(tag);
    if (attrs) {
      Object.keys(attrs).forEach(function (key) {
        var value = attrs[key];
        if (value === null || value === undefined || value === false) return;
        if (key === 'class') el.className = value;
        else if (key === 'text') el.textContent = value;
        else if (key === 'html') el.innerHTML = value; // trusted constants only
        else if (key === 'dataset') { Object.keys(value).forEach(function (dk) { el.dataset[dk] = value[dk]; }); }
        else if (key === 'style') {
          if (typeof value === 'string') el.setAttribute('style', value);
          else Object.keys(value).forEach(function (sk) { el.style.setProperty(sk, value[sk]); });
        }
        else if (key.indexOf('on') === 0 && typeof value === 'function') el.addEventListener(key.slice(2).toLowerCase(), value);
        else if (typeof value === 'boolean') { if (value) el.setAttribute(key, ''); }
        else el.setAttribute(key, value);
      });
    }
    for (var i = 2; i < arguments.length; i++) appendChild(el, arguments[i]);
    return el;
  }

  function appendChild(parent, child) {
    if (child === null || child === undefined || child === false) return;
    if (Array.isArray(child)) { child.forEach(function (item) { appendChild(parent, item); }); return; }
    if (child instanceof Node) parent.appendChild(child);
    else parent.appendChild(document.createTextNode(String(child)));
  }

  function iconHTML(name, size) {
    var px = size || 16;
    return '<span class="icon" aria-hidden="true" style="width:' + px + 'px;height:' + px + 'px"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">' + (ICON_PATHS[name] || '') + '</svg></span>';
  }

  function icon(name, size) {
    var span = document.createElement('span');
    span.className = 'icon';
    span.setAttribute('aria-hidden', 'true');
    var px = size || 16;
    span.style.width = px + 'px';
    span.style.height = px + 'px';
    span.innerHTML = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">' + (ICON_PATHS[name] || '') + '</svg>';
    return span;
  }

  function $(id) { return document.getElementById(id); }
  function setText(id, value) { var el = $(id); if (el) el.textContent = value; }

  function reducedOrLite() {
    var glass = window.TTGlass && window.TTGlass.state;
    return (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) || (glass && !glass.on);
  }

  function scrollBehavior() { return reducedOrLite() ? 'auto' : 'smooth'; }

  // ---------------------------------------------------------------------------
  // Formatting
  // ---------------------------------------------------------------------------

  function timeAgo(ms) {
    if (!ms) return '';
    var diff = Math.max(0, Date.now() - ms);
    var minutes = Math.floor(diff / 60000);
    if (minutes < 1) return 'just now';
    if (minutes < 60) return minutes + 'm ago';
    var hours = Math.floor(minutes / 60);
    if (hours < 24) return hours + 'h ago';
    var days = Math.floor(hours / 24);
    if (days < 7) return days + 'd ago';
    try { return new Date(ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }); }
    catch (err) { return days + 'd ago'; }
  }

  function fullDate(ms) {
    try { return new Date(ms).toLocaleString(undefined, { month: 'short', day: 'numeric', year: 'numeric', hour: 'numeric', minute: '2-digit' }); }
    catch (err) { return ''; }
  }

  function charCount(value) { return Array.from(value || '').length; }

  function normalizeHandlePreview(raw) {
    return String(raw || '').toLowerCase().replace(/[^a-z0-9_]/g, '').slice(0, 20);
  }

  // ---------------------------------------------------------------------------
  // API
  // ---------------------------------------------------------------------------

  async function api(path, options) {
    options = options || {};
    var init = { method: options.method || 'GET', credentials: 'same-origin', headers: {} };
    if (options.body !== undefined) {
      init.headers['content-type'] = 'application/json';
      init.body = JSON.stringify(options.body);
    }
    if (options.signal) init.signal = options.signal;
    var res;
    try {
      res = await fetch(path, init);
    } catch (err) {
      if (err && err.name === 'AbortError') throw err;
      var netErr = new Error("Can't reach the server. Check your connection and try again.");
      netErr.status = 0;
      throw netErr;
    }
    if (res.status === 204) return null;
    var data = null;
    try { data = await res.json(); } catch (err) { data = null; }
    if (!res.ok) {
      var info = (data && data.error) || {};
      var apiErr = new Error(info.message || 'Something went wrong. Try again.');
      apiErr.status = res.status;
      apiErr.code = info.code || 'error';
      apiErr.field = info.field || null;
      throw apiErr;
    }
    return data;
  }

  async function copyText(value) {
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(value);
        return true;
      }
    } catch (err) { /* fall through to legacy copy */ }
    try {
      var area = document.createElement('textarea');
      area.value = value;
      area.setAttribute('readonly', '');
      area.style.position = 'fixed';
      area.style.left = '-9999px';
      document.body.appendChild(area);
      area.select();
      var ok = document.execCommand('copy');
      area.remove();
      return ok;
    } catch (err) { return false; }
  }

  async function copyLink(url, message) {
    var ok = await copyText(url);
    toast(ok ? (message || 'Link copied — go cause some trouble.') : "Couldn't copy automatically. Copy it from the address bar.");
  }

  function profileUrl(handle) { return location.origin + '/u/' + encodeURIComponent(handle); }

  // ---------------------------------------------------------------------------
  // State
  // ---------------------------------------------------------------------------

  var me = null; // { user, pending, published }
  var routeToken = 0;
  var inbox = { tab: 'pending', pending: [], published: [], loading: true, error: null };
  var headerCta = null;
  var main = null;

  // ---------------------------------------------------------------------------
  // Toast
  // ---------------------------------------------------------------------------

  function toast(message, options) {
    options = options || {};
    var stack = $('toasts');
    if (!stack) return;
    var node = h('div', { class: 'toast' }, h('span', { class: 'toast-dot', 'aria-hidden': 'true' }), h('span', { text: message }));
    stack.appendChild(node);
    while (stack.children.length > 3) stack.removeChild(stack.firstElementChild);
    window.setTimeout(function () {
      node.classList.add('is-leaving');
      window.setTimeout(function () { if (node.parentNode) node.parentNode.removeChild(node); }, 240);
    }, options.duration || 3400);
  }

  // ---------------------------------------------------------------------------
  // Header, navigation, routing
  // ---------------------------------------------------------------------------

  function updateHeader() {
    if (!headerCta) return;
    var long = headerCta.querySelector('.cta-long');
    var short = headerCta.querySelector('.cta-short');
    if (me) {
      headerCta.setAttribute('href', '/inbox');
      if (long) long.textContent = 'Open inbox';
      if (short) short.textContent = 'Inbox';
    } else {
      headerCta.setAttribute('href', '/join');
      if (long) long.textContent = 'Claim your page';
      if (short) short.textContent = 'Claim page';
    }
  }

  function updateNav(pathname) {
    var navMap = { home: pathname === '/', wall: pathname === '/wall', demo: pathname === '/u/demo' };
    document.querySelectorAll('[data-nav]').forEach(function (link) {
      if (navMap[link.dataset.nav]) link.setAttribute('aria-current', 'page');
      else link.removeAttribute('aria-current');
    });
  }

  function setTitle(title) { document.title = title; }

  function matchRoute(pathname) {
    if (pathname === '/' || pathname === '') return { name: 'home' };
    if (pathname === '/wall') return { name: 'wall' };
    if (pathname === '/join') return { name: 'join' };
    if (pathname === '/login') return { name: 'login' };
    if (pathname === '/inbox') return { name: 'inbox' };
    if (pathname === '/privacy') return { name: 'privacy' };
    var profileMatch = pathname.match(/^\/u\/([^/]+)\/?$/);
    if (profileMatch) {
      var handle;
      try { handle = decodeURIComponent(profileMatch[1]).toLowerCase(); } catch (err) { handle = ''; }
      return { name: 'profile', handle: handle };
    }
    return { name: 'notfound' };
  }

  function navigate(to, options) {
    options = options || {};
    var url;
    try { url = new URL(to, location.origin); } catch (err) { return; }
    if (url.origin !== location.origin) { location.href = to; return; }
    var next = url.pathname + url.search + url.hash;
    var current = location.pathname + location.search + location.hash;
    if (next !== current) {
      if (options.replace) history.replaceState({}, '', next);
      else history.pushState({}, '', next);
    }
    render(url.pathname, url.searchParams, { scroll: options.scroll !== false, focus: !options.noFocus });
  }

  function render(pathname, query, options) {
    options = options || {};
    var token = ++routeToken;
    var route = matchRoute(pathname);
    document.body.dataset.route = route.name;
    updateNav(pathname);
    if (options.scroll !== false) window.scrollTo(0, 0);
    if (main) main.classList.remove('page-enter');
    try {
      if (route.name === 'home') renderHome(token);
      else if (route.name === 'wall') renderWall(token);
      else if (route.name === 'join') renderJoin(token, query);
      else if (route.name === 'login') renderLogin(token, query);
      else if (route.name === 'inbox') renderInbox(token);
      else if (route.name === 'privacy') renderPrivacy(token);
      else if (route.name === 'profile') renderProfile(token, route.handle, query);
      else renderNotFound(token, { handle: null });
    } catch (err) {
      renderErrorState("Something went sideways while drawing this page.", function () { render(location.pathname, new URLSearchParams(location.search), options); });
      return;
    }
    if (main && ['home', 'wall', 'join', 'login', 'privacy'].indexOf(route.name) !== -1) {
      main.classList.add('page-enter');
    }
    if (options.focus && main) {
      try { main.focus({ preventScroll: true }); } catch (err) { /* older browsers */ }
    }
  }

  // ---------------------------------------------------------------------------
  // Shared card builders
  // ---------------------------------------------------------------------------

  function answerCard(item, options) {
    options = options || {};
    var p = item.profile || {};
    var accent = p.accent || 'ember';
    var card = h('article', { class: 'answer-card glass', dataset: { accent: accent } },
      h('div', { class: 'answer-top' },
        h('span', { class: 'anon-tag' }, h('span', { class: 'anon-badge', 'aria-hidden': 'true', text: '?' }), 'anonymous asked'),
        h('time', { class: 'answer-time', datetime: new Date(item.answered_at).toISOString(), title: fullDate(item.answered_at), text: timeAgo(item.answered_at) })
      ),
      h('p', { class: 'answer-q', text: item.body }),
      h('div', { class: 'answer-divider' }),
      h('div', { class: 'answer-a-wrap' }, h('p', { class: 'answer-a', text: item.answer }))
    );
    if (options.showProfile !== false) {
      var href = '/u/' + encodeURIComponent(p.handle || '');
      card.appendChild(
        h('a', { class: 'answer-by', href: href, 'data-link': '' },
          h('span', { class: 'avatar-sm', 'aria-hidden': 'true', text: p.avatar || '🔥' }),
          h('span', { class: 'answer-by-text' },
            h('span', { class: 'answer-name', text: p.display_name || p.handle || '' }),
            h('span', { class: 'answer-handle', text: '@' + (p.handle || '') })
          )
        )
      );
    }
    return card;
  }

  function emptyAnswersState(profile) {
    var askButton = null;
    if (profile.accepting) {
      askButton = h('button', {
        class: 'btn btn-ink btn-sm', type: 'button',
        onclick: function () {
          var ta = $('ask-body');
          if (ta) {
            try { ta.scrollIntoView({ behavior: scrollBehavior(), block: 'center' }); } catch (err) { ta.scrollIntoView(); }
            ta.focus({ preventScroll: true });
          }
        }
      }, 'Ask the first question', icon('arrow', 15));
    }
    return h('div', { class: 'empty-card' },
      h('div', { class: 'state-badge', 'aria-hidden': 'true' }, icon('spark', 22)),
      h('h3', { text: 'No answers yet.' }),
      h('p', { text: profile.handle === 'demo' ? 'The demo page is still warming up.' : profile.display_name + " hasn't been grilled in public yet. Ask the first question — it only takes one." }),
      askButton
    );
  }

  // ---------------------------------------------------------------------------
  // Home
  // ---------------------------------------------------------------------------

  function renderHome(token) {
    setTitle('TalkTalk — Get grilled. Stay anonymous.');
    main.innerHTML =
      '<section class="hero">' +
        '<div class="container">' +
          '<div class="eyebrow glass"><span class="eyebrow-dot"></span> Anonymous Q&A · no account to ask</div>' +
          '<h1 class="hero-title">Get <em>grilled</em><span class="hero-dot">.</span></h1>' +
          '<p class="hero-sub">Anonymous questions. Public answers. Zero clout. One link, and your people can finally say it to your face — without showing theirs.</p>' +
          '<div class="hero-ctas">' +
            '<a class="btn btn-ink btn-lg" href="/join" data-link>Claim your page ' + iconHTML('arrow', 16) + '</a>' +
            '<a class="btn glass btn-lg" href="/u/demo" data-link>Peek at the demo</a>' +
          '</div>' +
          '<div class="hero-micro"><span>No email</span><span>No app</span><span>No asker identity stored</span></div>' +
          '<div class="hero-stage">' +
            '<div class="hero-lens" aria-hidden="true"></div>' +
            '<div class="qa-float glass" data-accent="ember" aria-hidden="true">' +
              '<div class="qa-float-label"><span class="anon-badge" style="width:20px;height:20px;font-size:10px">?</span> anonymously asked</div>' +
              '<p class="qa-float-q">what\'s a hill you will die on?</p>' +
              '<div class="qa-float-divider"></div>' +
              '<p class="qa-float-a">Voice notes over 45 seconds are podcasts. Send a calendar invite next time.</p>' +
              '<div class="qa-float-by"><span class="avatar-sm" aria-hidden="true">🔥</span> Mira answered · 3d ago</div>' +
            '</div>' +
            '<div class="notif-float glass" aria-hidden="true"><span class="eyebrow-dot"></span> 1 new question <span class="notif-time">· just now</span></div>' +
            '<div class="ask-demo glass" data-accent="ember">' +
              '<div class="ask-demo-head">' +
                '<span class="ask-avatar" aria-hidden="true">🔥</span>' +
                '<div><div class="ask-demo-title">Ask Mira anything</div><div class="ask-demo-sub">demo page · anonymous</div></div>' +
              '</div>' +
              '<form id="hero-ask-form" novalidate>' +
                '<div class="ask-demo-field">' +
                  '<label class="sr-only" for="hero-ask-input">Try a question for Mira</label>' +
                  '<textarea id="hero-ask-input" rows="2" maxlength="280" placeholder="what\'s the most unhinged thing you\'ve done for a crush?"></textarea>' +
                  '<div class="ask-demo-foot">' +
                    '<span class="ask-demo-privacy">' + iconHTML('lock', 13) + ' No name. No account. No trace.</span>' +
                    '<button class="btn btn-ink btn-sm" type="submit">Send it ' + iconHTML('arrow', 15) + '</button>' +
                  '</div>' +
                '</div>' +
              '</form>' +
            '</div>' +
          '</div>' +
          '<div class="stats-strip">' +
            '<div class="stat"><div class="stat-num">0</div><div class="stat-label">identities stored for askers</div></div>' +
            '<div class="stat"><div class="stat-num">1</div><div class="stat-label">link to share everywhere</div></div>' +
            '<div class="stat"><div class="stat-num"><em>100%</em></div><div class="stat-label">control over what goes public</div></div>' +
          '</div>' +
        '</div>' +
      '</section>' +

      '<section class="section" id="how">' +
        '<div class="container">' +
          '<div class="section-head"><span class="mono-label">Fig. 01 — how it works</span><span class="mono-label">Three steps · zero small talk</span></div>' +
          '<h2 class="section-title">Three steps. <em>Zero</em> small talk.</h2>' +
          '<div class="steps-grid">' +
            '<article class="step-card glass" data-accent="ember">' +
              '<div class="step-top"><span class="step-num">01</span><span class="step-tag">Claim</span></div>' +
              '<div class="step-visual"><div class="mini-url"><span class="dot"></span> talk.gigsourcehub.app/u/<b>you</b></div></div>' +
              '<h3 class="step-title">Claim your link</h3>' +
              '<p class="step-copy">Pick a handle and a password. No email, no verification loop, no “confirm you\'re human” maze. Your page is live in about twenty seconds.</p>' +
            '</article>' +
            '<article class="step-card glass" data-accent="moss">' +
              '<div class="step-top"><span class="step-num">02</span><span class="step-tag">Share</span></div>' +
              '<div class="step-visual"><div class="mini-bubbles"><span class="mini-bubble">are you actually okay?</span><span class="mini-bubble mine">asking for a friend</span></div></div>' +
              '<h3 class="step-title">Share it everywhere</h3>' +
              '<p class="step-copy">Drop it in your bio, a group chat, or a story. People ask without an account and without a name — just the thing they\'ve been meaning to ask.</p>' +
            '</article>' +
            '<article class="step-card glass" data-accent="sky">' +
              '<div class="step-top"><span class="step-num">03</span><span class="step-tag">Answer</span></div>' +
              '<div class="step-visual"><div class="mini-toggle-row"><span>accepting questions</span><span class="switch-track" aria-hidden="true"><span class="switch-thumb"></span></span></div></div>' +
              '<h3 class="step-title">Answer on your terms</h3>' +
              '<p class="step-copy">Every question lands privately. Publish the ones you love, delete the rest, pause whenever. You have the final say.</p>' +
            '</article>' +
          '</div>' +
        '</div>' +
      '</section>' +

      '<section class="section" id="wall-preview">' +
        '<div class="container">' +
          '<div class="section-head"><span class="mono-label">Fig. 02 — the wall</span><a class="section-link" href="/wall" data-link>See the whole wall ' + iconHTML('arrow', 13) + '</a></div>' +
          '<h2 class="section-title">Fresh off the <em>grill.</em></h2>' +
          '<p class="section-lead">Real answers to anonymous questions. Start with the demo, then watch real pages roll in.</p>' +
          '<div class="answer-grid" id="home-wall" aria-live="polite"><p class="mono-label">Loading the latest…</p></div>' +
        '</div>' +
      '</section>' +

      '<section class="cta-band">' +
        '<div class="container">' +
          '<div class="cta-panel glass">' +
            '<span class="cta-orb" aria-hidden="true"></span><span class="cta-orb two" aria-hidden="true"></span>' +
            '<span class="mono-label cta-kicker">Your turn</span>' +
            '<h2 class="cta-title">Your inbox, but make it <em>mysterious.</em></h2>' +
            '<p class="cta-sub">Claim a page, share one link, and find out what people have been too polite to ask you. No email, no app, no awkward eye contact.</p>' +
            '<div class="cta-actions">' +
              '<a class="btn btn-ink btn-lg" href="/join" data-link>Claim your page ' + iconHTML('arrow', 16) + '</a>' +
              '<a class="btn glass btn-lg" href="/u/demo" data-link>Explore the demo</a>' +
            '</div>' +
          '</div>' +
        '</div>' +
      '</section>';

    var heroForm = $('hero-ask-form');
    if (heroForm) {
      heroForm.addEventListener('submit', function (event) {
        event.preventDefault();
        var input = $('hero-ask-input');
        var value = input ? input.value.trim() : '';
        if (value) navigate('/u/demo?ask=' + encodeURIComponent(value.slice(0, 280)));
        else navigate('/u/demo');
      });
    }
    loadHomeWall(token);
  }

  async function loadHomeWall(token) {
    var mount = $('home-wall');
    if (!mount) return;
    try {
      var data = await api('/api/wall?limit=3');
      if (token !== routeToken) return;
      var target = $('home-wall');
      if (!target) return;
      target.innerHTML = '';
      if (!data.items || !data.items.length) {
        target.appendChild(h('p', { class: 'mono-label', text: 'The wall is quiet for now. Be the first to get grilled.' }));
        return;
      }
      data.items.forEach(function (item) { target.appendChild(answerCard(item, { showProfile: true })); });
    } catch (err) {
      if (token !== routeToken) return;
      var fallback = $('home-wall');
      if (fallback) {
        fallback.innerHTML = '';
        fallback.appendChild(h('p', { class: 'mono-label', text: "The wall didn't load. Refresh to try again." }));
      }
    }
  }

  // ---------------------------------------------------------------------------
  // Profile
  // ---------------------------------------------------------------------------

  async function renderProfile(token, handle, query) {
    setTitle('Opening page — TalkTalk');
    main.innerHTML = '<div class="container"><div class="boot" style="min-height:44vh"><span class="boot-mark" aria-hidden="true">t</span><span class="boot-text">opening page…</span></div></div>';
    if (!handle) { renderNotFound(token, { handle: null }); return; }
    try {
      var data = await api('/api/profiles/' + encodeURIComponent(handle) + '?limit=20');
      if (token !== routeToken) return;
      renderProfileView(data, query);
    } catch (err) {
      if (token !== routeToken) return;
      if (err.status === 404) renderNotFound(token, { handle: handle });
      else renderErrorState(err.message, function () { renderProfile(token, handle, query); });
    }
  }

  function renderProfileView(data, query) {
    var p = data.profile;
    var answers = data.answers || [];
    var nextCursor = data.next_cursor || null;
    setTitle(p.display_name + ' (@' + p.handle + ') — TalkTalk');

    var page = h('div', { class: 'container profile-page' });
    var top = h('section', { class: 'profile-top', dataset: { accent: p.accent || 'ember' } });

    var kicker = h('div', { class: 'profile-kicker' },
      h('div', { class: 'eyebrow glass' },
        h('span', { class: 'eyebrow-dot' }),
        p.handle === 'demo' ? 'Demo page · ask anything' : 'Public page · ask anonymously'
      )
    );
    top.appendChild(kicker);

    top.appendChild(h('div', { class: 'profile-head' },
      h('div', { class: 'avatar-tile', 'aria-hidden': 'true', text: p.avatar || '🔥' }),
      h('div', { class: 'profile-title-wrap' },
        h('h1', { class: 'profile-name', text: p.display_name }),
        h('div', { class: 'profile-handle' }, '@' + p.handle)
      )
    ));

    if (p.bio) top.appendChild(h('p', { class: 'profile-bio', text: p.bio }));

    var meta = h('div', { class: 'profile-meta' });
    meta.appendChild(h('span', { class: 'meta-pill' + (p.accepting ? '' : ' is-paused') },
      h('span', { class: 'dot-live', 'aria-hidden': 'true' }),
      p.accepting ? 'Accepting questions' : 'Questions paused'
    ));
    meta.appendChild(h('span', { class: 'meta-pill', text: p.published + (p.published === 1 ? ' answer' : ' answers') }));
    if (p.handle === 'demo') {
      meta.appendChild(h('span', { class: 'meta-pill is-demo' }, h('span', { class: 'dot-live', 'aria-hidden': 'true' }), 'Example page'));
    }
    var shareUrl = profileUrl(p.handle);
    var shareLabel = location.host + '/u/' + p.handle;
    meta.appendChild(h('button', {
      class: 'profile-share', type: 'button', title: 'Copy your page link',
      onclick: function () { copyLink(shareUrl); }
    }, icon('copy', 13), 'Share page'));
    top.appendChild(meta);
    page.appendChild(top);

    // Ask column
    var askCol = h('div', { class: 'ask-col' });
    var askCard = h('section', { class: 'ask-card glass', dataset: { accent: p.accent || 'ember' }, 'aria-label': 'Ask a question' });
    askCard.appendChild(h('div', { class: 'ask-head' },
      h('span', { class: 'ask-avatar', 'aria-hidden': 'true', text: p.avatar || '🔥' }),
      h('div', {},
        h('h2', { class: 'ask-prompt', text: p.prompt || ('Ask ' + p.display_name + ' anything.') }),
        h('div', { class: 'ask-sub', text: 'anonymous · no account needed' })
      )
    ));
    if (p.handle === 'demo') {
      askCard.appendChild(h('div', { class: 'demo-note' },
        icon('info', 15),
        h('span', { text: 'This is an example page. Questions sent here land in a demo void — claim your page to start real conversations.' })
      ));
    }

    var askBody = h('div', { class: 'ask-body' });
    askCard.appendChild(askBody);

    function mountAskForm(prefill) {
      askBody.innerHTML = '';
      if (!p.accepting) {
        askBody.appendChild(h('div', { class: 'ask-state' },
          h('div', { class: 'state-badge', 'aria-hidden': 'true' }, icon('pause', 20)),
          h('h3', { text: p.display_name + ' is taking a breather.' }),
          h('p', { text: 'New questions are paused right now. Check back soon — good questions keep.' })
        ));
        return;
      }

      var textarea = h('textarea', {
        class: 'ask-textarea', id: 'ask-body', name: 'body', maxlength: '280', rows: '4',
        placeholder: p.handle === 'demo' ? 'Type something you would not ask out loud…' : 'Ask ' + p.display_name + ' something you would not ask out loud…',
        'aria-describedby': 'ask-error'
      });
      var counter = h('span', { class: 'char-count', 'aria-hidden': 'true', text: '0 / 280' });
      var honeypot = h('div', { class: 'hp-field', 'aria-hidden': 'true' },
        h('label', { for: 'ask-website', text: 'Website' }),
        h('input', { id: 'ask-website', name: 'website', type: 'text', tabindex: '-1', autocomplete: 'off' })
      );
      var formError = h('p', { class: 'form-error', id: 'ask-error', role: 'alert' });
      var submitBtn = h('button', { class: 'btn btn-ink', type: 'submit' }, 'Send it anonymously', icon('arrow', 15));

      var form = h('form', { class: 'ask-form', novalidate: true },
        honeypot,
        h('div', { class: 'ask-input-wrap' }, textarea, counter),
        formError,
        h('div', { class: 'ask-foot' },
          h('span', { class: 'ask-privacy' }, icon('lock', 13), 'No name. No account. No trace.'),
          submitBtn
        )
      );

      function updateCount() {
        var n = charCount(textarea.value);
        counter.textContent = n + ' / 280';
        counter.classList.toggle('is-warn', n >= 250);
      }
      textarea.addEventListener('input', function () { textarea.removeAttribute('aria-invalid'); updateCount(); });

      form.addEventListener('submit', async function (event) {
        event.preventDefault();
        formError.textContent = '';
        var body = textarea.value.trim();
        if (charCount(body) < 2) {
          formError.textContent = 'Give me a little more than that.';
          textarea.setAttribute('aria-invalid', 'true');
          textarea.focus();
          return;
        }
        submitBtn.disabled = true;
        submitBtn.classList.add('is-busy');
        submitBtn.textContent = 'Sending…';
        try {
          await api('/api/profiles/' + encodeURIComponent(p.handle) + '/questions', {
            method: 'POST',
            body: { body: body, website: honeypot.querySelector('input').value }
          });
          showAskSuccess();
        } catch (err) {
          formError.textContent = err.message;
          if (err.status === 403 && err.code === 'not_accepting') {
            window.setTimeout(function () { mountAskForm(); }, 1800);
          }
          submitBtn.disabled = false;
          submitBtn.classList.remove('is-busy');
          submitBtn.innerHTML = '';
          submitBtn.appendChild(document.createTextNode('Send it anonymously'));
          submitBtn.appendChild(icon('arrow', 15));
        }
      });

      askBody.appendChild(form);
      if (prefill) {
        textarea.value = prefill.slice(0, 280);
        updateCount();
      }
    }

    function showAskSuccess() {
      askBody.innerHTML = '';
      var isDemo = p.handle === 'demo';
      askBody.appendChild(h('div', { class: 'ask-state' },
        h('div', { class: 'state-badge ember', 'aria-hidden': 'true' }, icon('check', 22)),
        h('h3', { text: isDemo ? 'Sent into the demo void.' : 'Sent. Now it\'s up to ' + p.display_name + '.' }),
        h('p', { text: isDemo ? 'This is an example page, so nobody is checking that inbox. Claim your page to start real conversations.' : 'Your question is in their private inbox. If they answer, it shows up here — without your name on it.' }),
        h('button', {
          class: 'btn btn-ghost btn-sm', type: 'button',
          onclick: function () { mountAskForm(''); var ta = $('ask-body'); if (ta) ta.focus(); }
        }, 'Ask another')
      ));
    }

    var prefill = query && query.get ? query.get('ask') : '';
    mountAskForm(p.accepting ? (prefill || '') : '');

    // Share row (always available, even when paused)
    var nativeShare = typeof navigator.share === 'function';
    var shareRow = h('div', { class: 'share-row' },
      h('button', { class: 'share-btn', type: 'button', 'aria-label': 'Copy page link', onclick: function () { copyLink(shareUrl); } },
        h('span', { class: 'share-url', text: shareLabel }),
        icon('copy', 15)
      )
    );
    if (nativeShare) {
      shareRow.appendChild(h('button', {
        class: 'icon-btn glass', type: 'button', 'aria-label': 'Share this page', title: 'Share this page',
        onclick: async function () {
          try {
            await navigator.share({ title: p.display_name + ' on TalkTalk', text: p.prompt || ('Ask ' + p.display_name + ' anything anonymously.'), url: shareUrl });
          } catch (err) { if (!err || err.name !== 'AbortError') copyLink(shareUrl); }
        }
      }, icon('share', 18)));
    }
    askCard.appendChild(shareRow);
    askCol.appendChild(askCard);

    // Feed column
    var feedCol = h('div', { class: 'feed-col' });
    var countLabel = p.published + (p.published === 1 ? ' answer' : ' answers');
    feedCol.appendChild(h('div', { class: 'feed-head' },
      h('h2', { class: 'feed-title' }, 'Answered, ', h('em', { text: 'in public.' })),
      h('span', { class: 'feed-count', id: 'feed-count', text: countLabel })
    ));
    var list = h('div', { class: 'answer-list', id: 'profile-answers' });
    var moreWrap = h('div', { class: 'load-more-wrap', id: 'profile-more-wrap', hidden: !nextCursor });
    var moreBtn = h('button', { class: 'btn glass', type: 'button', text: 'Load more answers' });
    moreWrap.appendChild(moreBtn);
    feedCol.appendChild(list);
    feedCol.appendChild(moreWrap);

    function paintAnswers(items, append) {
      if (!append) list.innerHTML = '';
      items.forEach(function (item) { list.appendChild(answerCard(item, { showProfile: false })); });
    }

    if (answers.length) paintAnswers(answers, false);
    else list.appendChild(emptyAnswersState(p));

    moreBtn.addEventListener('click', async function () {
      if (!nextCursor) return;
      moreBtn.disabled = true;
      moreBtn.textContent = 'Loading…';
      try {
        var pageData = await api('/api/profiles/' + encodeURIComponent(p.handle) + '/answers?before=' + encodeURIComponent(nextCursor) + '&limit=20');
        if (document.body.dataset.route !== 'profile' || !$('profile-answers')) return;
        paintAnswers(pageData.items || [], true);
        nextCursor = pageData.next_cursor || null;
        moreWrap.hidden = !nextCursor;
        moreBtn.disabled = false;
        moreBtn.textContent = 'Load more answers';
      } catch (err) {
        moreBtn.disabled = false;
        moreBtn.textContent = 'Load more answers';
        toast(err.message);
      }
    });

    var grid = h('div', { class: 'profile-grid' }, askCol, feedCol);
    page.appendChild(grid);
    main.innerHTML = '';
    main.appendChild(page);
    main.classList.add('page-enter');
  }

  // ---------------------------------------------------------------------------
  // Wall
  // ---------------------------------------------------------------------------

  function renderWall(token) {
    setTitle('The Wall — TalkTalk');
    main.innerHTML =
      '<div class="container wall-page">' +
        '<header class="wall-hero">' +
          '<div class="eyebrow glass"><span class="eyebrow-dot"></span> The wall · updated live</div>' +
          '<h1 class="wall-title">The <em>wall.</em></h1>' +
          '<p class="wall-sub">Anonymous questions, answered in public. Browse what people are brave enough to ask — and what their people are brave enough to answer.</p>' +
          '<div class="wall-meta"><span class="mono-label" id="wall-count">Loading…</span></div>' +
        '</header>' +
        '<div class="wall-grid" id="wall-grid" aria-live="polite"></div>' +
        '<div class="load-more-wrap" id="wall-more-wrap" hidden><button class="btn glass" id="wall-more" type="button">Load more answers</button></div>' +
      '</div>';

    var grid = $('wall-grid');
    var moreWrap = $('wall-more-wrap');
    var moreBtn = $('wall-more');
    var cursor = null;
    var shown = 0;

    function paint(items, append) {
      if (!append) { grid.innerHTML = ''; shown = 0; }
      items.forEach(function (item) { grid.appendChild(answerCard(item, { showProfile: true })); shown++; });
      setText('wall-count', shown + (shown === 1 ? ' answer' : ' answers') + ' · newest first');
    }

    async function load(before, append) {
      moreBtn.disabled = true;
      moreBtn.textContent = 'Loading…';
      try {
        var url = '/api/wall?limit=12' + (before ? '&before=' + encodeURIComponent(before) : '');
        var data = await api(url);
        if (token !== routeToken) return;
        paint(data.items || [], append);
        cursor = data.next_cursor || null;
        moreWrap.hidden = !cursor;
        moreBtn.disabled = false;
        moreBtn.textContent = 'Load more answers';
      } catch (err) {
        if (token !== routeToken) return;
        if (!append) {
          grid.innerHTML = '';
          grid.appendChild(h('div', { class: 'empty-card' },
            h('h3', { text: "The wall didn't load." }),
            h('p', { text: err.message }),
            h('button', { class: 'btn btn-ink btn-sm', type: 'button', onclick: function () { load(null, false); } }, 'Try again')
          ));
          setText('wall-count', 'Unavailable');
        } else {
          moreBtn.disabled = false;
          moreBtn.textContent = 'Load more answers';
          toast(err.message);
        }
      }
    }

    moreBtn.addEventListener('click', function () { if (cursor) load(cursor, true); });
    load(null, false);
  }

  // ---------------------------------------------------------------------------
  // Join / Login
  // ---------------------------------------------------------------------------

  function setFieldError(form, field, message) {
    var err = form.querySelector('#err-' + field);
    if (err) err.textContent = message || '';
    var input = form.querySelector('[name="' + field + '"]');
    if (input) {
      if (message) input.setAttribute('aria-invalid', 'true');
      else input.removeAttribute('aria-invalid');
      var wrap = input.closest('.input-prefix-wrap');
      if (wrap) wrap.classList.toggle('is-invalid', !!message);
    }
  }

  function clearFormErrors(form) {
    form.querySelectorAll('.field-error').forEach(function (el) { el.textContent = ''; });
    form.querySelectorAll('[aria-invalid="true"]').forEach(function (el) { el.removeAttribute('aria-invalid'); });
    form.querySelectorAll('.input-prefix-wrap.is-invalid').forEach(function (el) { el.classList.remove('is-invalid'); });
    var top = form.querySelector('.form-error');
    if (top) top.textContent = '';
  }

  function renderJoin(token, query) {
    if (me) { navigate('/inbox', { replace: true, noFocus: true }); return; }
    setTitle('Claim your page — TalkTalk');
    var prefillHandle = normalizeHandlePreview(query && query.get ? (query.get('handle') || '') : '');
    main.innerHTML =
      '<div class="container">' +
        '<div class="auth-page">' +
          '<div class="auth-grid">' +
            '<section class="auth-editorial">' +
              '<span class="mono-label">Claim your page</span>' +
              '<h1 class="auth-title">Get your own <em>link.</em></h1>' +
              '<p class="auth-copy">One link in your bio, one nosy group chat, and suddenly everyone has questions. You answer the ones worth answering.</p>' +
              '<div class="preview-card glass" aria-label="Live preview of your page">' +
                '<div class="preview-head">' +
                  '<span class="preview-avatar" id="join-preview-avatar" data-accent="ember" aria-hidden="true">🔥</span>' +
                  '<div><div class="preview-name" id="join-preview-name">Your name</div><div class="preview-handle" id="join-preview-handle">@yourhandle</div></div>' +
                '</div>' +
                '<div class="preview-prompt" id="join-preview-prompt">Ask me anything. I can take it.</div>' +
                '<div class="preview-bar"><span><span class="dot-live"></span> accepting questions</span><span>Live preview</span></div>' +
              '</div>' +
            '</section>' +
            '<section class="auth-card glass" aria-labelledby="join-title">' +
              '<div class="auth-card-head"><h2 id="join-title">Claim your page</h2><p>No email. No phone. Just a handle and a password.</p></div>' +
              '<form class="form" id="join-form" novalidate>' +
                '<div class="field">' +
                  '<label class="field-label" for="join-name">Display name</label>' +
                  '<input class="input" id="join-name" name="display_name" type="text" maxlength="40" autocomplete="nickname" placeholder="Mira Chen" required aria-describedby="err-display_name">' +
                  '<p class="field-error" id="err-display_name" aria-live="polite"></p>' +
                '</div>' +
                '<div class="field">' +
                  '<label class="field-label" for="join-handle">Handle</label>' +
                  '<div class="input-prefix-wrap" id="join-handle-wrap">' +
                    '<span class="input-prefix"><span class="prefix-long">talk.gigsourcehub.app/u/</span><span class="prefix-short">/u/</span></span>' +
                    '<input class="input" id="join-handle" name="handle" type="text" maxlength="20" autocomplete="username" autocapitalize="none" spellcheck="false" placeholder="mira" required aria-describedby="join-handle-hint err-handle">' +
                  '</div>' +
                  '<p class="hint" id="join-handle-hint">3–20 characters. lowercase letters, numbers, underscores.</p>' +
                  '<p class="field-error" id="err-handle" aria-live="polite"></p>' +
                '</div>' +
                '<div class="field">' +
                  '<label class="field-label" for="join-password">Password <span class="opt">8+ characters</span></label>' +
                  '<div class="password-wrap">' +
                    '<input class="input" id="join-password" name="password" type="password" maxlength="128" autocomplete="new-password" placeholder="Something you\'ll remember" required aria-describedby="join-pass-hint err-password">' +
                    '<button class="password-toggle" type="button" data-toggle-password="join-password" aria-label="Show password">Show</button>' +
                  '</div>' +
                  '<p class="hint" id="join-pass-hint">No email, no reset — pick something you\'ll remember.</p>' +
                  '<p class="field-error" id="err-password" aria-live="polite"></p>' +
                '</div>' +
                '<p class="form-error" id="join-form-error" role="alert"></p>' +
                '<button class="btn btn-ink btn-block btn-lg" id="join-submit" type="submit">Claim my page ' + iconHTML('arrow', 16) + '</button>' +
              '</form>' +
              '<p class="auth-alt">Already have a page? <a href="/login" data-link>Sign in</a></p>' +
            '</section>' +
          '</div>' +
        '</div>' +
      '</div>';

    var form = $('join-form');
    var nameInput = $('join-name');
    var handleInput = $('join-handle');
    var passInput = $('join-password');
    var submit = $('join-submit');

    if (prefillHandle) handleInput.value = prefillHandle;

    function syncPreview() {
      setText('join-preview-name', nameInput.value.trim() || 'Your name');
      setText('join-preview-handle', '@' + (normalizeHandlePreview(handleInput.value) || 'yourhandle'));
      var promptText = nameInput.value.trim() ? 'Ask ' + nameInput.value.trim() + ' anything. I can take it.' : 'Ask me anything. I can take it.';
      setText('join-preview-prompt', promptText);
    }
    nameInput.addEventListener('input', syncPreview);
    handleInput.addEventListener('input', syncPreview);
    syncPreview();

    form.addEventListener('submit', async function (event) {
      event.preventDefault();
      clearFormErrors(form);
      var displayName = nameInput.value.trim();
      var handle = handleInput.value.trim().toLowerCase();
      var password = passInput.value;
      var firstInvalid = null;

      if (!displayName) { setFieldError(form, 'display_name', 'Add a display name.'); firstInvalid = firstInvalid || nameInput; }
      if (!/^[a-z][a-z0-9_]{2,19}$/.test(handle)) {
        setFieldError(form, 'handle', '3–20 characters, starting with a letter. lowercase a–z, 0–9, _ only.');
        firstInvalid = firstInvalid || handleInput;
      } else if (RESERVED.indexOf(handle) !== -1) {
        setFieldError(form, 'handle', 'That handle is reserved. Try another one.');
        firstInvalid = firstInvalid || handleInput;
      }
      if (password.length < 8) { setFieldError(form, 'password', 'Use at least 8 characters for your password.'); firstInvalid = firstInvalid || passInput; }
      if (firstInvalid) { firstInvalid.focus(); return; }

      submit.disabled = true;
      submit.classList.add('is-busy');
      submit.textContent = 'Claiming your page…';
      try {
        var data = await api('/api/auth/register', { method: 'POST', body: { handle: handle, display_name: displayName, password: password } });
        me = data;
        updateHeader();
        toast('Your page is live. Share it before you lose your nerve.');
        navigate('/inbox', { replace: true });
      } catch (err) {
        if (err.field) setFieldError(form, err.field, err.message);
        else if (err.code === 'conflict') setFieldError(form, 'handle', err.message);
        else $('join-form-error').textContent = err.message;
        submit.disabled = false;
        submit.classList.remove('is-busy');
        submit.innerHTML = '';
        submit.appendChild(document.createTextNode('Claim my page'));
        submit.appendChild(icon('arrow', 16));
        if (err.field === 'handle' || err.code === 'conflict') handleInput.focus();
        else if (err.field === 'password') passInput.focus();
        else if (err.field === 'display_name') nameInput.focus();
      }
    });
  }

  function renderLogin(token, query) {
    if (me) { navigate('/inbox', { replace: true, noFocus: true }); return; }
    setTitle('Sign in — TalkTalk');
    main.innerHTML =
      '<div class="container">' +
        '<div class="auth-page">' +
          '<div class="auth-grid">' +
            '<section class="auth-editorial">' +
              '<span class="mono-label">Owner access</span>' +
              '<h1 class="auth-title">Back to your <em>inbox.</em></h1>' +
              '<p class="auth-copy">Pick up where you left off. Your questions are exactly where you left them — nosy as ever.</p>' +
              '<ul class="auth-points">' +
                '<li class="auth-point"><span class="tick">' + iconHTML('check', 11) + '</span> Only you can read pending questions</li>' +
                '<li class="auth-point"><span class="tick">' + iconHTML('check', 11) + '</span> Answers go live the moment you publish them</li>' +
                '<li class="auth-point"><span class="tick">' + iconHTML('check', 11) + '</span> No email, no reset — handle and password only</li>' +
              '</ul>' +
            '</section>' +
            '<section class="auth-card glass" aria-labelledby="login-title">' +
              '<div class="auth-card-head"><h2 id="login-title">Sign in</h2><p>Your handle and password. That\'s the whole password-reset policy.</p></div>' +
              '<form class="form" id="login-form" novalidate>' +
                '<div class="field">' +
                  '<label class="field-label" for="login-handle">Handle</label>' +
                  '<div class="input-prefix-wrap" id="login-handle-wrap">' +
                    '<span class="input-prefix">@</span>' +
                    '<input class="input" id="login-handle" name="handle" type="text" maxlength="20" autocomplete="username" autocapitalize="none" spellcheck="false" placeholder="mira" required aria-describedby="err-handle">' +
                  '</div>' +
                  '<p class="field-error" id="err-handle" aria-live="polite"></p>' +
                '</div>' +
                '<div class="field">' +
                  '<label class="field-label" for="login-password">Password</label>' +
                  '<div class="password-wrap">' +
                    '<input class="input" id="login-password" name="password" type="password" maxlength="128" autocomplete="current-password" placeholder="Your password" required aria-describedby="err-password">' +
                    '<button class="password-toggle" type="button" data-toggle-password="login-password" aria-label="Show password">Show</button>' +
                  '</div>' +
                  '<p class="field-error" id="err-password" aria-live="polite"></p>' +
                '</div>' +
                '<p class="form-error" id="login-form-error" role="alert"></p>' +
                '<button class="btn btn-ink btn-block btn-lg" id="login-submit" type="submit">Open my inbox ' + iconHTML('arrow', 16) + '</button>' +
              '</form>' +
              '<p class="auth-alt">New here? <a href="/join" data-link>Claim your page</a></p>' +
            '</section>' +
          '</div>' +
        '</div>' +
      '</div>';

    var form = $('login-form');
    var handleInput = $('login-handle');
    var passInput = $('login-password');
    var submit = $('login-submit');

    form.addEventListener('submit', async function (event) {
      event.preventDefault();
      clearFormErrors(form);
      var handle = handleInput.value.trim().toLowerCase();
      var password = passInput.value;
      var firstInvalid = null;
      if (!handle) { setFieldError(form, 'handle', 'Enter your handle.'); firstInvalid = handleInput; }
      if (!password) { setFieldError(form, 'password', 'Enter your password.'); firstInvalid = firstInvalid || passInput; }
      if (firstInvalid) { firstInvalid.focus(); return; }

      submit.disabled = true;
      submit.classList.add('is-busy');
      submit.textContent = 'Opening your inbox…';
      try {
        var data = await api('/api/auth/login', { method: 'POST', body: { handle: handle, password: password } });
        me = data;
        updateHeader();
        toast('Welcome back, ' + me.user.display_name + '.');
        var next = query && query.get ? query.get('next') : '';
        if (!next || next.charAt(0) !== '/' || next.charAt(1) === '/') next = '/inbox';
        navigate(next, { replace: true });
      } catch (err) {
        $('login-form-error').textContent = err.message;
        submit.disabled = false;
        submit.classList.remove('is-busy');
        submit.innerHTML = '';
        submit.appendChild(document.createTextNode('Open my inbox'));
        submit.appendChild(icon('arrow', 16));
      }
    });
  }

  // ---------------------------------------------------------------------------
  // Inbox
  // ---------------------------------------------------------------------------

  async function renderInbox(token) {
    setTitle('Your inbox — TalkTalk');
    main.innerHTML = '<div class="container"><div class="boot" style="min-height:44vh"><span class="boot-mark" aria-hidden="true">t</span><span class="boot-text">unlocking your inbox…</span></div></div>';
    try {
      var data = await api('/api/auth/me');
      if (token !== routeToken) return;
      me = data;
      updateHeader();
    } catch (err) {
      if (token !== routeToken) return;
      if (err.status === 401) { me = null; updateHeader(); navigate('/login?next=/inbox', { replace: true, noFocus: true }); return; }
      renderErrorState(err.message, function () { renderInbox(token); });
      return;
    }
    renderInboxShell();
    loadInboxData(token);
  }

  function renderInboxShell() {
    var u = me.user;
    inbox.tab = ['pending', 'published', 'settings'].indexOf(location.hash.slice(1)) !== -1 ? location.hash.slice(1) : 'pending';
    inbox.pending = [];
    inbox.published = [];
    inbox.loading = true;

    main.innerHTML =
      '<div class="container inbox-page">' +
        '<div class="inbox-intro">' +
          '<span class="mono-label">Owner dashboard</span>' +
          '<h1 class="inbox-title">Your <em>inbox.</em></h1>' +
          '<p class="inbox-sub">Questions land here privately. Answer the ones worth answering — or delete the rest without guilt.</p>' +
        '</div>' +
        '<section class="inbox-profile-card glass" aria-label="Your page">' +
          '<div class="inbox-identity">' +
            '<span class="inbox-avatar" id="inbox-avatar" aria-hidden="true"></span>' +
            '<div class="inbox-id-text">' +
              '<div class="inbox-id-name" id="inbox-name"></div>' +
              '<div class="inbox-id-handle" id="inbox-handle"></div>' +
              '<div class="link-pill"><span class="link-text" id="inbox-link-text"></span><button type="button" id="inbox-copy">Copy</button></div>' +
            '</div>' +
          '</div>' +
          '<div class="inbox-profile-actions">' +
            '<div class="inbox-mini-stats">' +
              '<span class="mini-stat"><b id="inbox-stat-pending">0</b> pending</span>' +
              '<span class="mini-stat"><b id="inbox-stat-published">0</b> published</span>' +
            '</div>' +
            '<a class="btn btn-ghost btn-sm" id="inbox-view-page" href="/u/" data-link>View page ' + iconHTML('external', 14) + '</a>' +
          '</div>' +
        '</section>' +
        '<div class="tabs glass" role="tablist" aria-label="Inbox sections">' +
          '<button class="tab" role="tab" id="tab-pending" aria-controls="panel-pending" aria-selected="true" data-tab="pending">Pending <span class="tab-count" id="count-pending">0</span></button>' +
          '<button class="tab" role="tab" id="tab-published" aria-controls="panel-published" aria-selected="false" data-tab="published" tabindex="-1">Published <span class="tab-count" id="count-published">0</span></button>' +
          '<button class="tab" role="tab" id="tab-settings" aria-controls="panel-settings" aria-selected="false" data-tab="settings" tabindex="-1">Settings</button>' +
        '</div>' +
        '<div id="inbox-panels">' +
          '<section class="inbox-panel" id="panel-pending" role="tabpanel" aria-labelledby="tab-pending"><div class="inbox-list" id="pending-list"></div></section>' +
          '<section class="inbox-panel" id="panel-published" role="tabpanel" aria-labelledby="tab-published" hidden><div class="inbox-list" id="published-list"></div></section>' +
          '<section class="inbox-panel" id="panel-settings" role="tabpanel" aria-labelledby="tab-settings" hidden></section>' +
        '</div>' +
      '</div>';

    main.classList.add('page-enter');
    fillInboxProfile();
    $('inbox-copy').addEventListener('click', function () { copyLink(profileUrl(me.user.handle)); });
    $('inbox-view-page').setAttribute('href', '/u/' + encodeURIComponent(me.user.handle));

    var tabs = Array.prototype.slice.call(document.querySelectorAll('.tab'));
    tabs.forEach(function (tabBtn) {
      tabBtn.addEventListener('click', function () { activateTab(tabBtn.dataset.tab, { focus: false }); });
      tabBtn.addEventListener('keydown', function (event) {
        var index = tabs.indexOf(tabBtn);
        var nextIndex = null;
        if (event.key === 'ArrowRight') nextIndex = (index + 1) % tabs.length;
        else if (event.key === 'ArrowLeft') nextIndex = (index - 1 + tabs.length) % tabs.length;
        else if (event.key === 'Home') nextIndex = 0;
        else if (event.key === 'End') nextIndex = tabs.length - 1;
        if (nextIndex !== null) {
          event.preventDefault();
          activateTab(tabs[nextIndex].dataset.tab, { focus: true });
        }
      });
    });
    activateTab(inbox.tab, { focus: false, keepHash: true });
  }

  function fillInboxProfile() {
    if (!me) return;
    var u = me.user;
    var avatar = $('inbox-avatar');
    if (avatar) { avatar.textContent = u.avatar; avatar.dataset.accent = u.accent; }
    setText('inbox-name', u.display_name);
    setText('inbox-handle', '@' + u.handle);
    setText('inbox-link-text', location.host + '/u/' + u.handle);
    var view = $('inbox-view-page');
    if (view) view.setAttribute('href', '/u/' + encodeURIComponent(u.handle));
    var topCard = document.querySelector('.inbox-profile-card');
    if (topCard) topCard.dataset.accent = u.accent;
  }

  function activateTab(tab, options) {
    options = options || {};
    inbox.tab = tab;
    document.querySelectorAll('.tab').forEach(function (btn) {
      var selected = btn.dataset.tab === tab;
      btn.setAttribute('aria-selected', selected ? 'true' : 'false');
      btn.tabIndex = selected ? 0 : -1;
    });
    ['pending', 'published', 'settings'].forEach(function (name) {
      var panel = $('panel-' + name);
      if (panel) panel.hidden = name !== tab;
    });
    if (!options.keepHash) history.replaceState({}, '', '/inbox' + (tab === 'pending' ? '' : '#' + tab));
    if (tab === 'settings') renderSettingsPanel();
    else refreshInboxSilently();
    if (options.focus) { var btn = $('tab-' + tab); if (btn) btn.focus(); }
  }

  function syncCounts() {
    var pending = inbox.pending.length;
    var published = inbox.published.length;
    if (me) { me.pending = pending; me.published = published; }
    setText('inbox-stat-pending', String(pending));
    setText('inbox-stat-published', String(published));
    setText('count-pending', String(pending));
    setText('count-published', String(published));
  }

  async function loadInboxData(token) {
    inbox.loading = true;
    inbox.error = null;
    var pendingMount = $('pending-list');
    var publishedMount = $('published-list');
    if (pendingMount) pendingMount.innerHTML = '<div class="boot" style="min-height:22vh"><span class="boot-mark" aria-hidden="true">t</span><span class="boot-text">reading the room…</span></div>';
    if (publishedMount) publishedMount.innerHTML = '';
    try {
      var results = await Promise.all([api('/api/inbox?status=pending'), api('/api/inbox?status=published')]);
      if (token !== routeToken) return;
      inbox.pending = results[0].items || [];
      inbox.published = results[1].items || [];
      inbox.loading = false;
      syncCounts();
      renderPending();
      renderPublished();
    } catch (err) {
      if (token !== routeToken) return;
      if (err.status === 401) { me = null; updateHeader(); navigate('/login?next=/inbox', { replace: true, noFocus: true }); return; }
      inbox.loading = false;
      inbox.error = err.message;
      renderInboxError(err.message);
    }
  }

  var inboxRefreshing = false;

  // Quietly pull new questions when the owner comes back to the tab. Skips
  // while an answer composer is open so typing is never interrupted.
  async function refreshInboxSilently() {
    if (document.body.dataset.route !== 'inbox') return;
    if (inboxRefreshing || inbox.loading) return;
    if (document.querySelector('.composer')) return;
    inboxRefreshing = true;
    try {
      var results = await Promise.all([api('/api/inbox?status=pending'), api('/api/inbox?status=published')]);
      if (document.body.dataset.route !== 'inbox') return;
      var nextPending = results[0].items || [];
      var nextPublished = results[1].items || [];
      var changed = nextPending.length !== inbox.pending.length || nextPublished.length !== inbox.published.length ||
        nextPending.some(function (q, i) { return !inbox.pending[i] || inbox.pending[i].id !== q.id; });
      if (!changed) return;
      var grew = nextPending.length > inbox.pending.length;
      inbox.pending = nextPending;
      inbox.published = nextPublished;
      syncCounts();
      renderPending();
      renderPublished();
      toast(grew ? 'New question in your inbox.' : 'Inbox refreshed.');
    } catch (err) {
      // Stay quiet; the page keeps showing the last good state.
    } finally {
      inboxRefreshing = false;
    }
  }

  function renderInboxError(message) {
    var mount = $('pending-list');
    if (!mount) return;
    mount.innerHTML = '';
    mount.appendChild(h('div', { class: 'empty-inbox glass' },
      h('div', { class: 'state-badge', 'aria-hidden': 'true' }, icon('info', 22)),
      h('h3', { text: "Your inbox didn't load." }),
      h('p', { text: message }),
      h('div', { class: 'empty-actions' },
        h('button', { class: 'btn btn-ink btn-sm', type: 'button', onclick: function () { loadInboxData(routeToken); } }, 'Try again')
      )
    ));
  }

  function renderPending() {
    if (inbox.loading) return;
    var mount = $('pending-list');
    if (!mount) return;
    mount.innerHTML = '';
    if (!inbox.pending.length) {
      mount.appendChild(emptyInbox('pending'));
      return;
    }
    inbox.pending.forEach(function (item) { mount.appendChild(pendingCard(item)); });
  }

  function renderPublished() {
    if (inbox.loading) return;
    var mount = $('published-list');
    if (!mount) return;
    mount.innerHTML = '';
    if (!inbox.published.length) {
      mount.appendChild(emptyInbox('published'));
      return;
    }
    inbox.published.forEach(function (item) { mount.appendChild(publishedCard(item)); });
  }

  function emptyInbox(kind) {
    if (kind === 'pending') {
      return h('div', { class: 'empty-inbox glass' },
        h('div', { class: 'state-badge', 'aria-hidden': 'true' }, icon('inbox', 22)),
        h('h3', { text: 'Nothing to grill yet.' }),
        h('p', { text: 'Share your link and watch the questions roll in. You can pause questions anytime from Settings.' }),
        h('div', { class: 'empty-actions' },
          h('button', { class: 'btn btn-ink btn-sm', type: 'button', onclick: function () { copyLink(profileUrl(me.user.handle), 'Link copied — go drop it somewhere nosy.'); } }, icon('copy', 15), 'Copy my link'),
          h('a', { class: 'btn btn-ghost btn-sm', href: '/u/' + encodeURIComponent(me.user.handle), 'data-link': '' }, 'Preview page')
        )
      );
    }
    return h('div', { class: 'empty-inbox glass' },
      h('div', { class: 'state-badge', 'aria-hidden': 'true' }, icon('spark', 22)),
      h('h3', { text: 'No public answers yet.' }),
      h('p', { text: 'Open a pending question and hit publish. It will show up here, on your page, and on the wall.' }),
      h('div', { class: 'empty-actions' },
        h('button', { class: 'btn btn-ink btn-sm', type: 'button', onclick: function () { activateTab('pending', { focus: false }); } }, 'Go to pending')
      )
    );
  }

  function confirmDeleteRow(label, onConfirm) {
    var row = h('div', { class: 'confirm-row' });
    function paintConfirm() {
      row.innerHTML = '';
      row.appendChild(h('span', { class: 'confirm-text', text: label }));
      row.appendChild(h('button', { class: 'btn btn-danger btn-sm', type: 'button', text: 'Yes, delete', onclick: onConfirm }));
      row.appendChild(h('button', { class: 'btn btn-ghost btn-sm', type: 'button', text: 'Keep it', onclick: paintIdle }));
    }
    var idleButtons = [];
    function paintIdle() {
      row.innerHTML = '';
      idleButtons.forEach(function (b) { row.appendChild(b); });
    }
    return {
      node: row,
      setButtons: function (buttons) { idleButtons = buttons; },
      ask: paintConfirm,
      idle: paintIdle
    };
  }

  function pendingCard(item) {
    var card = h('article', { class: 'inbox-card glass', dataset: { id: item.id } });
    card.appendChild(h('p', { class: 'inbox-q', text: item.body }));
    card.appendChild(h('div', { class: 'inbox-meta' },
      h('span', { class: 'status-chip pending', text: 'Pending' }),
      h('time', { datetime: new Date(item.created_at).toISOString(), title: fullDate(item.created_at), text: 'Arrived ' + timeAgo(item.created_at) })
    ));

    var answerBtn = h('button', { class: 'btn btn-ink btn-sm', type: 'button' }, 'Answer', icon('arrow', 15));
    var deleteBtn = h('button', { class: 'btn btn-ghost btn-sm', type: 'button' }, 'Delete');
    var actions = h('div', { class: 'inbox-actions' });
    var confirm = confirmDeleteRow('Delete this question?', async function () {
      deleteBtn.disabled = true;
      answerBtn.disabled = true;
      try {
        await api('/api/questions/' + encodeURIComponent(item.id), { method: 'DELETE' });
        inbox.pending = inbox.pending.filter(function (q) { return q.id !== item.id; });
        syncCounts();
        renderPending();
        toast('Question deleted. No trace.');
      } catch (err) {
        toast(err.message);
        confirm.idle();
        deleteBtn.disabled = false;
        answerBtn.disabled = false;
      }
    });
    confirm.setButtons([deleteBtn]);
    deleteBtn.addEventListener('click', function () { confirm.ask(); });
    actions.appendChild(answerBtn);
    actions.appendChild(confirm.node);
    confirm.idle();
    card.appendChild(actions);

    var composerHost = h('div', { hidden: true });
    card.appendChild(composerHost);

    answerBtn.addEventListener('click', function () {
      actions.hidden = true;
      composerHost.hidden = false;
      composerHost.innerHTML = '';

      var textarea = h('textarea', {
        class: 'ask-textarea', maxlength: '600', rows: '3',
        placeholder: 'Say it with your chest…',
        'aria-label': 'Your answer'
      });
      var counter = h('span', { class: 'char-count', 'aria-hidden': 'true', text: '0 / 600' });
      var err = h('p', { class: 'form-error', role: 'alert' });
      var publishBtn = h('button', { class: 'btn btn-ink btn-sm', type: 'button', text: 'Publish answer' });
      var cancelBtn = h('button', { class: 'btn btn-ghost btn-sm', type: 'button', text: 'Cancel' });

      textarea.addEventListener('input', function () {
        var n = charCount(textarea.value);
        counter.textContent = n + ' / 600';
        counter.classList.toggle('is-warn', n >= 540);
        textarea.removeAttribute('aria-invalid');
      });
      cancelBtn.addEventListener('click', function () {
        composerHost.hidden = true;
        composerHost.innerHTML = '';
        actions.hidden = false;
        answerBtn.focus();
      });
      publishBtn.addEventListener('click', async function () {
        err.textContent = '';
        var answer = textarea.value.trim();
        if (!answer) {
          err.textContent = 'Write an answer first.';
          textarea.setAttribute('aria-invalid', 'true');
          textarea.focus();
          return;
        }
        publishBtn.disabled = true;
        cancelBtn.disabled = true;
        publishBtn.textContent = 'Publishing…';
        try {
          var updated = await api('/api/questions/' + encodeURIComponent(item.id) + '/answer', { method: 'POST', body: { body: answer } });
          inbox.pending = inbox.pending.filter(function (q) { return q.id !== item.id; });
          inbox.published.unshift(updated);
          syncCounts();
          renderPending();
          renderPublished();
          toast('Published. It\'s on your page and the wall.');
        } catch (e) {
          err.textContent = e.message;
          publishBtn.disabled = false;
          cancelBtn.disabled = false;
          publishBtn.textContent = 'Publish answer';
        }
      });

      var composer = h('div', { class: 'composer' },
        h('div', { class: 'ask-input-wrap' }, textarea, counter),
        err,
        h('div', { class: 'composer-foot' },
          h('span', { class: 'ask-privacy' }, icon('lock', 13), 'Goes public with your name on the answer'),
          h('div', { class: 'composer-btns' }, cancelBtn, publishBtn)
        )
      );
      composerHost.appendChild(composer);
      textarea.focus();
    });

    return card;
  }

  function publishedCard(item) {
    var card = h('article', { class: 'inbox-card glass', dataset: { id: item.id } });
    card.appendChild(h('p', { class: 'inbox-q', text: item.body }));
    card.appendChild(h('div', { class: 'inbox-meta' },
      h('span', { class: 'status-chip published', text: 'Published' }),
      h('time', { datetime: new Date(item.answered_at).toISOString(), title: fullDate(item.answered_at), text: timeAgo(item.answered_at) })
    ));
    card.appendChild(h('div', { class: 'answer-a-wrap inbox-published-a' }, h('p', { class: 'answer-a', text: item.answer || '' })));

    var deleteBtn = h('button', { class: 'btn btn-ghost btn-sm', type: 'button' }, 'Delete');
    var actions = h('div', { class: 'inbox-actions' });
    var confirm = confirmDeleteRow('Delete this answer? It disappears from your page and the wall.', async function () {
      deleteBtn.disabled = true;
      try {
        await api('/api/questions/' + encodeURIComponent(item.id), { method: 'DELETE' });
        inbox.published = inbox.published.filter(function (q) { return q.id !== item.id; });
        syncCounts();
        renderPublished();
        toast('Answer deleted. It\'s off your page and the wall.');
      } catch (err) {
        toast(err.message);
        confirm.idle();
        deleteBtn.disabled = false;
      }
    });
    confirm.setButtons([deleteBtn]);
    deleteBtn.addEventListener('click', function () { confirm.ask(); });
    actions.appendChild(confirm.node);
    confirm.idle();
    card.appendChild(actions);
    return card;
  }

  function glassReasonHint() {
    var state = window.TTGlass ? window.TTGlass.state : { on: true, reasons: [], stored: null, supported: true };
    if (state.on) return 'Blur, drifting color, and sheen are on. Turn it off for a flat, instant Lite mode.';
    if (state.reasons.indexOf('unsupported') !== -1) return "This browser doesn't support backdrop blur, so Lite mode is always on.";
    if (state.reasons.length && state.stored !== 'off') {
      var labels = {
        'reduced-motion': 'your device asks for reduced motion',
        'save-data': 'data saver is on',
        'low-power': 'this device has limited memory or CPU'
      };
      var reason = labels[state.reasons[0]] || 'this device prefers a lighter page';
      return 'Lite mode started automatically because ' + reason + '. No blur, no drifting color, no animations — flip it on anytime.';
    }
    return 'Lite mode is on: no blur, no drifting color, no animations. Flip it on anytime.';
  }

  function updateGlassHints() {
    var hint = $('glass-reason-hint');
    if (hint) hint.textContent = glassReasonHint();
  }

  function renderSettingsPanel() {
    var panel = $('panel-settings');
    if (!panel || !me) return;
    var u = me.user;
    var draftAvatar = u.avatar;
    var draftAccent = u.accent;

    panel.innerHTML =
      '<div class="settings-grid">' +
        '<section class="settings-card glass">' +
          '<h3>Your page</h3>' +
          '<p class="settings-sub">This is what people see before they ask you something.</p>' +
          '<div class="settings-preview" data-accent="' + u.accent + '">' +
            '<span class="avatar-sm" id="set-preview-avatar" aria-hidden="true"></span>' +
            '<div><div class="settings-preview-name" id="set-preview-name"></div><div class="settings-preview-handle" id="set-preview-handle"></div></div>' +
          '</div>' +
          '<form class="form" id="settings-form" novalidate>' +
            '<div class="field">' +
              '<label class="field-label" for="set-name">Display name</label>' +
              '<input class="input" id="set-name" name="display_name" type="text" maxlength="40" autocomplete="nickname" required>' +
              '<p class="field-error" id="err-display_name" aria-live="polite"></p>' +
            '</div>' +
            '<div class="field">' +
              '<label class="field-label" for="set-bio">Bio <span class="opt">optional · 160 chars</span></label>' +
              '<textarea class="textarea" id="set-bio" name="bio" maxlength="160" rows="2" placeholder="A line about you, or nothing at all."></textarea>' +
              '<p class="field-error" id="err-bio" aria-live="polite"></p>' +
            '</div>' +
            '<div class="field">' +
              '<label class="field-label" for="set-prompt">Ask prompt</label>' +
              '<input class="input" id="set-prompt" name="prompt" type="text" maxlength="120" required>' +
              '<p class="field-error" id="err-prompt" aria-live="polite"></p>' +
            '</div>' +
            '<div class="picker-row">' +
              '<span class="field-label" id="set-avatars-label">Avatar</span>' +
              '<div class="avatar-picker" id="set-avatars" role="group" aria-labelledby="set-avatars-label"></div>' +
            '</div>' +
            '<div class="picker-row">' +
              '<span class="field-label" id="set-accents-label">Accent</span>' +
              '<div class="accent-picker" id="set-accents" role="group" aria-labelledby="set-accents-label"></div>' +
            '</div>' +
            '<p class="form-error" id="set-form-error" role="alert"></p>' +
            '<div class="settings-actions">' +
              '<button class="btn btn-ink" id="set-save" type="submit">Save changes</button>' +
              '<a class="btn btn-ghost" href="/u/' + encodeURIComponent(u.handle) + '" data-link>Preview page ' + iconHTML('external', 14) + '</a>' +
            '</div>' +
          '</form>' +
        '</section>' +
        '<div class="settings-stack">' +
          '<section class="settings-card glass">' +
            '<h3>Questions & performance</h3>' +
            '<p class="settings-sub">You\'re in charge of the pace — and of how heavy the page feels.</p>' +
            '<div class="switch-row">' +
              '<div class="switch-row-text"><h4>Accept new questions</h4><p>When off, your ask box closes and new questions are politely turned away.</p></div>' +
              '<button class="toggle" id="set-accepting" type="button" role="switch" aria-checked="' + (u.accepting ? 'true' : 'false') + '" aria-label="Accept new questions"><span class="switch-track" aria-hidden="true"><span class="switch-thumb"></span></span><span class="switch-label" aria-hidden="true">' + (u.accepting ? 'On' : 'Off') + '</span></button>' +
            '</div>' +
            '<div class="switch-row">' +
              '<div class="switch-row-text"><h4>Liquid glass effects</h4><p id="glass-reason-hint"></p></div>' +
              '<button class="glass-switch" id="set-glass" type="button" role="switch" aria-checked="true" aria-label="Liquid glass effects"><span class="switch-track" aria-hidden="true"><span class="switch-thumb"></span></span><span class="switch-label" aria-hidden="true">Glass</span></button>' +
            '</div>' +
          '</section>' +
          '<section class="settings-card glass">' +
            '<h3>Share your page</h3>' +
            '<p class="settings-sub">One link. Put it in your bio, a story, or the group chat you\'re scared of.</p>' +
            '<div class="link-pill" style="margin-top:14px"><span class="link-text" id="set-link-text"></span><button type="button" id="set-copy">Copy link</button></div>' +
            '<div class="settings-signout"><p>Signed in on this device. No email, no reset — keep your password safe.</p><button class="btn btn-ghost btn-sm" id="set-signout" type="button">Sign out</button></div>' +
          '</section>' +
        '</div>' +
      '</div>';

    var form = $('settings-form');
    var nameInput = $('set-name');
    var bioInput = $('set-bio');
    var promptInput = $('set-prompt');
    nameInput.value = u.display_name;
    bioInput.value = u.bio || '';
    promptInput.value = u.prompt || '';
    setText('set-link-text', location.host + '/u/' + u.handle);
    var preview = panel.querySelector('.settings-preview');
    var previewAvatar = $('set-preview-avatar');
    var avatarWrap = $('set-avatars');
    var accentWrap = $('set-accents');

    function updateSettingsPreview() {
      if (!preview) return;
      preview.dataset.accent = draftAccent;
      if (previewAvatar) previewAvatar.textContent = draftAvatar;
      setText('set-preview-name', nameInput.value.trim() || 'Your name');
      setText('set-preview-handle', '@' + u.handle);
    }

    AVATARS.forEach(function (emoji) {
      var btn = h('button', {
        class: 'avatar-option', type: 'button', 'aria-pressed': draftAvatar === emoji ? 'true' : 'false', 'aria-label': 'Avatar ' + emoji, title: emoji,
        onclick: function () {
          draftAvatar = emoji;
          avatarWrap.querySelectorAll('.avatar-option').forEach(function (b) { b.setAttribute('aria-pressed', b === btn ? 'true' : 'false'); });
          updateSettingsPreview();
        }
      }, emoji);
      avatarWrap.appendChild(btn);
    });

    ACCENTS.forEach(function (accent) {
      var btn = h('button', {
        class: 'accent-option', type: 'button', style: { '--swatch': accent.hex }, 'aria-pressed': draftAccent === accent.id ? 'true' : 'false', 'aria-label': accent.label + ' accent', title: accent.label,
        onclick: function () {
          draftAccent = accent.id;
          accentWrap.querySelectorAll('.accent-option').forEach(function (b) { b.setAttribute('aria-pressed', b === btn ? 'true' : 'false'); });
          updateSettingsPreview();
        }
      });
      accentWrap.appendChild(btn);
    });

    nameInput.addEventListener('input', updateSettingsPreview);
    updateSettingsPreview();

    var glassBtn = $('set-glass');
    if (glassBtn && window.TTGlass) window.TTGlass.bindToggle(glassBtn);
    updateGlassHints();

    var acceptingBtn = $('set-accepting');
    acceptingBtn.addEventListener('click', async function () {
      var next = acceptingBtn.getAttribute('aria-checked') !== 'true';
      acceptingBtn.disabled = true;
      try {
        var updated = await api('/api/me', { method: 'PATCH', body: { accepting: next } });
        me.user = updated;
        acceptingBtn.setAttribute('aria-checked', next ? 'true' : 'false');
        acceptingBtn.querySelector('.switch-label').textContent = next ? 'On' : 'Off';
        toast(next ? 'Questions are open again.' : 'Questions paused. Your ask box is closed.');
      } catch (err) {
        toast(err.message);
      }
      acceptingBtn.disabled = false;
    });

    form.addEventListener('submit', async function (event) {
      event.preventDefault();
      clearFormErrors(form);
      var displayName = nameInput.value.trim();
      var bio = bioInput.value.trim();
      var prompt = promptInput.value.trim();
      var firstInvalid = null;
      if (!displayName) { setFieldError(form, 'display_name', 'Add a display name.'); firstInvalid = nameInput; }
      if (!prompt) { setFieldError(form, 'prompt', 'Give people a prompt to answer.'); firstInvalid = firstInvalid || promptInput; }
      if (charCount(bio) > 160) { setFieldError(form, 'bio', 'Keep your bio under 160 characters.'); firstInvalid = firstInvalid || bioInput; }
      if (firstInvalid) { firstInvalid.focus(); return; }

      var saveBtn = $('set-save');
      saveBtn.disabled = true;
      saveBtn.classList.add('is-busy');
      saveBtn.textContent = 'Saving…';
      try {
        var updated = await api('/api/me', {
          method: 'PATCH',
          body: { display_name: displayName, bio: bio, prompt: prompt, avatar: draftAvatar, accent: draftAccent }
        });
        me.user = updated;
        fillInboxProfile();
        updateSettingsPreview();
        toast('Saved. Looking good.');
      } catch (err) {
        if (err.field) setFieldError(form, err.field, err.message);
        else $('set-form-error').textContent = err.message;
      }
      saveBtn.disabled = false;
      saveBtn.classList.remove('is-busy');
      saveBtn.textContent = 'Save changes';
    });

    $('set-copy').addEventListener('click', function () { copyLink(profileUrl(me.user.handle)); });
    $('set-signout').addEventListener('click', async function () {
      var btn = $('set-signout');
      btn.disabled = true;
      try { await api('/api/auth/logout', { method: 'POST' }); } catch (err) { /* clear locally regardless */ }
      me = null;
      updateHeader();
      toast('Signed out. Go touch some grass.');
      navigate('/', { replace: true });
    });
  }

  // ---------------------------------------------------------------------------
  // Privacy / 404 / error states
  // ---------------------------------------------------------------------------

  function renderPrivacy(token) {
    setTitle('Privacy — TalkTalk');
    main.innerHTML =
      '<div class="container doc-page">' +
        '<header class="doc-head">' +
          '<span class="mono-label">Privacy, in plain English</span>' +
          '<h1 class="doc-title">Your business is <em>yours.</em></h1>' +
          '<p class="doc-lead">TalkTalk is built so that asking a question never costs you your identity. Here is exactly what lives in the database — and what never does.</p>' +
        '</header>' +
        '<div class="doc-body">' +
          '<div class="doc-callout glass"><strong>The short version:</strong> no email, no names for askers, no trackers, no third-party scripts. The database holds owner handles, password hashes, questions, and answers. That\'s it.</div>' +
          '<section class="doc-section"><h2><span class="num">01</span> What we store</h2>' +
            '<ul>' +
              '<li><strong>For owners:</strong> handle, display name, bio, ask prompt, avatar, accent, an Argon2id password hash, and the time the page was created.</li>' +
              '<li><strong>For questions:</strong> the question text, the answer (once you publish), timestamps, and which page it belongs to.</li>' +
              '<li><strong>For sessions:</strong> a SHA-256 hash of your session token and an expiry date. The raw token lives only in your browser cookie.</li>' +
              '<li><strong>For askers:</strong> the question text and a timestamp. Nothing else.</li>' +
            '</ul>' +
          '</section>' +
          '<section class="doc-section"><h2><span class="num">02</span> What we never collect</h2>' +
            '<ul>' +
              '<li>No email, phone number, legal name, or birthdate — owners included.</li>' +
              '<li>No asker name, account, IP address, user agent, fingerprint, or cookie is stored with a question.</li>' +
              '<li>No analytics, pixels, ad networks, or third-party fonts and CDNs. Every asset is served from this domain.</li>' +
            '</ul>' +
          '</section>' +
          '<section class="doc-section"><h2><span class="num">03</span> Cookies</h2>' +
            '<p>Askers get no cookies from TalkTalk. Owners get exactly one: <code>tt_session</code>, an HttpOnly, SameSite=Lax cookie that keeps you signed in for 30 days. It is never readable by JavaScript and never used for tracking.</p>' +
          '</section>' +
          '<section class="doc-section"><h2><span class="num">04</span> Rate limiting</h2>' +
            '<p>To stop spam, TalkTalk keeps short-lived counters in memory. The key is an HMAC of your connection\'s IP address using a random server key. It is never written to the database, never logged, and vanishes when the window resets or the server restarts.</p>' +
          '</section>' +
          '<section class="doc-section"><h2><span class="num">05</span> What you control</h2>' +
            '<ul>' +
              '<li>Delete any pending question or published answer at any time — it disappears from your page and the wall immediately.</li>' +
              '<li>Pause new questions whenever you want from your inbox settings.</li>' +
              '<li>There is no password reset because there is no email. Pick a password you\'ll remember.</li>' +
            '</ul>' +
          '</section>' +
          '<section class="doc-section"><h2><span class="num">06</span> The honest fine print</h2>' +
            '<p>TalkTalk runs behind Cloudflare and Traefik on Dokploy. Those layers may keep standard operational logs (including IP addresses) outside the application\'s control. TalkTalk\'s own logs record only method, path, status, and timing — never request bodies, question text, or cookies.</p>' +
          '</section>' +
          '<div class="doc-back"><a class="btn glass" href="/" data-link>← Back to TalkTalk</a></div>' +
        '</div>' +
      '</div>';
  }

  function renderNotFound(token, options) {
    options = options || {};
    var handle = options.handle || '';
    setTitle('Page not found — TalkTalk');
    var claimable = handle && /^[a-z][a-z0-9_]{2,19}$/.test(handle) && RESERVED.indexOf(handle) === -1;
    var page = h('div', { class: 'container' },
      h('div', { class: 'notfound' },
        h('div', { class: 'nf-code', 'aria-hidden': 'true', text: '404' }),
        h('h1', { class: 'nf-title', text: handle ? 'This page got left on read.' : 'This page got left on read.' }),
        h('p', { class: 'nf-copy' },
          claimable
            ? '@' + handle + " doesn't exist yet. It's a decent handle, though — want it?"
            : 'The link is broken, the page moved, or the handle is still up for grabs.'
        ),
        h('div', { class: 'nf-actions' },
          claimable
            ? h('a', { class: 'btn btn-ink', href: '/join?handle=' + encodeURIComponent(handle), 'data-link': '' }, 'Claim @' + handle, icon('arrow', 15))
            : h('a', { class: 'btn btn-ink', href: '/', 'data-link': '' }, 'Back home', icon('arrow', 15)),
          h('a', { class: 'btn glass', href: '/wall', 'data-link': '' }, 'Browse the wall')
        )
      )
    );
    main.innerHTML = '';
    main.appendChild(page);
    main.classList.add('page-enter');
  }

  function renderErrorState(message, retry) {
    var page = h('div', { class: 'container' },
      h('div', { class: 'notfound' },
        h('div', { class: 'nf-code', 'aria-hidden': 'true', style: 'font-size:clamp(3rem,8vw,5rem)', text: 'oops.' }),
        h('h1', { class: 'nf-title', text: "That didn't load." }),
        h('p', { class: 'nf-copy', text: message || 'Something went wrong. Check your connection and try again.' }),
        h('div', { class: 'nf-actions' },
          h('button', { class: 'btn btn-ink', type: 'button', onclick: retry }, 'Try again'),
          h('a', { class: 'btn glass', href: '/', 'data-link': '' }, 'Go home')
        )
      )
    );
    main.innerHTML = '';
    main.appendChild(page);
  }

  // ---------------------------------------------------------------------------
  // Boot
  // ---------------------------------------------------------------------------

  async function refreshMe() {
    try {
      var data = await api('/api/auth/me');
      me = data;
    } catch (err) {
      me = null;
    }
    updateHeader();
  }

  async function boot() {
    main = $('main');
    headerCta = $('header-cta');
    var year = $('year');
    if (year) year.textContent = String(new Date().getFullYear());

    if (window.TTGlass) window.TTGlass.bindAll(document);
    document.addEventListener('tt:glass-change', function (event) {
      updateGlassHints();
      if (event.detail && event.detail.userInitiated) {
        toast(event.detail.on ? 'Liquid glass on.' : 'Lite mode on — blur and motion off.');
      }
    });

    // Client-side navigation for internal links.
    document.addEventListener('click', function (event) {
      if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      var link = event.target && event.target.closest ? event.target.closest('a[data-link]') : null;
      if (!link) return;
      var href = link.getAttribute('href');
      if (!href || href.charAt(0) === '#' || link.target === '_blank' || /^[a-z]+:/i.test(href)) return;
      event.preventDefault();
      navigate(href);
    });

    // Password show/hide toggles (delegated so dynamically rendered forms work).
    document.addEventListener('click', function (event) {
      var btn = event.target && event.target.closest ? event.target.closest('.password-toggle') : null;
      if (!btn) return;
      var input = $(btn.dataset.togglePassword);
      if (!input) return;
      var show = input.type === 'password';
      input.type = show ? 'text' : 'password';
      btn.textContent = show ? 'Hide' : 'Show';
      btn.setAttribute('aria-label', show ? 'Hide password' : 'Show password');
    });

    document.addEventListener('visibilitychange', function () {
      if (!document.hidden) refreshInboxSilently();
    });
    window.addEventListener('focus', function () { refreshInboxSilently(); });

    window.addEventListener('popstate', function () {
      var path = location.pathname;
      var query = new URLSearchParams(location.search);
      render(path, query, { scroll: false, focus: false });
    });

    await refreshMe();
    render(location.pathname, new URLSearchParams(location.search), { scroll: false, focus: false });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot);
  else boot();
})();
