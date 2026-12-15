/* talktalk — random 1-on-1 chat. No framework, no build, no third parties. */
(function () {
  'use strict';

  var COUNTRY_NAMES = {
    AD: 'Andorra', AE: 'United Arab Emirates', AR: 'Argentina', AT: 'Austria',
    AU: 'Australia', BD: 'Bangladesh', BE: 'Belgium', BG: 'Bulgaria',
    BR: 'Brazil', CA: 'Canada', CH: 'Switzerland', CL: 'Chile', CN: 'China',
    CO: 'Colombia', CZ: 'Czechia', DE: 'Germany', DK: 'Denmark', EG: 'Egypt',
    ES: 'Spain', FI: 'Finland', FR: 'France', GB: 'United Kingdom', GR: 'Greece',
    HK: 'Hong Kong, China', HU: 'Hungary', ID: 'Indonesia', IE: 'Ireland',
    IN: 'India', IT: 'Italy', JP: 'Japan', KE: 'Kenya', KR: 'South Korea',
    LK: 'Sri Lanka', MX: 'Mexico', MY: 'Malaysia', NG: 'Nigeria', NL: 'Netherlands',
    NO: 'Norway', NP: 'Nepal', NZ: 'New Zealand', PE: 'Peru', PH: 'Philippines',
    PK: 'Pakistan', PL: 'Poland', PT: 'Portugal', RO: 'Romania', RU: 'Russia',
    SA: 'Saudi Arabia', SE: 'Sweden', SG: 'Singapore', TH: 'Thailand',
    TR: 'Turkey', TW: 'Taiwan, China', UA: 'Ukraine', US: 'United States',
    VN: 'Vietnam', ZA: 'South Africa'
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

  function $(id) { return document.getElementById(id); }

  function guessCountry() {
    try {
      var zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
      return TIMEZONE_COUNTRY[zone] || 'XX';
    } catch (err) { return 'XX'; }
  }

  function flag(code) {
    if (!code || code.length !== 2 || !/^[A-Z]{2}$/.test(code)) return '';
    return String.fromCodePoint(code.charCodeAt(0) + 127397, code.charCodeAt(1) + 127397);
  }

  function countryName(code) {
    return COUNTRY_NAMES[code] || (code && code !== 'XX' ? code : 'somewhere');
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
      throw error;
    }
    return data;
  }

  function toast(message) {
    var stack = $('toasts');
    if (!stack || !message) return;
    var node = document.createElement('div');
    node.className = 'toast';
    node.textContent = message;
    stack.appendChild(node);
    window.setTimeout(function () {
      node.classList.add('is-leaving');
      window.setTimeout(function () { if (node.parentNode) node.parentNode.removeChild(node); }, 220);
    }, 3000);
  }

  var state = {
    me: guessCountry(),
    roomId: null,
    status: 'searching',
    partner: null,
    messages: [],
    lastId: 0,
    rendered: 0,
    waiting: 0,
    legal: location.pathname.replace(/\/$/, '') === '/privacy'
  };

  // -------------------------------------------------------------------------
  // Rendering
  // -------------------------------------------------------------------------

  function waitingMarkup() {
    var wrap = document.createElement('div');
    wrap.className = 'waiting-state';
    var ring = document.createElement('div');
    ring.className = 'waiting-ring';
    var strong = document.createElement('strong');
    strong.textContent = 'Finding someone…';
    var span = document.createElement('span');
    span.textContent = 'You will be paired with a random stranger automatically. No button to press.';
    wrap.appendChild(ring); wrap.appendChild(strong); wrap.appendChild(span);
    return wrap;
  }

  function messageNode(message) {
    var node = document.createElement('div');
    node.className = 'msg' + (message.mine ? ' mine' : '');
    var meta = document.createElement('div');
    meta.className = 'msg-meta';
    if (!message.mine) {
      var emoji = flag(message.country);
      if (emoji) {
        var flagNode = document.createElement('span');
        flagNode.className = 'msg-flag';
        flagNode.textContent = emoji;
        meta.appendChild(flagNode);
      }
      var who = document.createElement('span');
      who.textContent = countryName(message.country);
      meta.appendChild(who);
    } else {
      var you = document.createElement('span');
      you.textContent = 'You';
      meta.appendChild(you);
    }
    var time = document.createElement('time');
    try {
      time.textContent = new Date(message.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    } catch (err) { time.textContent = ''; }
    meta.appendChild(time);
    var body = document.createElement('p');
    body.className = 'msg-body';
    body.textContent = message.body;
    node.appendChild(meta); node.appendChild(body);
    return node;
  }

  function render() {
    var thread = $('thread');
    if (!thread || state.legal) return;

    var matched = state.status === 'matched';
    var partner = state.partner || {};
    var emoji = flag(partner.country);
    var name = countryName(partner.country);

    $('peer-title').textContent = matched
      ? (emoji ? emoji + ' ' : '') + 'Stranger from ' + name
      : 'Finding someone…';
    $('peer-sub').textContent = matched
      ? 'Connected · messages are never saved'
      : 'You will be matched automatically';
    $('peer-avatar').textContent = matched ? (emoji || '·') : '·';
    var status = $('peer-status');
    status.textContent = matched ? 'connected' : 'searching';
    status.classList.toggle('live', matched);
    $('queue').textContent = matched ? '1 on 1' : (state.waiting ? state.waiting + ' waiting' : 'searching');

    var input = $('composer-input');
    var send = $('send-btn');
    input.disabled = !matched;
    send.disabled = !matched;
    input.placeholder = matched ? 'Message ' + name + '…' : 'Waiting for a stranger…';

    var nearBottom = thread.scrollHeight - thread.scrollTop - thread.clientHeight < 120;
    if (state.messages.length === 0 && !matched) {
      if (!thread.querySelector('.waiting-state')) {
        thread.replaceChildren(waitingMarkup());
        state.rendered = 0;
      }
      return;
    }
    var placeholder = thread.querySelector('.waiting-state');
    if (placeholder) placeholder.remove();
    while (state.rendered < state.messages.length) {
      thread.appendChild(messageNode(state.messages[state.rendered]));
      state.rendered += 1;
    }
    if (nearBottom || matched) thread.scrollTop = thread.scrollHeight;
  }

  function applyState(data) {
    var changed = data.roomId !== state.roomId;
    if (changed) {
      state.roomId = data.roomId;
      state.messages = [];
      state.lastId = 0;
      state.rendered = 0;
      var thread = $('thread');
      if (thread) thread.replaceChildren();
    }
    state.status = data.status;
    state.partner = data.partner || null;
    state.waiting = data.waiting || 0;
    (data.messages || []).forEach(function (message) {
      if (message.id <= state.lastId) return;
      state.messages.push(message);
      state.lastId = message.id;
    });
    if (data.notice === 'stranger_left') {
      toast('Your stranger left. Finding someone new…');
    } else if (data.notice === 'left') {
      toast('Looking for a new stranger…');
    } else if (data.notice === 'new_match') {
      toast('Connected. Say hi.');
    }
    render();
  }

  // -------------------------------------------------------------------------
  // Network
  // -------------------------------------------------------------------------

  var polling = false;

  function schedule(delay) {
    window.setTimeout(poll, delay || 1200);
  }

  async function poll() {
    if (state.legal) return;
    if (document.hidden) { schedule(2000); return; }
    if (polling) { schedule(500); return; }
    polling = true;
    try {
      var after = state.roomId ? state.lastId : 0;
      var data = await api('/api/room?after=' + after);
      applyState(data);
      schedule(1200);
    } catch (err) {
      schedule(2500);
    } finally {
      polling = false;
    }
  }

  function leaveRoom() {
    try {
      navigator.sendBeacon('/api/room/leave', new Blob([], { type: 'text/plain' }));
    } catch (err) { /* best effort */ }
  }

  function autoGrow() {
    var input = $('composer-input');
    input.style.height = 'auto';
    input.style.height = Math.min(input.scrollHeight, 120) + 'px';
  }

  async function submitMessage(event) {
    event.preventDefault();
    var input = $('composer-input');
    var body = input.value.trim();
    if (!body) return;
    if (state.status !== 'matched') { toast('Wait until you are connected.'); return; }
    input.value = '';
    autoGrow();
    try {
      var data = await api('/api/room/message', {
        method: 'POST',
        body: { body: body, after: state.lastId, country: state.me }
      });
      applyState(data);
    } catch (err) {
      input.value = body;
      toast(err.message);
    }
  }

  async function findAnother() {
    var button = $('new-btn');
    button.disabled = true;
    try {
      var data = await api('/api/room/next', { method: 'POST', body: { country: state.me } });
      applyState(data);
    } catch (err) {
      toast(err.message);
    } finally {
      button.disabled = false;
    }
  }

  function renderLegal() {
    var main = $('main');
    if (!main) return;
    var wrap = document.createElement('article');
    wrap.className = 'legal';
    var title = document.createElement('h1');
    title.textContent = 'Privacy, briefly.';
    wrap.appendChild(title);
    [
      ['Nothing is stored', 'Messages are relayed in memory between two connected browsers and dropped when the room ends. They are never written to a database or a log.'],
      ['No account, no name', 'There is no sign-up, username, or password. A random, anonymous cookie only keeps track of which messages are yours for the current visit.'],
      ['Country, roughly', 'Your coarse country code may come from Cloudflare or your browser locale. It is shown to the person you are chatting with and is never saved.'],
      ['Be decent', 'Talk to a real person. No abuse, no spam, no exploring.']
    ].forEach(function (pair) {
      var h = document.createElement('h2'); h.textContent = pair[0];
      var p = document.createElement('p'); p.textContent = pair[1];
      wrap.appendChild(h); wrap.appendChild(p);
    });
    var back = document.createElement('p');
    var link = document.createElement('a');
    link.href = '/'; link.textContent = '← Back to chat';
    back.appendChild(link); wrap.appendChild(back);
    main.replaceChildren(wrap);
    var header = document.querySelector('.topbar');
    if (header) header.querySelectorAll('.ghost-btn, .queue').forEach(function (node) { node.remove(); });
    var foot = document.querySelector('.foot');
    if (foot) foot.remove();
  }

  // -------------------------------------------------------------------------
  // Boot — straight into the room.
  // -------------------------------------------------------------------------

  document.addEventListener('DOMContentLoaded', function () {
    if (state.legal) {
      renderLegal();
      return;
    }
    var form = $('composer-form');
    var input = $('composer-input');
    form.addEventListener('submit', submitMessage);
    input.addEventListener('input', autoGrow);
    input.addEventListener('keydown', function (event) {
      if (event.key === 'Enter' && !event.shiftKey) {
        event.preventDefault();
        form.requestSubmit();
      }
    });
    $('new-btn').addEventListener('click', findAnother);
    $('privacy-link').addEventListener('click', function (event) {
      event.preventDefault();
      history.pushState({}, '', '/privacy');
      state.legal = true;
      renderLegal();
      document.title = 'Privacy — talktalk';
    });
    window.addEventListener('popstate', function () {
      if (location.pathname !== '/privacy') location.reload();
    });
    window.addEventListener('pagehide', leaveRoom);
    document.addEventListener('visibilitychange', function () {
      if (!document.hidden && !state.legal) poll();
    });
    poll();
  });
})();
