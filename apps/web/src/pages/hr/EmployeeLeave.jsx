import { A, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, Show } from 'solid-js'
import { createAction, Drawer, Field, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { me } from '../../lib/session'
import Decide from './Decide'
import { Credits, Requests } from './LeaveParts'
import Loading from '../../components/Loading'

function CreditForm(props) {
  const c = props.credit
  const { busy, error, run } = createAction()
  const save = (days, carried) => run(() => api(`/hr/employees/${props.employeeId}/leave-credits/${c.key}`, { method: 'PUT', body: { year: props.year, days, carried } })).then((ok) => ok && props.onDone())
  return (
    <form class="space-y-4" onSubmit={(e) => { e.preventDefault(); const f = new FormData(e.currentTarget); save(!c.custom && Number(f.get('days')) === c.days ? null : Number(f.get('days')), Number(f.get('carried'))) }}>
      <Field label={`${c.name} leave in ${props.year} (days)`} hint={c.every_day ? 'Counted in calendar days, with rest days and holidays.' : 'Counted in working days.'}>
        <input class="input tabular-nums" type="number" name="days" min="0" max="366" step="0.5" required value={c.days} />
      </Field>
      <Field label={`Carried over from ${props.year - 1} (days)`}>
        <input class="input tabular-nums" type="number" name="carried" min="0" max="366" step="0.5" required value={c.carried} />
      </Field>
      <Message tone="danger">{error()}</Message>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>Save</button>
        <Show when={c.custom}><button type="button" class="btn" disabled={busy()} onClick={() => save(null, c.carried)}>Use the usual number</button></Show>
      </div>
    </form>
  )
}

/** HR: one employee's leave credits per year, and their requests. */
export default function EmployeeLeave() {
  const params = useParams()
  const thisYear = Number(manila().slice(0, 4))
  const [year, setYear] = createSignal(thisYear)
  const [data, { refetch }] = createResource(() => ({ id: params.id, year: year() }), (r) => api(`/hr/employees/${r.id}/leave?year=${r.year}`))
  const [drawer, setDrawer] = createSignal(null) // {credit} | {request}
  const done = () => { setDrawer(null); refetch() }
  const own = () => data.latest.user_id === me().id
  return (
    <>
      <A href="/hr/leave" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Leave</A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<Loading />}>
          <PageHeader title={data.latest.full_name} />
          <p class="mb-4 text-sm text-muted"><span class="font-mono">{data.latest.employee_number}</span>, {data.latest.position}, {data.latest.department}</p>
          <div class="mb-2 flex items-center justify-between gap-3">
            <h2 class="font-semibold">Credits</h2>
            <select class="input w-auto" aria-label="Year" onChange={(e) => setYear(Number(e.currentTarget.value))}>
              {[thisYear - 1, thisYear, thisYear + 1].map((y) => <option value={y} selected={y === thisYear}>{y}</option>)}
            </select>
          </div>
          <Credits
            credits={data.latest.credits}
            action={own() ? undefined : (c) => <button class="btn" aria-label={`Change ${c.name} days`} onClick={() => setDrawer({ credit: c })}>Change</button>}
          />
          <h2 class="mb-2 font-semibold">Requests</h2>
          <Requests rows={data.latest.requests} onSelect={(request) => setDrawer({ request })} />
        </Show>
      </Show>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={drawer()?.credit ? 'Leave credits' : 'Leave request'}>
        {drawer()?.credit
          ? <CreditForm credit={drawer().credit} employeeId={params.id} year={year()} onDone={done} />
          : <Decide request={drawer().request} onDone={done} />}
      </Drawer>
    </>
  )
}
