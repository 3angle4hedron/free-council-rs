/**
 * Hermes Free Council — native desktop plugin (in-app, no iframe).
 * Calls ctx.rest('/…') on /api/plugins/free-council/*; backend runs the
 * installed free-council binary via argv and reads its JSON files.
 */

import { PALETTE_AREA, ROUTES_AREA, SIDEBAR_NAV_AREA, STATUSBAR_AREAS, Tip, haptic, host } from '@hermes/plugin-sdk'
import { createElement as h, useEffect, useState } from 'react'

const ID = 'free-council'
const WRAP = 'h-full overflow-auto p-3 flex flex-col gap-3 text-sm'
const CARD = 'rounded-lg border border-(--ui-stroke-secondary) p-3 flex flex-col gap-2'
const BTN = 'min-h-[40px] rounded-md border border-(--ui-stroke-secondary) px-3 py-1.5 text-sm hover:bg-(--chrome-action-hover) disabled:opacity-50'
const MUTED = 'text-xs text-(--ui-text-tertiary)'
const MONO = 'font-mono text-xs break-all'

function errText(e) {
  if (!e) return ''
  return typeof e === 'string' ? e : e.message || String(e)
}

function Panel({ title, children }) {
  return h('div', { className: CARD }, title ? h('div', { className: 'text-sm font-semibold' }, title) : null, children)
}

function Btn({ children, onClick, disabled }) {
  return h('button', { type: 'button', disabled, onClick, className: BTN, children })
}

function Pre({ children }) {
  return h('pre', {
    className: 'whitespace-pre-wrap break-words rounded-md border border-(--ui-stroke-secondary) p-2 text-xs',
    style: { fontFamily: 'ui-monospace, monospace', maxHeight: 360, overflow: 'auto' },
    children
  })
}

function Pill({ ok, children }) {
  return h('span', {
    className: 'inline-flex items-center rounded px-1.5 py-0.5 text-[0.7rem] ' + (ok ? 'bg-emerald-500/15 text-emerald-300' : 'bg-red-500/15 text-red-300'),
    children
  })
}

