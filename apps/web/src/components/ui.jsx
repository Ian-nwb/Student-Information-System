import { ChevronDown, ChevronsUpDown, ChevronUp, Download, X } from 'lucide-solid'
import { createEffect, createMemo, createSignal, For, getOwner, Show } from 'solid-js'
import { allRows, cellText, download, toCsv } from '../lib/csv'
import Loading from './Loading'

export const when = (iso) =>
  new Date(iso).toLocaleString('en-PH', { dateStyle: 'medium', timeStyle: 'short' })

export function Field(props) {
  return (
    <label class="block">
      <span class="mb-1 block text-sm font-medium">{props.label}</span>
      {props.children}
      <Show when={props.hint}>
        <span class="mt-1 block text-sm text-muted">{props.hint}</span>
      </Show>
    </label>
  )
}

export function Message(props) {
  return (
    <Show when={props.children}>
      <p
        role={props.tone === 'danger' ? 'alert' : 'status'}
        class="rounded-md border border-line bg-surface px-3 py-2 text-sm"
        classList={{ 'text-danger': props.tone === 'danger', 'text-ok': props.tone === 'ok' }}
      >
        {props.children}
      </p>
    </Show>
  )
}

export function PageHeader(props) {
  return (
    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-xl font-semibold">{props.title}</h1>
      <div class="flex flex-wrap gap-2">{props.children}</div>
    </div>
  )
}

export function Badge(props) {
  return (
    <span
      class="inline-block rounded-md border border-line px-2 py-0.5 text-xs font-medium whitespace-nowrap"
      classList={{ 'text-ok': props.tone === 'ok', 'text-danger': props.tone === 'danger', 'text-warn': props.tone === 'warn', 'text-muted': !props.tone }}
    >
      {props.children}
    </span>
  )
}

/** Loading, error and empty handling shared by every list. */
export function Async(props) {
  const rows = () => (props.rows ? props.rows(props.resource.latest) : props.resource.latest)
  return (
    <Show
      when={!props.resource.error}
      fallback={
        <div class="panel p-4">
          <p class="mb-3 text-danger" role="alert">{props.resource.error.message}</p>
          <button class="btn" onClick={() => props.refetch()}>Try again</button>
        </div>
      }
    >
      <Show when={props.resource.latest} fallback={<div class="panel"><Loading /></div>}>
        <Show when={rows().length} fallback={<p class="panel p-4 text-muted">{props.empty}</p>}>
          {props.children(rows)}
        </Show>
      </Show>
    </Show>
  )
}

/** Saves rows as a CSV file. With `load(page)` the file has every page of a paged list. */
export function CsvButton(props) {
  const owner = getOwner()
  const { busy, error, run } = createAction()
  const save = () => run(async () => {
    const { rows, cut } = props.load ? await allRows(props.load) : { rows: props.rows, cut: false }
    download(`${props.name}-${manila()}`, toCsv(props.columns, rows, owner))
    if (cut) throw new Error(`The list is too long for one file, so it has the first ${rows.length} rows. Use the filters to get the rest.`)
  })
  return (
    <div class="mt-2 space-y-2 print:hidden">
      <button class="btn" disabled={busy()} onClick={save}><Download size={16} /> {busy() ? 'Preparing' : 'Download CSV'}</button>
      <Message tone="danger">{error()}</Message>
    </div>
  )
}

/** A cell's text as something to sort by: a number, a date, a length of time, or the text itself. */
function sortKey(text) {
  if (!text) return null
  const plain = text.replace(/[₱,%]/g, '')
  if (/^-?\d+(\.\d+)?$/.test(plain)) return Number(plain)
  const time = text.match(/^(?:(\d+) ?hr?)? ?(?:(\d+) ?m(?:in)?)?$/)
  if (time) return Number(time[1] ?? 0) * 60 + Number(time[2] ?? 0)
  const date = /^[A-Z][a-z]{2} \d{1,2}, \d{4}/.test(text) ? Date.parse(text.split(' to ')[0]) : NaN
  return Number.isNaN(date) ? text : date
}

