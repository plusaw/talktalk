/* TalkTalk — liquid glass controller.
   Runs in <head> before first paint so Lite mode never flashes.
   Glass is pure CSS; this file only decides the mode, persists the choice,
   syncs switches, and feeds pointer position to the specular sheen. */
(function () {
  'use strict';

  var STORAGE_KEY = 'tt:glass';
  var root = document.documentElement;
  var switches = [];
  var current = null;
  var reduceMotion = window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;

  function supportsBackdrop() {
    try {
      return !!(window.CSS && CSS.supports &&
        (CSS.supports('backdrop-filter', 'blur(2px)') || CSS.supports('-webkit-backdrop-filter', 'blur(2px)')));
    } catch (err) {
      return false;
    }
  }

  function readStored() {
    try {
      var value = localStorage.getItem(STORAGE_KEY);
      return value === 'on' || value === 'off' ? value : null;
    } catch (err) {
      return null;
    }
  }

  function writeStored(value) {
    try { localStorage.setItem(STORAGE_KEY, value); } catch (err) { /* private mode */ }
  }

  function detectReasons() {
    var reasons = [];
    if (!supportsBackdrop()) reasons.push('unsupported');
    if (reduceMotion && reduceMotion.matches) reasons.push('reduced-motion');
    var connection = navigator.connection || navigator.mozConnection || navigator.webkitConnection;
    if (connection && connection.saveData) reasons.push('save-data');
    var memory = navigator.deviceMemory;
    var cores = navigator.hardwareConcurrency;
    if ((typeof memory === 'number' && memory > 0 && memory < 2) ||
        (typeof cores === 'number' && cores > 0 && cores <= 2)) {
      reasons.push('low-power');
    }
    return reasons;
  }

  function resolve() {
    var reasons = detectReasons();
    var supported = reasons.indexOf('unsupported') === -1;
    var stored = readStored();
    var on = false;
    if (supported) {
      if (stored === 'on') on = true;
      else if (stored === 'off') on = false;
      else on = reasons.length === 0;
    }
    return {
      on: on,
      mode: on ? 'glass' : 'lite',
      supported: supported,
      reasons: reasons,
      stored: stored
    };
  }

  function apply(state) {
    root.setAttribute('data-glass', state.on ? 'on' : 'off');
    root.setAttribute('data-glass-mode', state.mode);
    root.setAttribute('data-glass-reason', state.reasons[0] || (state.stored === 'off' ? 'user' : 'default'));
    return state;
  }

  function syncSwitches() {
    switches.forEach(function (button) {
      if (!button || !button.isConnected) return;
      button.setAttribute('aria-checked', current.on ? 'true' : 'false');
      button.setAttribute('aria-label', current.on ? 'Liquid glass on' : 'Liquid glass off');
      button.disabled = !current.supported;
      button.title = !current.supported
        ? 'Liquid glass is not supported in this browser'
        : current.on
          ? 'Liquid glass is on — switch to Lite mode'
          : 'Lite mode — switch liquid glass on';
      var label = button.querySelector('.switch-label');
      if (label) label.textContent = current.on ? 'Glass' : 'Lite';
    });
  }

  function announce(state, userInitiated) {
    current = state;
    syncSwitches();
    document.dispatchEvent(new CustomEvent('tt:glass-change', {
      detail: {
        on: state.on,
        mode: state.mode,
        supported: state.supported,
        reasons: state.reasons.slice(),
        stored: state.stored,
        userInitiated: !!userInitiated
      }
    }));
  }

  function setGlass(on, options) {
    options = options || {};
    var reasons = detectReasons();
    var supported = reasons.indexOf('unsupported') === -1;
    var nextOn = supported && !!on;
    if (options.persist !== false) writeStored(nextOn ? 'on' : 'off');
    var next = apply({
      on: nextOn,
      mode: nextOn ? 'glass' : 'lite',
      supported: supported,
      reasons: reasons,
      stored: options.persist === false ? readStored() : (nextOn ? 'on' : 'off')
    });
    announce(next, options.userInitiated !== false);
    return next;
  }

  function bindToggle(button) {
    if (!button || button.dataset.glassBound === '1') {
      syncSwitches();
      return;
    }
    button.dataset.glassBound = '1';
    switches.push(button);
    button.addEventListener('click', function () {
      setGlass(!current.on);
    });
    syncSwitches();
  }

  function bindAll(scope) {
    var list = (scope || document).querySelectorAll('.glass-switch');
    for (var i = 0; i < list.length; i++) bindToggle(list[i]);
  }

  /* ---- Specular sheen: one passive listener, one rAF, glass mode only ---- */
  var sheenQueued = false;
  var sheenTarget = null;
  var sheenX = 0;
  var sheenY = 0;

  function finePointer() {
    return window.matchMedia && window.matchMedia('(hover: hover) and (pointer: fine)').matches;
  }

  function onPointerMove(event) {
    if (!current || !current.on) return;
    if (reduceMotion && reduceMotion.matches) return;
    var target = event.target && event.target.closest ? event.target.closest('.glass') : null;
    if (!target) return;
    sheenTarget = target;
    sheenX = event.clientX;
    sheenY = event.clientY;
    if (sheenQueued) return;
    sheenQueued = true;
    requestAnimationFrame(function () {
      sheenQueued = false;
      if (!sheenTarget || !current.on) return;
      var rect = sheenTarget.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) return;
      var x = Math.max(0, Math.min(100, ((sheenX - rect.left) / rect.width) * 100));
      var y = Math.max(0, Math.min(100, ((sheenY - rect.top) / rect.height) * 100));
      sheenTarget.style.setProperty('--mx', x.toFixed(1) + '%');
      sheenTarget.style.setProperty('--my', y.toFixed(1) + '%');
    });
  }

  if (finePointer()) {
    document.addEventListener('pointermove', onPointerMove, { passive: true });
  }

  if (reduceMotion && reduceMotion.addEventListener) {
    reduceMotion.addEventListener('change', function () {
      if (!readStored()) {
        announce(apply(resolve()), false);
      }
    });
  }

  /* Initial decision before CSS paints. */
  current = apply(resolve());

  window.TTGlass = {
    get state() { return current; },
    set: setGlass,
    toggle: function () { return setGlass(!current.on); },
    refresh: function () {
      var next = apply(resolve());
      announce(next, false);
      return next;
    },
    bindToggle: bindToggle,
    bindAll: bindAll,
    supportsBackdrop: supportsBackdrop
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', function () { bindAll(document); });
  } else {
    bindAll(document);
  }
})();