function FreeCouncilPage({ rest }) {
  const [seats, setSeats] = useState(null)
  const [receipts, setReceipts] = useState(null)
  const [err, setErr] = useState('')
  const [dailyText, setDailyText] = useState('')
  const [busy, setBusy] = useState(false)

  function loadSeats() {
    setErr('')
    rest('/seats').then(setSeats).catch(e => setErr(errText(e)))
  }
  function loadReceipts() {
    rest('/receipts').then(setReceipts).catch(() => setReceipts(null))
  }
  useEffect(() => {
    loadSeats()
    loadReceipts()
    const t = setInterval(loadSeats, 45000)
    return () => clearInterval(t)
  }, [])

  function daily() {
    setBusy(true); setDailyText(''); setErr('')
    rest('/daily', { method: 'POST', body: {} }).then(d => {
      setDailyText(d.text || d.error || '')
      loadSeats()
      loadReceipts()
    }).catch(e => setErr(errText(e))).finally(() => setBusy(false))
  }

  const list = seats && Array.isArray(seats.seats) ? seats.seats : []
  const ready = list.filter(s => s.ready).length
  const state = seats && seats.state ? seats.state : {}
  const receiptList = receipts && Array.isArray(receipts.receipts) ? receipts.receipts : []
  return h('div', { className: WRAP },
    h('div', { className: 'flex flex-col gap-1' },
      h('div', { className: 'text-base font-semibold' }, 'Free Council'),
      h('div', { className: MUTED }, "Free LLM seats, today's new models and receipts — inside Hermes.")
    ),
    h('div', { className: 'flex flex-wrap gap-2' },
      h(Btn, { onClick: loadSeats, children: 'Refresh seats' }),
      h(Btn, { onClick: daily, disabled: busy, children: busy ? 'Refreshing daily…' : 'Refresh daily' }),
      h(Btn, { onClick: loadReceipts, children: 'Refresh receipts' })
    ),
    err ? h('div', { className: 'rounded-md px-2 py-1.5 text-xs bg-red-500/10 text-red-200' }, err) : null,
    h(Panel, { title: 'Status' },
      h('div', { className: 'flex flex-wrap gap-2 items-center' },
        h(Pill, { ok: ready > 0, children: ready + ' ready of ' + list.length + ' providers' }),
        state.last_refresh ? h(Pill, { ok: true, children: 'last refresh ' + state.last_refresh }) : null,
        state.refresh_count != null ? h('span', { className: MUTED }, 'refreshes: ' + state.refresh_count) : null,
        state.new_models && state.new_models.length ? h(Pill, { ok: true, children: state.new_models.length + ' new models today' }) : null
      ),
      !seats ? h('div', { className: MUTED }, 'Loading seats…') : null
    ),
    dailyText ? h(Panel, { title: 'Daily refresh' }, h(Pre, { children: dailyText })) : null,
    h(Panel, { title: 'Seats' },
      list.length ? list.map(s => h('div', { key: s.provider || s.name, className: 'rounded-md border border-(--ui-stroke-secondary) p-2 flex flex-col gap-1' },
        h('div', { className: 'flex flex-wrap items-center gap-2' },
          h('b', null, s.name || s.provider),
          h(Pill, { ok: !!s.ready, children: s.ready ? 'READY' : (s.reason || 'missing key') }),
          s.profile ? h('span', { className: MONO }, 'profile: ' + s.profile) : null
        ),
        s.env_var ? h('div', { className: MUTED }, s.env_var + (s.key_source ? ' via ' + s.key_source : ' — no key')) : null,
        s.models && s.models.length ? h('div', { className: 'text-xs break-words' }, 'models: ' + s.models.join(', ')) : null,
        s.base_url ? h('div', { className: MUTED + ' font-mono break-all' }, s.base_url) : null
      )) : h('div', { className: MUTED }, 'No seats saved yet. Click Refresh seats to run free-council seats list.')
    ),
    h(Panel, { title: "Today's digest" },
      seats && seats.today_md ? h(Pre, { children: seats.today_md }) : h('div', { className: MUTED }, 'No today.md yet — run Refresh daily.')
    ),
    receiptList.length ? h(Panel, { title: 'Recent council receipts' },
      receiptList.map(r => h('details', { key: r.name, className: 'border-b border-(--ui-stroke-secondary) pb-1' },
        h('summary', { className: 'cursor-pointer py-1' }, r.name, r.modified ? h('span', { className: MUTED }, ' · ' + new Date(r.modified * 1000).toLocaleString()) : null),
        h(Pre, { children: r.data ? JSON.stringify(r.data, null, 2) : '(unreadable)' })
      ))
    ) : null
  )
}

function CouncilChip() {
  return h(Tip, { label: 'Free Council — free LLM seats and daily digest' },
    h('button', {
      type: 'button',
      className: 'inline-flex h-full items-center gap-1 px-1.5 text-[0.6875rem] transition-colors text-(--ui-text-tertiary) hover:bg-(--chrome-action-hover) hover:text-foreground',
      onClick: () => { haptic('tap'); host.navigate('/free-council') },
      children: 'Free'
    })
  )
}

export default {
  id: ID,
  name: 'Free Council',
  register(ctx) {
    ctx.register({
      id: 'page',
      area: ROUTES_AREA,
      title: 'Free Council',
      data: { path: '/free-council' },
      render: () => h(FreeCouncilPage, { rest: ctx.rest })
    })
    ctx.register({
      id: 'nav',
      area: SIDEBAR_NAV_AREA,
      data: { path: '/free-council', label: 'Free Council', codicon: 'sparkle' }
    })
    ctx.register({
      id: 'chip',
      area: STATUSBAR_AREAS.right,
      order: 7,
      render: () => h(CouncilChip, {})
    })
    ctx.register({
      id: 'palette',
      area: PALETTE_AREA,
      data: {
        id: 'free-council.open',
        label: 'Free Council: Open free seats',
        keywords: ['free', 'council', 'seats', 'providers', 'models'],
        run: () => host.navigate('/free-council')
      }
    })
  }
}