function compare(a, b) {
  if (typeof a === 'number' && typeof b === 'number') return a - b
  return String(a).localeCompare(String(b), 'en-PH', { numeric: true, sensitivity: 'base' })
}

/**
 * A table from tablet width up and on paper, a tappable list on phones.
 * `csv` names the download of these rows. A paged list also gives `load(page)`,
 * so the file has every page of the current filters. Lists shown whole sort by
 * a click on a heading. A paged one sorts on the server: columns with a `sort` key
 * can be clicked, `sort` is the current order ("name" or "-name"), and `onSort`
 * gets the new one, or '' for the list's own order.
 */
export function DataTable(props) {
  const owner = getOwner()
  const [order, setOrder] = createSignal(null) // { label, down }
  const paged = () => !!props.load
  const sortable = (c) => (paged() ? !!(c.sort && props.onSort) : typeof c.label === 'string' && c.label !== '' && props.rows.length > 1)
  const current = () => {
    if (!paged()) return order()
    const key = (props.sort ?? '').replace(/^-/, '')
    const column = key && props.columns.find((c) => c.sort === key)
    return column ? { label: column.label, down: props.sort.startsWith('-') } : null
  }
  // Up, down, then back to the order the list came in.
  const after = (o, label) => (o?.label !== label ? { label, down: false } : o.down ? null : { label, down: true })
  const next = (label) => {
    if (!paged()) return setOrder((o) => after(o, label))
    const o = after(current(), label)
    props.onSort(o ? `${o.down ? '-' : ''}${props.columns.find((c) => c.label === label).sort}` : '')
  }
  const rows = createMemo(() => {
    const column = order() && props.columns.find((c) => c.label === order().label)
    if (!column || props.load) return props.rows
    const keyed = props.rows.map((row) => [sortKey(cellText(column, row, owner)), row])
    // Blanks stay last either way.
    keyed.sort(([a], [b]) => (a === null || b === null ? (a === null) - (b === null) : compare(a, b) * (order().down ? -1 : 1)))
    return keyed.map(([, row]) => row)
  })
  const Heading = (p) => (
    <Show when={sortable(p.column)} fallback={p.column.label}>
      <button class="-mx-1 inline-flex items-center gap-1 rounded px-1 text-left hover:text-ink" onClick={() => next(p.column.label)}>
        {p.column.label}
        <span class="print:hidden" aria-hidden="true">
          <Show when={current()?.label === p.column.label} fallback={<ChevronsUpDown size={14} class="opacity-40" />}>
            {current().down ? <ChevronDown size={14} /> : <ChevronUp size={14} />}
          </Show>
        </span>
      </button>
    </Show>
  )
  const direction = (c) => (current()?.label === c.label ? (current().down ? 'descending' : 'ascending') : undefined)
  return (
    <>
      <ul class="panel divide-y divide-line md:hidden print:hidden">
        <For each={rows()}>
          {(row) => (
            <li>
              <Show when={props.onSelect} fallback={<div class="px-4 py-3">{props.mobile(row)}</div>}>
                <button class="block min-h-11 w-full px-4 py-3 text-left" onClick={() => props.onSelect(row)}>
                  {props.mobile(row)}
                </button>
              </Show>
            </li>
          )}
        </For>
      </ul>
      <div class="panel relative hidden overflow-x-auto md:block print:block print:border-0">
        <table class="w-full text-left text-sm">
          <thead class="border-b border-line text-muted">
            <tr>
              <For each={props.columns}>{(c) => <th class="px-4 py-2 font-medium" aria-sort={direction(c)}><Heading column={c} /></th>}</For>
              <Show when={props.onSelect}>
                <th class="px-4 py-2 print:hidden"><span class="sr-only">Actions</span></th>
              </Show>
            </tr>
          </thead>
          <tbody class="divide-y divide-line">
            <For each={rows()}>
              {(row) => (
                <tr>
                  <For each={props.columns}>{(c) => <td class="px-4 py-2 align-top">{c.cell(row)}</td>}</For>
                  <Show when={props.onSelect}>
                    <td class="px-4 py-1 text-right print:hidden">
                      <button class="btn" onClick={() => props.onSelect(row)}>{props.selectLabel ?? 'Edit'}</button>
                    </td>
                  </Show>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
      <Show when={props.csv}><CsvButton name={props.csv} rows={rows()} columns={props.columns} load={props.load} /></Show>
    </>
  )
}

export function Pager(props) {
  const pages = () => Math.max(1, Math.ceil(props.total / props.size))
  return (
    <div class="mt-3 flex items-center justify-between gap-3 text-sm text-muted">
      <span>{props.total} total, page {props.page} of {pages()}</span>
      <div class="flex gap-2">
        <button class="btn" disabled={props.page <= 1} onClick={() => props.onPage(props.page - 1)}>Previous</button>
        <button class="btn" disabled={props.page >= pages()} onClick={() => props.onPage(props.page + 1)}>Next</button>
      </div>
    </div>
  )
}

/** Native dialog: focus trapping and Escape come with the platform. */
export function Drawer(props) {
  let ref
  createEffect(() => {
    if (props.open && !ref.open) ref.showModal()
    if (!props.open && ref.open) ref.close()
  })
  return (
    <dialog
      ref={ref}
      class="drawer"
      classList={{ 'drawer-left': props.left }}
      aria-label={props.title}
      onClose={() => props.onClose()}
      onClick={(e) => e.target === ref && ref.close()}
    >
      <Show when={props.open}>
        <div class="flex h-full flex-col">
          <header class="flex items-center justify-between border-b border-line py-1 pr-1 pl-4">
            <h2 class="font-semibold">{props.title}</h2>
            <button class="inline-flex size-11 items-center justify-center rounded-md hover:bg-current/10" aria-label="Close" onClick={() => ref.close()}>
              <X size={18} />
            </button>
          </header>
          <div class="flex-1 overflow-y-auto p-4">{props.children}</div>
        </div>
      </Show>
    </dialog>
  )
}

/** Busy and error state for a form or button. `run` resolves to true on success. */
export function createAction() {
  const [busy, setBusy] = createSignal(false)
  const [error, setError] = createSignal('')
  async function run(fn) {
    setBusy(true)
    setError('')
    try {
      await fn()
      return true
    } catch (e) {
      setError(e.message)
      return false
    } finally {
      setBusy(false)
    }
  }
  return { busy, error, run }
}

const pesoFormat = new Intl.NumberFormat('en-PH', { style: 'currency', currency: 'PHP' })
export const peso = (centavos) => pesoFormat.format(centavos / 100)

/** "12,500.50" to 1250050. NaN when it is not a valid amount. */
export function toCentavos(text) {
  const match = /^(\d+)(?:\.(\d{1,2}))?$/.exec(String(text).replaceAll(',', '').trim())
  return match ? Number(match[1]) * 100 + Number((match[2] ?? '').padEnd(2, '0')) : NaN
}

export const DAYS = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']
export const hhmm = (time) => time.slice(0, 5)
/** The date in the Philippines at a moment, today by default, as YYYY-MM-DD. */
export const manila = (at = Date.now()) => new Date(at).toLocaleDateString('en-CA', { timeZone: 'Asia/Manila' })
export const formatDate = (iso) =>
  new Date(`${iso}T00:00:00`).toLocaleDateString('en-PH', { dateStyle: 'medium' })

/** Rows of a weekly timetable grouped by day. `rows` need day, starts_at, ends_at. */
export function Timetable(props) {
  const days = () => DAYS.map((name, i) => ({ name, rows: props.rows.filter((r) => r.day === i + 1) })).filter((d) => d.rows.length)
  return (
    <div class="space-y-3">
      <For each={days()}>
        {(day) => (
          <section class="panel">
            <h2 class="border-b border-line px-4 py-2 text-sm font-semibold">{day.name}</h2>
            <ul class="divide-y divide-line">
              <For each={day.rows}>
                {(row) => (
                  <li class="grid grid-cols-[6.5rem_1fr] gap-3 px-4 py-2 text-sm">
                    <span class="font-mono tabular-nums">{hhmm(row.starts_at)}-{hhmm(row.ends_at)}</span>
                    <span>{props.children(row)}</span>
                  </li>
                )}
              </For>
            </ul>
          </section>
        )}
      </For>
    </div>
  )
}
