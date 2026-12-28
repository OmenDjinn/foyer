// Foyer browser helper: the page script (every frame of every page).
//
// It tells the service worker when a text field gets or loses focus and when one is clicked (the
// console's on-screen keyboard: a click opens it), when an element goes fullscreen and whether the
// page can go back or forward. Of a clicked field it tells whether it is a password field, whether it
// takes more than one line, and the text of a plain one-line or multi-line field (never of a
// password field), so the keyboard can show it. It types text the console sends into the focused
// field, edits it there (erase, move, clear, enter), and scrolls the top page at the speed the
// console's right stick asks for. It reads nothing from the page beyond that.
"use strict";

(() => {
  if (globalThis.__lcoPage) return;
  globalThis.__lcoPage = true;

  const isTop = window === window.top;
  const TEXT_TYPES = new Set(["text", "search", "url", "email", "tel", "password", "number", ""]);

  function tell(m) {
    try {
      chrome.runtime.sendMessage(m).catch(() => {});
    } catch (e) {
      // the extension was reloaded: this script is an orphan now
    }
  }

  // the element that really has focus, inside shadow roots too
  function deep(el) {
    while (el && el.shadowRoot && el.shadowRoot.activeElement) el = el.shadowRoot.activeElement;
    return el;
  }

  function editable(el) {
    if (!el || el.disabled || el.readOnly) return false;
    if (el.isContentEditable) return true;
    if (el.tagName === "TEXTAREA") return true;
    return el.tagName === "INPUT" && TEXT_TYPES.has((el.getAttribute("type") || "").toLowerCase());
  }

  function secret(el) {
    return !!el && el.tagName === "INPUT" && (el.getAttribute("type") || "").toLowerCase() === "password";
  }

  function multiline(el) {
    return !!el && (el.tagName === "TEXTAREA" || (el.isContentEditable && el.tagName !== "INPUT"));
  }

  // ---- text fields
  let text = false;
  let hidden = false;
  function setText(el) {
    const on = editable(el);
    const sec = on && secret(el);
    if (on === text && sec === hidden) return;
    text = on;
    hidden = sec;
    tell({ text: on, secret: sec });
  }
  document.addEventListener(
    "focusin",
    (e) => setText(deep(e.composedPath ? e.composedPath()[0] : e.target)),
    true,
  );
  document.addEventListener(
    "focusout",
    () => setTimeout(() => setText(deep(document.activeElement)), 0),
    true,
  );

  // what the keyboard is told of a field: its text only when it is a plain field
  const MAX_VALUE = 2048;
  function field(el) {
    const plain = !secret(el) && (el.tagName === "INPUT" || el.tagName === "TEXTAREA");
    // whole characters: an emoji is two places of a page's text, and one for the console
    const chars = Array.from(plain ? String(el.value || "").slice(0, 2 * MAX_VALUE) : "").slice(0, MAX_VALUE);
    const value = chars.join("");
    let caret = chars.length;
    try {
      if (plain && typeof el.selectionEnd === "number") caret = Array.from(value.slice(0, el.selectionEnd)).length;
    } catch (e) {
      // the kinds of input that have no caret (email, number)
    }
    return { secret: secret(el), multiline: multiline(el), value, caret };
  }

  // a click (a real one) on a link to an nxm:// address (Nexus Mods' "mod manager download" button): the console
  // takes the download; the browser never sees the scheme. Only on nexusmods.com itself, in the top frame: another
  // page's nxm link is left alone (the browser has no handler for the scheme, so nothing happens). The link is only
  // passed on, never read here.
  const nexusPage = isTop && location.protocol === "https:" && /(^|\.)nexusmods\.com$/i.test(location.hostname);
  if (nexusPage)
    document.addEventListener(
      "click",
      (e) => {
        if (!e.isTrusted || e.button !== 0) return;
        const path = e.composedPath ? e.composedPath() : [e.target];
        const a = path.find((n) => n && n.localName === "a" && typeof n.getAttribute === "function");
        if (!a) return;
        const href = String(a.getAttribute("href") || a.getAttribute("xlink:href") || "");
        if (!/^\s*nxm:/i.test(href)) return;
        e.preventDefault();
        e.stopPropagation();
        tell({ nxm: href.trim() });
      },
      true,
    );

  // a click (a real one) on a text field, or on its label: the console opens its keyboard. A field a
  // page focuses by itself does not open it. The check waits for the click's own focus change.
  document.addEventListener(
    "click",
    (e) => {
      if (!e.isTrusted) return;
      const path = e.composedPath ? e.composedPath() : [e.target];
      setTimeout(() => {
        const el = deep(document.activeElement);
        if (!editable(el)) return;
        const label = path.find((n) => n && n.tagName === "LABEL");
        if (!path.includes(el) && !(label && label.control === el)) return;
        setText(el);
        tell({ field: field(el) });
      }, 0);
    },
    true,
  );

  // the console's edits of the focused field; a field that is not one ignores them
  function edit(op) {
    const el = deep(document.activeElement);
    if (!editable(el)) return;
    const box = el.tagName === "INPUT" || el.tagName === "TEXTAREA";
    if (op === "backspace") document.execCommand("delete");
    else if (op === "delete") document.execCommand("forwardDelete");
    else if (op === "left" || op === "right") {
      const d = op === "left" ? -1 : 1;
      if (box) {
        try {
          const from = d < 0 ? el.selectionStart : el.selectionEnd;
          const wide = el.value.codePointAt(d < 0 ? from - 2 : from) > 0xffff ? 2 : 1;
          const at = Math.max(0, Math.min(el.value.length, from + d * wide));
          el.setSelectionRange(at, at);
        } catch (e) {
          // no caret in this kind of input
        }
      } else {
        const sel = getSelection();
        if (sel) sel.modify("move", d < 0 ? "backward" : "forward", "character");
      }
    } else if (op === "clear") {
      if (box) el.select();
      else {
        const sel = getSelection();
        if (sel) sel.selectAllChildren(el);
      }
      document.execCommand("delete");
    } else if (op === "enter") {
      // only when the console could not press a real Enter: the page's own key handlers first, then
      // what Enter does by itself (a form is sent, a line is added)
      const opts = { key: "Enter", code: "Enter", keyCode: 13, which: 13, bubbles: true, cancelable: true, composed: true };
      const go = el.dispatchEvent(new KeyboardEvent("keydown", opts));
      el.dispatchEvent(new KeyboardEvent("keypress", opts));
      el.dispatchEvent(new KeyboardEvent("keyup", opts));
      if (!go) return;
      if (multiline(el)) {
        document.execCommand(el.tagName === "TEXTAREA" ? "insertText" : "insertLineBreak", false, "\n");
      } else if (el.form) {
        try {
          el.form.requestSubmit();
        } catch (e) {
          // a form that will not be sent (an invalid field)
        }
      }
    }
  }

  chrome.runtime.onMessage.addListener((m) => {
    if (!m || typeof m !== "object") return;
    if (typeof m.insert === "string") {
      const el = deep(document.activeElement);
      if (editable(el)) document.execCommand("insertText", false, m.insert);
    }
    if (typeof m.edit === "string") edit(m.edit);
    if (Array.isArray(m.scroll) && isTop) speed(Number(m.scroll[0]) || 0, Number(m.scroll[1]) || 0);
  });

  if (!isTop) return;

  // ---- fullscreen, back and forward (the top page only)
  document.addEventListener("fullscreenchange", () => tell({ fs: !!document.fullscreenElement }));
  const nav = globalThis.navigation;
  function backForward() {
    if (nav) tell({ nav: [!!nav.canGoBack, !!nav.canGoForward] });
  }
  if (nav) nav.addEventListener("currententrychange", backForward);
  addEventListener("pageshow", backForward);

  // ---- scrolling: the right stick sets a speed (pixels a second); each frame moves by it
  let vx = 0;
  let vy = 0;
  let last = 0;
  let raf = 0;
  let target = null;
  let ax = 0;
  let ay = 0;
  let px = innerWidth / 2;
  let py = innerHeight / 2;
  addEventListener(
    "mousemove",
    (e) => {
      px = e.clientX;
      py = e.clientY;
    },
    { capture: true, passive: true },
  );

  function scrolls(el, dx, dy) {
    const s = getComputedStyle(el);
    const open = (o) => o === "auto" || o === "scroll" || o === "overlay";
    if (dy && open(s.overflowY) && el.scrollHeight > el.clientHeight + 1) return true;
    return !!dx && open(s.overflowX) && el.scrollWidth > el.clientWidth + 1;
  }

  // the box under the pointer that can move this way, else the page
  function scroller(dx, dy) {
    let el = document.elementFromPoint(px, py);
    while (el && el !== document.body && el !== document.documentElement) {
      if (scrolls(el, dx, dy)) return el;
      el = el.parentElement || (el.getRootNode() && el.getRootNode().host) || null;
    }
    return document.scrollingElement || document.documentElement;
  }

  function step(t) {
    if ((!vx && !vy) || !document.hasFocus()) {
      raf = 0;
      target = null;
      return;
    }
    const dt = last ? Math.min(t - last, 50) / 1000 : 0;
    last = t;
    if (!target) target = scroller(vx, vy);
    ax += vx * dt;
    ay += vy * dt;
    const dx = Math.trunc(ax);
    const dy = Math.trunc(ay);
    ax -= dx;
    ay -= dy;
    if (dx || dy) target.scrollBy({ left: dx, top: dy, behavior: "instant" });
    raf = requestAnimationFrame(step);
  }

  function speed(x, y) {
    vx = x;
    vy = y;
    if (!vx && !vy) {
      ax = ay = 0;
      return;
    }
    if (!raf) {
      last = 0;
      target = null;
      raf = requestAnimationFrame(step);
    }
  }
})();
