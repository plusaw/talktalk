/* talktalk — anonymous chat. No framework, no build step, no third parties. */
(function () {
  'use strict';

  var ICON = {
    send: '<path d="M3 10l14-6-4.5 13-3-5.5L3 10z"/><path d="M9.5 11.5L17 4"/>',
    arrow: '<path d="M4 10h12M11 5l5 5-5 5"/>',
    spark: '<path d="M10 2.5c1.6 2.8 4.8 4.5 4.8 8.2a4.8 4.8 0 0 1-9.6 0c0-2.2 1.4-3.7 2.2-6 .9 1.2 1.5 2.2 1.7 3.5.6-1.8.9-3.6.9-5.7z"/>',
    globe: '<circle cx="10" cy="10" r="7.5"/><path d="M2.7 10h14.6M10 2.5c2 2 3 4.6 3 7.5s-1 5.5-3 7.5c-2-2-3-4.6-3-7.5s1-5.5 3-7.5z"/>'
  };

  var TIMEZONE_COUNTRY = {
    'Asia/Jakarta': 'ID', 'Asia/Makassar': 'ID', 'Asia/Jayapura': 'ID',
    'America/New_York': 'US', 'America/Chicago': 'US', 'America/Denver': 'US',
    'America/Los_Angeles': 'US', 'Asia/Kolkata': 'IN', 'Europe/London': 'GB',
    'Europe/Berlin': 'DE', 'Europe/Paris': 'FR', 'America/Sao_Paulo': 'BR',
    'Asia/Tokyo': 'JP', 'Asia/Seoul': 'KR', 'Asia/Shanghai': 'CN',
    'Australia/Sydney': 'AU', 'America/Toronto': 'CA', 'Asia/Singapore': 'SG',
    'Asia/Kuala_Lumpur': 'MY', 'Asia/Manila': 'PH', 'Asia/Bangkok': 'TH',
    'Asia/Ho_Chi_Minh': 'VN', 'Europe/Amsterdam': 'NL', 'Europe/Madrid': 'ES',
    'Europe/Rome': 'IT', 'Europe/Istanbul': 'TR', 'Europe/Moscow': 'RU',
    'Europe/Kyiv': 'UA', 'Europe/Warsaw': 'PL', 'Africa/Johannesburg': 'ZA',
    'Africa/Lagos': 'NG', 'Africa/Cairo': 'EG', 'America/Mexico_City': 'MX',
    'America/Argentina/Buenos_Aires': 'AR', 'America/Santiago': 'CL',
    'America/Bogota': 'CO', 'Pacific/Auckland': 'NZ', 'Europe/Stockholm': 'SE',
    'Europe/Oslo': 'NO', 'Europe/Helsinki': 'FI', 'Europe/Copenhagen': 'DK',
    'Europe/Zurich': 'CH', 'Europe/Vienna': 'AT', 'Europe/Brussels': 'BE',
    'Europe/Lisbon': 'PT', 'Europe/Athens': 'GR', 'Europe/Prague': 'CZ',
    'Asia/Dubai': 'AE', 'Asia/Riyadh': 'SA', 'Asia/Karachi': 'PK',
    'Asia/Dhaka': 'BD', 'Asia/Kathmandu': 'NP', 'Asia/Colombo': 'LK'
  };

  var state = {
    messages: [],
    hasMore: false,
    loading: true,
    sending: false,
    countries: [],
    total: 0,
    you: 'XX',
    routeToken: 0,
    timers: []
  };

  // ---------------------------------------------------------------------------
  // Small helpers
  // ---------------------------------------------------------------------------

  function $(id) { return document.getElementById(id); }

  function h(tag, attrs) {
    var el = document.createElement(tag);
    if (attrs) {
      Object.keys(attrs).forEach(function (key) {
        var value = attrs[key];
        if (value === null || value === undefined || value === false) return;
        if (key === 'class') el.className = value;
        else if (key === 'text') el.textContent = value;
        else if (key === 'html') el.innerHTML = value; // trusted constants only
        else if (key === 'dataset') {
          Object.keys(value).forEach(function (dk) { el.dataset[dk] = value[dk]; });
        } else if (key.indexOf('on') === 0 && typeof value === 'function') {
          el.addEventListener(key.slice(2).toLowerCase(), value);
        } else if (typeof value === 'boolean') {
          if (value) el.setAttribute(key, '');
        } else el.setAttribute(key, value);
      });
    }
    for (var i = 2; i < arguments.length; i++) append(el, arguments[i]);
    return el;
  }

  function append(parent, child) {
    if (child === null || child === undefined || child === false) return;
    if (Array.isArray(child)) { child.forEach(function (item) { append(parent, item); }); return; }
    if (child instanceof Node) parent.appendChild(child);
    else parent.appendChild(document.createTextNode(String(child)));
  }

  function iconHTML(name, size) {
    var px = size || 16;
    return '<span class="icon" aria-hidden="true" style="width:' + px + 'px;height:' + px + 'px"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">' + (ICON[name] || '') + '</svg></span>';
  }

  function icon(name, size) {
    var template = document.createElement('template');
    template.innerHTML = iconHTML(name, size);
    return template.content.firstChild;
  }

  async function api(path, options) {
    options = options || {};
    var init = { method: options.method || 'GET', credentials: 'same-origin', headers: {} };
    if (options.body !== undefined) {
      init.headers['Content-Type'] = 'application/json';
      init.body = JSON.stringify(options.body);
    }
    var response = await fetch(path, init);
    var data = null;
    try { data = await response.json(); } catch (err) { /* empty body */ }
    if (!response.ok) {
      var error = new Error((data && data.error && data.error.message) || 'Something went wrong.');
      error.status = response.status;
      error.code = data && data.error && data.error.code;
      throw error;
    }
    return data;
  }

  function toast(message) {
    var stack = $('toasts');
    if (!stack) return;
    var node = h('div', { class: 'toast' }, message);
    stack.appendChild(node);
    window.setTimeout(function () {
      node.classList.add('is-leaving');
      window.setTimeout(function () { if (node.parentNode) node.parentNode.removeChild(node); }, 260);
    }, 3200);
  }

  function flag(code) {
    if (!code || code.length !== 2 || !/^[A-Za-z]{2}$/.test(code)) return '🌐';
    return String.fromCodePoint.apply(null, code.toUpperCase().split('').map(function (c) {
      return 127397 + c.charCodeAt(0);
    }));
  }

  function countryName(code) {
    if (!code || code === 'XX') return 'Somewhere on Earth';
    try {
      if (window.Intl && Intl.DisplayNames) {
        return new Intl.DisplayNames([navigator.language || 'en'], { type: 'region' }).of(code) || code;
      }
    } catch (err) { /* older browser */ }
    return code;
  }

  function guessCountry() {
    try {
      var zone = Intl.DateTimeFormat().resolvedOptions().timeZone || '';
      if (TIMEZONE_COUNTRY[zone]) return TIMEZONE_COUNTRY[zone];
    } catch (err) { /* older browser */ }
    var languages = navigator.languages || [navigator.language || ''];
    for (var i = 0; i < languages.length; i++) {
      var match = String(languages[i]).match(/[A-Za-z]{2}-([A-Za-z]{2})/);
      if (match) return match[1].toUpperCase();
    }
    return 'XX';
  }

  var myCountry = guessCountry();

  function timeAgo(ms) {
    var seconds = Math.max(0, Math.floor((Date.now() - ms) / 1000));
    if (seconds < 45) return 'just now';
    if (seconds < 3600) return Math.floor(seconds / 60) + 'm ago';
    if (seconds < 86400) return Math.floor(seconds / 3600) + 'h ago';
    return Math.floor(seconds / 86400) + 'd ago';
  }

  // ---------------------------------------------------------------------------
  // Chat view
  // ---------------------------------------------------------------------------

  function renderChat(token) {
    document.title = 'talktalk — anonymous chat';
    var main = $('main');
    main.innerHTML = '';

    var messages = h('div', { class: 'messages', id: 'messages', role: 'log', 'aria-live': 'polite', 'aria-label': 'Chat messages' });
    var olderWrap = h('div', { class: 'older-wrap', id: 'older-wrap', hidden: true },
      h('button', { class: 'btn btn-ghost btn-sm', type: 'button', id: 'older-btn', onclick: loadOlder }, 'Load earlier messages')
    );
    var list = h('div', { class: 'messages-inner' }, olderWrap, messages);

    var here = h('aside', { class: 'who-here glass', id: 'who-here', 'aria-label': 'People here now' },
      h('div', { class: 'who-head' }, h('span', { class: 'mono-label', text: 'who’s here' })),
      h('div', { class: 'you-row' },
        h('span', { class: 'you-flag', id: 'you-flag', text: flag(myCountry) }),
        h('span', { class: 'you-text' }, h('b', { text: 'You' }), h('span', { text: ' · ' + countryName(myCountry) }))
      ),
      h('div', { class: 'country-list', id: 'country-list' }, h('p', { class: 'muted', text: 'Checking the room…' }))
    );

    var textarea = h('textarea', {
      id: 'composer-input', class: 'composer-input', rows: '1', maxlength: '500',
      placeholder: 'Say something…', 'aria-label': 'Your message'
    });
    var counter = h('span', { class: 'char-count', id: 'composer-count', text: '0 / 500' });
    var send = h('button', { class: 'btn btn-ink send-btn', type: 'submit', id: 'composer-send' }, 'Send', icon('send', 16));
    var form = h('form', { class: 'composer', id: 'composer', novalidate: true },
      h('div', { class: 'composer-box glass' },
        textarea,
        h('div', { class: 'composer-foot' },
          h('span', { class: 'composer-hint' }, 'No name. No account. Just people.'),
          counter,
          send
        )
      )
    );

    main.appendChild(h('div', { class: 'container chat-page' },
      h('section', { class: 'chat-shell glass', id: 'chat-shell' },
        h('div', { class: 'chat-head' },
          h('div', { class: 'chat-title-wrap' },
            h('span', { class: 'mono-label', text: 'the room · everyone is anonymous' }),
            h('h1', { class: 'chat-title' }, 'talk', h('em', { text: 'talk' }), h('span', { class: 'title-dot' }))
          ),
          h('p', { class: 'chat-sub', text: 'No account. No name. Just people — and where they’re talking from.' })
        ),
        h('div', { class: 'chat-body' }, list, here),
        form
      ),
      h('p', { class: 'chat-footnote' }, 'Be kind. Someone on the other side is real too. · ', h('a', { href: '/privacy', 'data-link': '' }, 'Privacy'))
    ));

    textarea.addEventListener('input', function () {
      counter.textContent = textarea.value.length + ' / 500';
      textarea.style.height = 'auto';
      textarea.style.height = Math.min(textarea.scrollHeight, 140) + 'px';
    });
    textarea.addEventListener('keydown', function (event) {
      if (event.key === 'Enter' && !event.shiftKey) {
        event.preventDefault();
        form.requestSubmit ? form.requestSubmit() : form.dispatchEvent(new Event('submit', { cancelable: true }));
      }
    });
    form.addEventListener('submit', function (event) { event.preventDefault(); sendMessage(token); });

    var listEl = $('messages');
    listEl.addEventListener('scroll', function () { /* presence of scroll is tracked on send */ });

    state.loading = true;
    loadMessages(token, true);
    ping(token);
    updatePresence();
  }

  function renderMessages(token) {
    var mount = $('messages');
    if (!mount) return;
    var list = mount;
    var nearBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 160;
    list.innerHTML = '';
    state.messages.forEach(function (item) {
      if (item.system) {
        list.appendChild(h('div', { class: 'system-note' },
          h('span', { class: 'system-mark', html: iconHTML('spark', 13) }), item.body));
        return;
      }
      var bubble = h('article', { class: 'chat-message' + (item.mine ? ' mine' : '') },
        h('div', { class: 'message-meta' },
          h('span', { class: 'message-flag', text: flag(item.country), title: countryName(item.country) }),
          h('span', { class: 'message-who', text: item.mine ? 'you' : 'anonymous' }),
          h('span', { class: 'message-country', text: countryName(item.country) }),
          h('time', { datetime: new Date(item.createdAt).toISOString(), text: timeAgo(item.createdAt) })
        ),
        h('p', { class: 'message-body', text: item.body })
      );
      list.appendChild(bubble);
    });
    var older = $('older-wrap');
    if (older) older.hidden = !state.hasMore;
    if (nearBottom || list.dataset.fresh === '1') {
      list.scrollTop = list.scrollHeight;
      list.dataset.fresh = '0';
    }
  }

  async function loadMessages(token, reset) {
    if (state.loading && !reset) return;
    state.loading = true;
    var list = $('messages');
    if (reset && list) {
      state.messages = [];
      state.hasMore = false;
      list.dataset.fresh = '1';
      list.innerHTML = '<div class="boot" style="min-height:24vh"><span class="boot-mark">t</span><span class="boot-text">reading the room…</span></div>';
    }
    try {
      var data = await api('/api/chat/messages?limit=50');
      if (token !== state.routeToken) return;
      state.messages = data.messages || [];
      state.hasMore = !!data.hasMore;
      renderMessages(token);
    } catch (err) {
      if (token !== state.routeToken) return;
      if (list) list.innerHTML = '<div class="empty-chat glass"><h3>Couldn’t load the room.</h3><p>' + err.message + '</p></div>';
    } finally {
      state.loading = false;
    }
  }

  async function loadOlder() {
    if (!state.messages.length || state.loading) return;
    var first = state.messages[0];
    state.loading = true;
    try {
      var data = await api('/api/chat/messages?limit=50&before=' + first.id);
      state.messages = (data.messages || []).concat(state.messages);
      state.hasMore = !!data.hasMore;
      renderMessages(state.routeToken);
    } catch (err) {
      toast(err.message);
    } finally {
      state.loading = false;
    }
  }

  async function sendMessage(token) {
    if (state.sending) return;
    var input = $('composer-input');
    var body = input ? input.value.trim() : '';
    if (!body) { if (input) input.focus(); return; }
    state.sending = true;
    var send = $('composer-send');
    if (send) send.disabled = true;
    try {
      var message = await api('/api/chat/messages', { method: 'POST', body: { body: body, country: myCountry } });
      if (token !== state.routeToken) return;
      input.value = '';
      input.style.height = 'auto';
      $('composer-count').textContent = '0 / 500';
      state.messages.push(message);
      var list = $('messages');
      if (list) list.dataset.fresh = '1';
      renderMessages(token);
      ping(token);
    } catch (err) {
      toast(err.message);
    } finally {
      state.sending = false;
      if (send) send.disabled = false;
      if (input) input.focus();
    }
  }

  async function ping(token) {
    try {
      var data = await api('/api/presence/ping', { method: 'POST', body: { country: myCountry } });
      if (token !== state.routeToken) return;
      if (data.you && data.you !== 'XX') {
        myCountry = data.you;
        var youFlag = $('you-flag');
        var youText = document.querySelector('.you-text span');
        if (youFlag) youFlag.textContent = flag(myCountry);
        if (youText) youText.textContent = ' · ' + countryName(myCountry);
      }
      updatePresence(data);
    } catch (err) { /* presence is best-effort */ }
  }

  function updatePresence(data) {
    if (data) setPresence(data);
    else api('/api/presence').then(setPresence).catch(function () {});
  }

  function setPresence(data) {
    state.total = data.total || 0;
    state.countries = (data.countries || []).map(function (entry) {
      return { country: entry.country, count: entry.count };
    });
    for (var i = 0; i < state.countries.length; i++) {
      if (state.countries[i].country === myCountry) {
        state.countries[i].count = Math.max(0, state.countries[i].count - 1);
        break;
      }
    }
    state.countries = state.countries.filter(function (entry) { return entry.count > 0; });
    var count = $('presence-count');
    if (count) count.textContent = String(state.total);
    var list = $('country-list');
    if (!list) return;
    list.innerHTML = '';
    if (!state.countries.length) {
      list.appendChild(h('p', { class: 'muted', text: 'You’re the first one here.' }));
      return;
    }
    state.countries.slice(0, 8).forEach(function (entry) {
      var name = countryName(entry.country);
      list.appendChild(h('div', { class: 'country-row' },
        h('span', { class: 'country-flag', text: flag(entry.country) }),
        h('span', { class: 'country-name', text: name }),
        h('span', { class: 'country-count', text: String(entry.count) })
      ));
    });
    if (state.countries.length > 8) {
      list.appendChild(h('p', { class: 'muted more', text: '+' + (state.countries.length - 8) + ' more places' }));
    }
  }

  // ---------------------------------------------------------------------------
  // Privacy + routing
  // ---------------------------------------------------------------------------

  function renderPrivacy(token) {
    document.title = 'Privacy — talktalk';
    $('main').innerHTML =
      '<div class="container privacy-page">' +
        '<span class="mono-label">the fine print</span>' +
        '<h1 class="privacy-title">Privacy, <em>briefly.</em></h1>' +
        '<div class="privacy-grid">' +
          '<section class="glass privacy-card"><h2>What we store</h2><p>Messages you send, the coarse country code shown next to them, and a random session id kept in memory so we can count who is here. The session id expires after a minute of silence.</p></section>' +
          '<section class="glass privacy-card"><h2>What we never store</h2><p>No name, no username, no password, no email, no IP address, no browser fingerprint, no analytics. We do not know who you are.</p></section>' +
          '<section class="glass privacy-card"><h2>How country works</h2><p>Your network tells us your country at a coarse level. We keep only the two-letter code — never your address. If it is unavailable, your device can offer a rough hint from its language or time zone.</p></section>' +
          '<section class="glass privacy-card"><h2>Your words</h2><p>Chat messages are public to everyone in the room. Don’t share anything you would not want a stranger to read.</p></section>' +
        '</div>' +
        '<a class="btn btn-ink privacy-back" href="/" data-link>Back to the room ' + iconHTML('arrow', 15) + '</a>' +
      '</div>';
  }

  function render(pathname) {
    var token = ++state.routeToken;
    state.timers.forEach(function (id) { window.clearInterval(id); });
    state.timers = [];
    document.body.dataset.route = pathname === '/privacy' ? 'privacy' : 'chat';
    if (pathname === '/privacy') {
      renderPrivacy(token);
      return;
    }
    renderChat(token);
    state.timers.push(window.setInterval(function () {
      if (document.visibilityState === 'visible') loadMessages(token, false);
    }, 3000));
    state.timers.push(window.setInterval(function () {
      if (document.visibilityState === 'visible') updatePresence();
    }, 10000));
    state.timers.push(window.setInterval(function () {
      if (document.visibilityState === 'visible') ping(token);
    }, 20000));
  }

  function navigate(to, replace) {
    var url = new URL(to, location.origin);
    if (url.origin !== location.origin) { location.href = to; return; }
    var next = url.pathname + url.search + url.hash;
    var current = location.pathname + location.search + location.hash;
    if (next !== current) {
      if (replace) history.replaceState({}, '', next);
      else history.pushState({}, '', next);
    }
    render(url.pathname);
  }

  async function boot() {
    if (window.TTGlass) window.TTGlass.bindAll(document);
    document.addEventListener('click', function (event) {
      var link = event.target && event.target.closest ? event.target.closest('a[data-link]') : null;
      if (!link || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      var href = link.getAttribute('href');
      if (!href || href.charAt(0) === '#' || link.target === '_blank' || /^[a-z]+:/i.test(href)) return;
      event.preventDefault();
      navigate(href);
    });
    window.addEventListener('popstate', function () {
      render(location.pathname);
    });
    document.addEventListener('visibilitychange', function () {
      if (!document.hidden && document.body.dataset.route === 'chat') {
        ping(state.routeToken);
        updatePresence();
      }
    });
    render(location.pathname);
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot);
  else boot();
})();
