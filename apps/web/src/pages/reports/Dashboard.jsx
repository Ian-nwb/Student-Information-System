import { A } from '@solidjs/router'
import { createResource, For, Show } from 'solid-js'
import { Badge, peso } from '../../components/ui'
import { api } from '../../lib/api'
import { period, RUN_STATUSES, runTone } from '../../lib/payroll'
import { DEPARTMENTS } from '../../lib/tickets'
import { Figures } from './Report'
import Loading from '../../components/Loading'

/** Labeled horizontal bars of one measure. Every value is written out, so the bars only help compare. */
function Bars(props) {
  const most = () => Math.max(1, ...props.items.map((i) => i.of ?? i.value))
  const width = (n) => `${(Math.max(0, n) / most()) * 100}%`
  return (
    <ul class="panel grid grid-cols-[auto_minmax(3rem,1fr)_auto] gap-x-3 gap-y-2 p-4 text-sm">
      <For each={props.items}>
        {(i) => (
          <li class="col-span-3 grid grid-cols-subgrid items-center">
            <span>{i.label}</span>
            <span class="relative h-2.5" aria-hidden="true">
              <Show when={i.of}><span class="absolute inset-y-0 left-0 rounded-r bg-line" style={{ width: width(i.of) }} /></Show>
              <span class="absolute inset-y-0 left-0 rounded-r bg-accent" style={{ width: width(i.value) }} />
            </span>
            <span class="text-right tabular-nums">{i.text}</span>
          </li>
        )}
      </For>
    </ul>
  )
}

const Section = (props) => (
  <section class="min-w-0">
    <div class="mb-2 flex items-baseline justify-between gap-3"><h2 class="font-semibold">{props.title}</h2><A href={props.href} class="inline-flex min-h-11 items-center text-sm underline md:min-h-0">{props.link}</A></div>
    {props.children}
  </section>
)

/** The Owner's home page: the current school year at a glance. */
export default function Dashboard() {
  const [data, { refetch }] = createResource(() => api('/dashboard'))
  const d = () => data.latest
  const sum = (key) => d().enrollment.reduce((n, r) => n + r[key], 0)
  const r = () => d().receivables
  const month = (iso) => new Date(`${iso}T00:00:00`).toLocaleDateString('en-PH', { month: 'short', year: 'numeric' })
  const share = () => (r().billed_centavos ? `${Math.round((r().collected_centavos / r().billed_centavos) * 100)}% of ${peso(r().billed_centavos)} billed` : 'Nothing billed yet')
  return (
    <Show when={!data.error} fallback={<div class="panel p-4"><p class="mb-3 text-danger" role="alert">{data.error.message}</p><button class="btn" onClick={refetch}>Try again</button></div>}>
      <Show when={d()} fallback={<Loading />}>
        <Show when={d().school_year} fallback={<p class="panel p-4">Set the current school year to see the dashboard. <A href="/setup/school-years" class="underline">Go to school years</A></p>}>
          <p class="mb-3 text-sm text-muted">School year {d().school_year}</p>
          <Figures items={[
            ['Enrolled', sum('enrolled'), `of ${sum('capacity')} seats`],
            ['Collected', peso(r().collected_centavos), share()],
            ['Outstanding', peso(r().balance_centavos), `${r().with_balance} ${r().with_balance === 1 ? 'student' : 'students'} with a balance`],
            ['Payments to verify', peso(r().pending_centavos), 'Sent by families, not yet posted'],
          ]} />
          <div class="grid items-start gap-6 lg:grid-cols-2">
            <Section title="Enrolled per grade level, of seats" href="/reports/enrollment" link="Enrollment summary">
              <Bars items={d().enrollment.map((g) => ({ label: `${g.grade_level}${g.strand ? ` ${g.strand}` : ''}`, value: g.enrolled, of: g.capacity, text: `${g.enrolled} of ${g.capacity}` }))} />
            </Section>
            <div class="min-w-0 space-y-6">
              <Section title="Collections per month, less refunds" href="/reports/collections" link="Collection report">
                <Bars items={d().months.map((m) => ({ label: month(m.month), value: m.amount_centavos, text: peso(m.amount_centavos) }))} />
              </Section>
              <Section title="Open tickets" href="/tickets" link="Ticket queue">
                <ul class="panel divide-y divide-line text-sm">
                  <For each={d().tickets}>
                    {(t) => <li class="flex flex-wrap justify-between gap-3 px-4 py-2"><span class="font-medium">{DEPARTMENTS[t.department]}</span><span class="text-muted">{t.unassigned} not assigned, {t.being_handled} being handled<Show when={t.urgent}><span class="text-danger">, {t.urgent} urgent</span></Show></span></li>}
                  </For>
                </ul>
              </Section>
              <Section title="Payroll" href="/payroll" link="All payrolls">
                <Show when={d().payroll.length} fallback={<p class="panel p-4 text-sm text-muted">No payroll prepared yet.</p>}>
                  <ul class="panel divide-y divide-line text-sm">
                    <For each={d().payroll}>
                      {(p) => (
                        <li><A href={`/payroll/${p.id}`} class="flex min-h-11 flex-wrap items-center justify-between gap-x-3 px-4 py-2 hover:bg-canvas"><span>{period(p)}</span><span class="flex items-center gap-3"><Badge tone={runTone(p.status)}>{RUN_STATUSES[p.status]}</Badge><span class="font-medium tabular-nums">{peso(p.net_centavos)}</span></span></A></li>
                      )}
                    </For>
                  </ul>
                  <p class="mt-1 text-xs text-muted">Net pay per cutoff.</p>
                </Show>
              </Section>
            </div>
          </div>
        </Show>
      </Show>
    </Show>
  )
}
