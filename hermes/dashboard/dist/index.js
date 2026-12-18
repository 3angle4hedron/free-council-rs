/**
 * Hermes Free Council — in-app dashboard plugin UI.
 * Calls /api/plugins/free-council/* (same origin); the backend runs
 * `free-council seats list` / `free-council daily` via argv. No iframe.
 */
(function () {
  "use strict";
  const SDK = window.__HERMES_PLUGIN_SDK__;
  if (!SDK || !window.__HERMES_PLUGINS__) return;
  const React = SDK.React;
  const h = React.createElement;
  const hooks = SDK.hooks || {};
  const useState = hooks.useState || React.useState;
  const useEffect = hooks.useEffect || React.useEffect;
  const C = SDK.components || {};

  const Card = C.Card || "div";
  const CardHeader = C.CardHeader || "div";
  const CardTitle = C.CardTitle || "div";
  const CardContent = C.CardContent || "div";
  const Badge = C.Badge || "span";
  const Button = C.Button || function FallbackButton(props) {
    return h("button", Object.assign({ type: "button" }, props, {
      style: Object.assign({ minHeight: 44, padding: "8px 16px", borderRadius: 8, border: "1px solid var(--color-border, #444)", background: "transparent", color: "inherit", cursor: "pointer" }, props.style || {}),
    }));
  };

  function fetchJSON(path, opts) {
    opts = opts || {};
    const init = { method: opts.method || "GET" };
    if (opts.body !== undefined) {
      init.headers = { "Content-Type": "application/json" };
      init.body = JSON.stringify(opts.body);
    }
    if (typeof SDK.fetchJSON === "function") return SDK.fetchJSON(path, init);
    return fetch(path, Object.assign({ credentials: "same-origin" }, init)).then(function (r) {
      return r.text().then(function (t) {
        let data = null;
        try { data = t ? JSON.parse(t) : null; } catch (e) { data = null; }
        if (!r.ok) {
          let msg = (data && (data.detail || data.error)) || t || ("HTTP " + r.status);
          if (typeof msg !== "string") msg = JSON.stringify(msg);
          throw new Error(msg);
        }
        return data || {};
      });
    });
  }

  function errText(err) {
    if (!err) return "";
    return typeof err === "string" ? err : (err.message || String(err));
  }

  function Panel(props) {
    return h(Card, { className: "rounded-xl border p-4 mb-3 " + (props.className || "") },
      props.title ? h(CardHeader, { className: "pb-2" }, h(CardTitle, { className: "text-base font-semibold" }, props.title)) : null,
      h(CardContent, { className: "flex flex-col gap-3" }, props.children)
    );
  }

  function Pre(props) {
    return h("pre", { style: { whiteSpace: "pre-wrap", wordBreak: "break-word", fontFamily: "ui-monospace, monospace", fontSize: 12, lineHeight: 1.45, maxHeight: 420, overflow: "auto", padding: 10, borderRadius: 8, border: "1px solid var(--color-border, #333)", background: "rgba(127,127,127,0.06)" } }, props.children);
  }

  function Pill(props) {
    return h(Badge, { className: "px-2 py-0.5 rounded-md text-xs " + (props.ok ? "bg-green-500/15" : "bg-red-500/15") }, props.children);
  }

  function FreeCouncilPage() {
    const [seats, setSeats] = useState(null);
    const [receipts, setReceipts] = useState(null);
    const [err, setErr] = useState("");
    const [dailyText, setDailyText] = useState("");
    const [busy, setBusy] = useState(false);

    function loadSeats() {
      setErr("");
      fetchJSON("/api/plugins/free-council/seats").then(setSeats).catch(function (e) { setErr(errText(e)); });
    }
    function loadReceipts() {
      fetchJSON("/api/plugins/free-council/receipts").then(setReceipts).catch(function () { setReceipts(null); });
    }
    useEffect(function () {
      loadSeats();
      loadReceipts();
      const t = setInterval(loadSeats, 45000);
      return function () { clearInterval(t); };
    }, []);

    function daily() {
      setBusy(true); setDailyText(""); setErr("");
      fetchJSON("/api/plugins/free-council/daily", { method: "POST", body: {} }).then(function (d) {
        setDailyText(d.text || d.error || "");
        loadSeats();
        loadReceipts();
      }).catch(function (e) { setErr(errText(e)); }).finally(function () { setBusy(false); });
    }

    const list = seats && Array.isArray(seats.seats) ? seats.seats : [];
    const ready = list.filter(function (s) { return s.ready; }).length;
    const state = seats && seats.state ? seats.state : {};
    const receiptList = receipts && Array.isArray(receipts.receipts) ? receipts.receipts : [];
    return h("div", { className: "h-full overflow-auto p-3 flex flex-col gap-2" },
      h("div", { className: "flex flex-col gap-1" },
        h("div", { className: "text-lg font-semibold" }, "Free Council"),
        h("div", { className: "text-xs opacity-70" }, "Free LLM seats, today's new models and receipts — inside Hermes.")
      ),
      h("div", { className: "flex flex-wrap gap-2" },
        h(Button, { onClick: loadSeats }, "Refresh seats"),
        h(Button, { onClick: daily, disabled: busy }, busy ? "Refreshing daily…" : "Refresh daily"),
        h(Button, { onClick: loadReceipts }, "Refresh receipts")
      ),
      err ? h("div", { className: "text-sm rounded-lg px-3 py-2 bg-red-500/10" }, err) : null,
      h(Panel, { title: "Status" },
        h("div", { className: "flex flex-wrap gap-2 items-center" },
          h(Pill, { ok: ready > 0 }, ready + " ready of " + list.length + " providers"),
          state.last_refresh ? h(Pill, { ok: true }, "last refresh " + state.last_refresh) : null,
          state.refresh_count != null ? h("span", { className: "text-xs opacity-60" }, "refreshes: " + state.refresh_count) : null,
          state.new_models && state.new_models.length ? h(Pill, { ok: true }, state.new_models.length + " new models today") : null
        ),
        !seats ? h("div", { className: "text-sm opacity-70" }, "Loading seats…") : null
      ),
      dailyText ? h(Panel, { title: "Daily refresh" }, h(Pre, null, dailyText)) : null,
      h(Panel, { title: "Seats" },
        list.length ? list.map(function (s) {
          return h("div", { key: s.provider || s.name, className: "rounded-lg border p-3 flex flex-col gap-1" },
            h("div", { className: "flex flex-wrap items-center gap-2" },
              h("b", { className: "text-sm" }, s.name || s.provider),
              h(Pill, { ok: !!s.ready }, s.ready ? "READY" : (s.reason || "missing key")),
              s.profile ? h("span", { className: "text-xs font-mono opacity-80" }, "profile: " + s.profile) : null
            ),
            s.env_var ? h("div", { className: "text-xs opacity-60" }, s.env_var + (s.key_source ? " via " + s.key_source : " — no key")) : null,
            s.models && s.models.length ? h("div", { className: "text-xs opacity-80 break-words" }, "models: " + s.models.join(", ")) : null,
            s.base_url ? h("div", { className: "text-xs font-mono opacity-60 break-all" }, s.base_url) : null
          );
        }) : h("div", { className: "text-sm opacity-70" }, "No seats saved yet. Click Refresh seats to run free-council seats list.")
      ),
      h(Panel, { title: "Today's digest" },
        seats && seats.today_md ? h(Pre, null, seats.today_md) : h("div", { className: "text-sm opacity-70" }, "No today.md yet — run Refresh daily.")
      ),
      receiptList.length ? h(Panel, { title: "Recent council receipts" },
        receiptList.map(function (r) {
          return h("details", { key: r.name, className: "border-b border-white/10 pb-1" },
            h("summary", { className: "cursor-pointer text-sm py-1" }, r.name, r.modified ? h("span", { className: "text-xs opacity-60" }, " · " + new Date(r.modified * 1000).toLocaleString()) : null),
            h(Pre, null, r.data ? JSON.stringify(r.data, null, 2) : "(unreadable)")
          );
        })
      ) : null
    );
  }

  window.__HERMES_PLUGINS__.register("free-council", FreeCouncilPage);
})();
