import { Printer } from 'lucide-solid'
import { createSignal, Show } from 'solid-js'
import School from '../../components/School'
import { createAction, Field, formatDate, manila, Message, PageHeader, when } from '../../components/ui'
import { me } from '../../lib/session'

/** A report on screen, and the same on paper with the school's name above it. */
export default function Report(props) {
  return (
    <>
      <div class="print:hidden">
        <PageHeader title={props.title}><button class="btn" onClick={() => window.print()}><Printer size={16} /> Print or save as PDF</button></PageHeader>
        <div class="mb-4">{props.filters}</div>
      </div>
      <header class="mb-4 hidden border-b border-line pb-3 print:block">
        <School />
        <p class="mt-3 font-semibold">{props.title}</p>
        <p class="text-sm text-muted">{props.covers}. Printed by {me().full_name}, {when(Date.now())}.</p>
      </header>
      {props.children}
    </>
  )
}

/** The current month up to today. */
export function createPeriod() {
  return createSignal({ from: `${manila().slice(0, 7)}-01`, to: manila() })
}

export const periodText = (p) => (p.from === p.to ? formatDate(p.from) : `${formatDate(p.from)} to ${formatDate(p.to)}`)

export function PeriodForm(props) {
  const { error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const { from, to } = Object.fromEntries(new FormData(e.currentTarget))
    run(() => {
      if (to < from) throw new Error('The last day must be on or after the first day')
      props.onChange({ from, to })
    })
  }
  return (
    <form class="space-y-2" onSubmit={submit}>
      <div class="flex flex-wrap items-end gap-3">
        <Field label="From"><input class="input" type="date" name="from" required value={props.period.from} /></Field>
        <Field label="To"><input class="input" type="date" name="to" required value={props.period.to} /></Field>
        <button class="btn">Show</button>
      </div>
      <Message tone="danger">{error()}</Message>
    </form>
  )
}

/** Headline numbers above a report. */
export function Figures(props) {
  return (
    <dl class="panel mb-5 grid grid-cols-2 text-sm lg:grid-cols-4 lg:divide-x lg:divide-line print:grid-cols-4">
      {props.items.map(([label, value, note]) => (
        <div class="min-w-0 px-4 py-3">
          <dt class="text-muted">{label}</dt>
          <dd class="text-lg font-semibold break-words tabular-nums">{value}</dd>
          <Show when={note}><dd class="text-muted">{note}</dd></Show>
        </div>
      ))}
    </dl>
  )
}

export const Heading = (props) => <h2 class="mt-6 mb-2 font-semibold break-after-avoid">{props.children}</h2>
