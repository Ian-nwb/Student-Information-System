import { Settings2 } from 'lucide-solid'
import { createResource, createSignal, For, Match, Switch } from 'solid-js'
import { Async, createAction, DataTable, Drawer, Field, Message, PageHeader, Pager, when } from '../../components/ui'
import { api } from '../../lib/api'
import { daysText, LEAVE_STATUSES, leaveDates, leaveLength } from '../../lib/hr'
import Decide from './Decide'
import { LeaveStatus } from './LeaveParts'

function TypeForm(props) {
  const { busy, error, run } = createAction()
  const [saved, setSaved] = createSignal(false)
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const body = { days: Number(f.get('days')), carry_over: Number(f.get('carry_over')) }
    run(() => api(`/hr/leave-types/${props.type.key}`, { method: 'PUT', body })).then(setSaved)
  }
  return (
    <form class="space-y-2 py-3" onSubmit={submit}>
      <p class="font-medium">{props.type.name}</p>
      <Message tone="danger">{error()}</Message>
      <div class="flex items-end gap-3">
        <Field label="Days per year">
          <input class="input tabular-nums" name="days" type="number" min="0" max="366" step="0.5" required value={props.type.days_per_year} onInput={() => setSaved(false)} />
        </Field>
        <Field label="Most carried over">
          <input class="input tabular-nums" name="carry_over" type="number" min="0" max="366" step="0.5" required value={props.type.carry_over} onInput={() => setSaved(false)} />
        </Field>
        <button class="btn" disabled={busy()} aria-label={`Save ${props.type.name}`}>{saved() ? 'Saved' : 'Save'}</button>
      </div>
    </form>
  )
}

function TypesForm() {
  const [types, { refetch }] = createResource(() => api('/hr/leave-types'))
  return (
    <>
      <p class="mb-2 text-sm text-muted">
        Paid days every employee gets per calendar year, and how many unused days can move to the next year. Give maternity, paternity and solo parent leave to the employees entitled to it, from their own leave page.
      </p>
      <Async resource={types} refetch={refetch} empty="No kinds of leave set up.">
        {(rows) => <div class="divide-y divide-line"><For each={rows()}>{(t) => <TypeForm type={t} />}</For></div>}
      </Async>
    </>
  )
}

/** Who gets unused days from last year, for HR to check before applying. */
function CarryOver(props) {
  const [data, { refetch }] = createResource(() => api('/hr/leave-carry-over'))
  const { busy, error, run } = createAction()
  const apply = () => run(() => api('/hr/leave-carry-over', { method: 'POST' })).then((ok) => ok && props.onDone())
  return (
    <div class="space-y-4">
      <p class="text-sm text-muted">
        Adds last year's unused days to this year, up to the most set for each kind of leave. Leave taken before the school used this system is not known here, so check the list first. Change one employee's number on their leave page.
      </p>
      <Message tone="danger">{error()}</Message>
      <Async resource={data} refetch={refetch} rows={(d) => d.rows} empty="Nothing to carry over. Set the most days that carry over under Leave types, or it was already done this year.">
        {(rows) => (
          <>
            <button class="btn btn-primary" disabled={busy()} onClick={apply}>Carry over from {data.latest.year - 1} to {data.latest.year}</button>
            <ul class="panel divide-y divide-line text-sm">
              <For each={rows()}>
                {(r) => (
                  <li class="flex items-center justify-between gap-3 px-3 py-2">
                    <span>{r.full_name}<span class="block text-xs text-muted">{r.type_name}, {daysText(r.unused)} unused</span></span>
                    <span class="font-medium whitespace-nowrap tabular-nums">{daysText(r.carried)}</span>
                  </li>
                )}
              </For>
            </ul>
          </>
        )}
      </Async>
    </div>
  )
}

/** HR and the Owner: everyone's leave requests. */
export default function Leave() {
  const [filter, setFilter] = createSignal({ status: 'pending', q: '', sort: '', page: 1 })
  const load = (f) => api(`/hr/leave?status=${f.status}&q=${encodeURIComponent(f.q)}&sort=${f.sort}&page=${f.page}`)
  const [list, { refetch }] = createResource(filter, load)
  const [drawer, setDrawer] = createSignal(null) // 'types' | 'carry' | a request
  const set = (patch) => setFilter({ ...filter(), page: 1, ...patch })
  const done = () => { setDrawer(null); refetch() }
  let timer
  const search = (q) => { clearTimeout(timer); timer = setTimeout(() => set({ q }), 250) }
  return (
    <>
      <PageHeader title="Leave">
        <button class="btn" onClick={() => setDrawer('carry')}>Carry over</button>
        <button class="btn" onClick={() => setDrawer('types')}><Settings2 size={16} /> Leave types</button>
      </PageHeader>
      <div class="mb-3 grid gap-2 sm:grid-cols-2 lg:w-2/3">
        <select class="input" aria-label="Status" onChange={(e) => set({ status: e.currentTarget.value })}>
          <For each={Object.entries(LEAVE_STATUSES)}>{([v, l]) => <option value={v} selected={v === 'pending'}>{l}</option>}</For>
          <option value="">All requests</option>
        </select>
        <input class="input" type="search" placeholder="Name or employee number" aria-label="Search leave requests" onInput={(e) => search(e.currentTarget.value)} />
      </div>
      <Async resource={list} refetch={refetch} rows={(l) => l.rows} empty={filter().q ? 'No requests match.' : 'No requests here.'}>
        {(rows) => (
          <>
            <DataTable
              csv="leave-requests"
              load={(page) => load({ ...filter(), page })}
              sort={filter().sort}
              onSort={(sort) => set({ sort })}
              rows={rows()}
              onSelect={setDrawer}
              selectLabel="Review"
              columns={[
                { label: 'Employee', sort: 'employee', cell: (r) => <><span class="font-medium">{r.full_name}</span><span class="block font-mono text-xs text-muted">{r.employee_number}</span></> },
                { label: 'Leave', sort: 'leave', cell: (r) => r.type_name },
                { label: 'Dates', sort: 'dates', cell: leaveDates },
                { label: 'Length', sort: 'length', cell: leaveLength },
                { label: 'Filed', sort: 'filed', cell: (r) => when(r.filed_at) },
                { label: 'Status', sort: 'status', cell: (r) => <LeaveStatus status={r.status} /> },
              ]}
              mobile={(r) => (
                <>
                  <span class="flex items-start justify-between gap-3"><span class="font-medium">{r.full_name}</span><LeaveStatus status={r.status} /></span>
                  <span class="block text-sm">{r.type_name}, {leaveLength(r)}</span>
                  <span class="block text-sm text-muted">{leaveDates(r)}</span>
                </>
              )}
            />
            <Pager total={list.latest.total} size={list.latest.page_size} page={filter().page} onPage={(page) => setFilter({ ...filter(), page })} />
          </>
        )}
      </Async>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={{ types: 'Leave types', carry: 'Carry over unused leave' }[drawer()] ?? 'Leave request'}>
        <Switch fallback={<Decide request={drawer()} onDone={done} />}>
          <Match when={drawer() === 'types'}><TypesForm /></Match>
          <Match when={drawer() === 'carry'}><CarryOver onDone={done} /></Match>
        </Switch>
      </Drawer>
    </>
  )
}
