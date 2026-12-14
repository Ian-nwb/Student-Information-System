import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { createAction, Drawer, Field, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { creditsLeft, daysText } from '../../lib/hr'
import { Credits, LeaveDetail, Requests } from './LeaveParts'
import Loading from '../../components/Loading'

const PROOF_TYPES = 'image/jpeg,image/png,application/pdf'
function sendProof(id, file) {
  const form = new FormData()
  form.set('file', file)
  return api(`/my/leave/${id}/proof`, { method: 'POST', form })
}

function FileForm(props) {
  const { busy, error, run } = createAction()
  const [from, setFrom] = createSignal('')
  const [to, setTo] = createSignal('')
  const [kind, setKind] = createSignal('')
  const oneDay = () => from() && from() === to() && !props.credits.find((c) => c.key === kind())?.every_day
  const option = (c) => `${c.name} (${creditsLeft(c) ? `${daysText(creditsLeft(c))} left in ${props.year}` : 'without pay'})`
  function submit(e) {
    e.preventDefault()
    const { proof, ...f } = Object.fromEntries(new FormData(e.currentTarget))
    let unsent = ''
    run(async () => {
      const { id } = await api('/my/leave', { method: 'POST', body: { ...f, half: f.half || null } })
      // The leave is filed by now, so a failed upload must not look like a failed request.
      if (proof.size) await sendProof(id, proof).catch((err) => (unsent = err.message))
    }).then((ok) => ok && props.onDone(unsent && `Your leave was filed, but the file was not attached: ${unsent}. Open the request to attach it again.`))
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Kind of leave" hint="Days beyond your credits are without pay. Each year has its own credits. Ask HR if you are entitled to leave not shown with credits.">
        <select class="input" name="leave_type" required onInput={(e) => setKind(e.currentTarget.value)}>
          <option value="">Choose</option>
          <For each={props.credits}>{(c) => <option value={c.key}>{option(c)}</option>}</For>
        </select>
      </Field>
      <div class="grid grid-cols-2 gap-3">
        <Field label="First day"><input class="input" type="date" name="starts_on" required onInput={(e) => setFrom(e.currentTarget.value)} /></Field>
        <Field label="Last day"><input class="input" type="date" name="ends_on" required min={from()} onInput={(e) => setTo(e.currentTarget.value)} /></Field>
      </div>
      <Show when={oneDay()}>
        <Field label="Time of day">
          <select class="input" name="half">
            <option value="">Whole day</option>
            <option value="morning">Morning only</option>
            <option value="afternoon">Afternoon only</option>
          </select>
        </Field>
      </Show>
      <p class="text-sm text-muted">Rest days and holidays are not counted, except for maternity leave.</p>
      <Field label="Reason"><textarea class="input" name="reason" rows="3" required minlength="3" maxlength="300" /></Field>
      <Field label="Medical certificate or other proof (optional)" hint="PDF, JPG or PNG up to 10 MB. Only you and HR can open it. You can also attach it later.">
        <input class="input" type="file" name="proof" accept={PROOF_TYPES} />
      </Field>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>File leave</button>
    </form>
  )
}

function OwnRequest(props) {
  const r = props.request
  const { busy, error, run } = createAction()
  const canCancel = r.status === 'pending' || (r.status === 'approved' && r.starts_on > manila())
  const cancel = () => confirm('Cancel this leave?') && run(() => api(`/my/leave/${r.id}/cancel`, { method: 'POST' })).then((ok) => ok && props.onDone())
  const open = r.status === 'pending' || r.status === 'approved'
  function attach(e) {
    const file = e.currentTarget.files[0]
    if (file) run(() => sendProof(r.id, file)).then((ok) => ok && props.onDone())
  }
  return (
    <div class="space-y-4">
      <LeaveDetail request={r} />
      <Show when={open}>
        <Field label={r.has_proof ? 'Replace the attached file' : 'Attach a medical certificate or other proof'} hint="PDF, JPG or PNG up to 10 MB. Only you and HR can open it.">
          <input class="input" type="file" accept={PROOF_TYPES} disabled={busy()} onChange={attach} />
        </Field>
      </Show>
      <Message tone="danger">{error()}</Message>
      <Show when={canCancel} fallback={r.status === 'approved' && <p class="text-sm text-muted">This leave has started. Ask HR if it has to change.</p>}>
        <button class="btn btn-danger" disabled={busy()} onClick={cancel}>Cancel leave</button>
      </Show>
    </div>
  )
}

/** Every employee's leave credits and requests. */
export default function MyLeave() {
  const year = Number(manila().slice(0, 4))
  const [data, { refetch }] = createResource(() => api(`/my/leave?year=${year}`))
  const [drawer, setDrawer] = createSignal(null) // 'file' | a request
  const [notice, setNotice] = createSignal('')
  const done = (text) => { setNotice(text || ''); setDrawer(null); refetch() }
  // Kinds this employee has nothing to do with only add noise.
  const shown = () => data.latest.credits.filter((c) => c.days || c.used || c.pending)
  return (
    <>
      <PageHeader title="My leave">
        <Show when={data.latest?.employee}><button class="btn btn-primary" onClick={() => setDrawer('file')}><Plus size={16} /> File leave</button></Show>
      </PageHeader>
      <Show when={!data.error} fallback={<div class="panel p-4"><p class="mb-3 text-danger" role="alert">{data.error.message}</p><button class="btn" onClick={refetch}>Try again</button></div>}>
        <Show when={data.latest} fallback={<Loading />}>
          <Show when={data.latest.employee} fallback={<p class="panel p-4">HR has not added your employee record yet. You can file leave here once they do.</p>}>
            <Show when={notice()}><div class="mb-4"><Message tone="danger">{notice()}</Message></div></Show>
            <h2 class="mb-2 font-semibold">Credits for {year}</h2>
            <Show when={shown().length} fallback={<p class="panel mb-6 p-4 text-muted">No leave credits this year.</p>}><Credits credits={shown()} /></Show>
            <h2 class="mb-2 font-semibold">Requests</h2>
            <Requests rows={data.latest.requests} onSelect={setDrawer} />
          </Show>
        </Show>
      </Show>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={drawer() === 'file' ? 'File leave' : 'Leave request'}>
        <Show when={drawer() === 'file'} fallback={<OwnRequest request={drawer()} onDone={done} />}>
          <FileForm year={year} credits={data.latest.credits} onDone={done} />
        </Show>
      </Drawer>
    </>
  )
}
