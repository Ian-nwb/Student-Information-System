import { A } from '@solidjs/router'
import { ChevronRight } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import { DAYS, hhmm, manila } from '../components/ui'
import { partName } from '../lib/academics'
import { api } from '../lib/api'
import { clockTime } from '../lib/hr'
import { can, hasRole, me, school } from '../lib/session'
import Loading from '../components/Loading'

/** What each job has to act on: [permission, label, page, list whose total is the count]. */
const QUEUES = [
  ['enrollment.manage', 'Applications to review', '/enrollment', '/enrollments?status=submitted'],
  ['documents.manage', 'Open document requests', '/document-requests', '/document-requests?status=open&page=1'],
  ['billing.manage', 'Payments to verify', '/billing/payments', '/billing/payments?status=pending&page=1'],
  ['hr.manage', 'Leave requests to decide', '/hr/leave', '/hr/leave?status=pending&q=&page=1'],
  ['library.manage', 'Research papers to review', '/library', '/library?q=&strand=&school_year=&status=submitted&page=1'],
  ['tickets.maintenance', 'Maintenance tickets not closed', '/tickets', '/tickets?department=maintenance&status=active&q=&page=1'],
  ['tickets.it', 'IT tickets not closed', '/tickets', '/tickets?department=it&status=active&q=&page=1'],
]

const Panel = (props) => (
  <section class="panel">
    <h2 class="border-b border-line px-4 py-2.5 font-semibold">{props.title}</h2>
    {props.children}
  </section>
)

/** Every list loads by itself, so one that fails does not hide the others. */
function Queue(props) {
  const [list] = createResource(() => api(props.load))
  return (
    <li>
      <A href={props.href} class="flex min-h-14 items-center gap-4 px-4 py-2 hover:bg-canvas">
        <span class="min-w-9 text-2xl font-semibold tabular-nums" classList={{ 'text-accent': list.latest?.total > 0, 'text-muted': !list.latest?.total }}>
          {list.error ? '–' : list.latest?.total ?? ' '}
        </span>
        <span class="flex-1">{props.label}<Show when={list.error}><span class="block text-sm text-danger">Could not load</span></Show></span>
        <ChevronRight size={18} class="shrink-0 text-muted" />
      </A>
    </li>
  )
}

function TimeToday() {
  const [record] = createResource(() => api(`/my/time-record?from=${manila()}&to=${manila()}`))
  const entries = () => (record.error ? [] : record.latest?.record?.days[0]?.entries ?? []).filter((t) => !t.void)
  const open = () => entries().find((t) => !t.time_out)
  return (
    <Panel title="Your time today">
      <div class="px-4 py-3">
        <Show when={!record.error} fallback={<p class="text-sm text-danger" role="alert">{record.error.message}</p>}>
          <Show when={record.latest} fallback={<Loading small />}>
            <Show when={record.latest.record} fallback={<p class="text-sm text-muted">HR has not added your employee record yet.</p>}>
              <Show when={entries().length} fallback={<p>Not timed in yet.</p>}>
                <For each={entries()}>{(t) => <p class="tabular-nums">In {clockTime(t.time_in)}{t.time_out ? `, out ${clockTime(t.time_out)}` : ''}</p>}</For>
              </Show>
              <A href="/my/time-record" class="btn btn-primary mt-3 w-full sm:w-auto">{open() ? 'Go to time out' : 'Go to time in'}</A>
            </Show>
          </Show>
        </Show>
      </div>
    </Panel>
  )
}

function ClassesToday() {
  const [data] = createResource(() => api('/my/schedule'))
  const day = new Date(`${manila()}T00:00:00`).getDay() || 7
  const rows = () => (data.error ? [] : data.latest?.rows ?? []).filter((r) => r.day === day)
  return (
    <Panel title={`Classes today, ${DAYS[day - 1] ?? 'Sunday'}`}>
      <Show when={!data.error} fallback={<p class="px-4 py-3 text-sm text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<Loading small />}>
          <Show when={rows().length} fallback={<p class="px-4 py-3 text-muted">No classes today.</p>}>
            <ul class="divide-y divide-line">
              <For each={rows()}>
                {(r) => (
                  <li class="grid grid-cols-[6.5rem_1fr] gap-3 px-4 py-2.5 text-sm">
                    <span class="font-mono tabular-nums">{hhmm(r.starts_at)}-{hhmm(r.ends_at)}</span>
                    <span><span class="block font-medium">{r.subject}</span><span class="text-muted">{r.grade_level} {r.section}{r.room ? `, ${r.room}` : ''}{r.semester ? `, ${partName(school().periods, r.semester).toLowerCase()}` : ''}</span></span>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </Show>
      </Show>
      <div class="flex flex-wrap gap-2 border-t border-line px-4 py-3"><A href="/my/classes" class="btn">Class records</A><A href="/my/schedule" class="btn">Full schedule</A></div>
    </Panel>
  )
}

/** The start page of staff: their work for the day. The Owner sees the dashboard instead. */
export default function StaffHome() {
  const queues = () => QUEUES.filter(([permission]) => can(permission))
  return (
    <div class="grid items-start gap-4 lg:grid-cols-[1fr_20rem]">
      <div class="space-y-4">
        <Show when={hasRole('faculty')}><ClassesToday /></Show>
        <Show when={queues().length}>
          <Panel title="Waiting for you">
            <ul class="divide-y divide-line"><For each={queues()}>{([, label, href, load]) => <Queue label={label} href={href} load={load} />}</For></ul>
          </Panel>
        </Show>
        <Show when={!queues().length && !hasRole('faculty')}>
          <p class="panel px-4 py-3">Signed in as {me().full_name}, {me().role_names.join(', ')}. Use the menu to open a page.</p>
        </Show>
      </div>
      <Show when={!hasRole('superadmin')}><TimeToday /></Show>
    </div>
  )
}
