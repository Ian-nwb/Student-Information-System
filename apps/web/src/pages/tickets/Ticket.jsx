import { A, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { createAction, Drawer, Field, Message, when } from '../../components/ui'
import { api } from '../../lib/api'
import { DEPARTMENTS, PRIORITIES, ticketRef } from '../../lib/tickets'
import { me } from '../../lib/session'
import { Priority, Status } from './TicketTable'
import Loading from '../../components/Loading'

function AssignForm(props) {
  const t = props.view.ticket
  const { busy, error, run } = createAction()
  // Suggests whoever has it, or the signed-in person if they are in the department.
  const suggested = t.assigned_to_id ?? props.view.staff.find((s) => s.id === me().id)?.id
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    run(() => api(`/tickets/${t.id}/assign`, { method: 'POST', body: { user_id: Number(f.get('user_id')), priority: f.get('priority') } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Assign to">
        <select class="input" name="user_id" required><option value="">{props.view.staff.length ? 'Choose' : 'No active staff in this department'}</option><For each={props.view.staff}>{(s) => <option value={s.id} selected={s.id === suggested}>{s.full_name}</option>}</For></select>
      </Field>
      <Field label="Priority"><select class="input" name="priority"><For each={Object.entries(PRIORITIES)}>{([v, l]) => <option value={v} selected={v === t.priority}>{l}</option>}</For></select></Field>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>Assign</button>
    </form>
  )
}

/** Steps open to the user from the ticket's status: [status, label, note is required]. */
function steps({ ticket: t, handles }) {
  const filed = t.filed_by_id === me().id
  const list = []
  if (handles && t.status === 'assigned') list.push(['in_progress', 'Start work'])
  if (handles && t.status === 'in_progress') list.push(['resolved', 'Mark resolved'])
  if (t.status === 'resolved') list.push(['closed', 'Close ticket'], ['in_progress', 'Not fixed', true])
  if ((handles && ['open', 'assigned', 'in_progress'].includes(t.status)) || (filed && t.status === 'open')) list.push(['closed', handles ? 'Close without work' : 'Withdraw', true])
  return list
}

export default function Ticket() {
  const params = useParams()
  const [data, { refetch }] = createResource(() => params.id, (id) => api(`/tickets/${id}`))
  const [drawer, setDrawer] = createSignal(null) // 'assign' | a step
  const { busy, error, run } = createAction()
  const v = () => data.latest
  const t = () => data.latest.ticket
  const done = () => { setDrawer(null); refetch() }
  const step = (status, note = '') => run(() => api(`/tickets/${params.id}/status`, { method: 'POST', body: { status, note } })).then((ok) => ok && done())
  function comment(e) {
    e.preventDefault()
    const form = e.currentTarget
    run(() => api(`/tickets/${params.id}/comments`, { method: 'POST', body: { body: new FormData(form).get('body') } })).then((ok) => ok && (form.reset(), refetch()))
  }
  return (
    <div class="max-w-3xl">
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={v()} fallback={<Loading />}>
          <A href={v().handles ? '/tickets' : '/my/tickets'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> {v().handles ? 'Ticket queue' : 'My tickets'}</A>
          <div class="mb-1 flex flex-wrap items-center gap-3"><h1 class="text-xl font-semibold">{t().category}, {t().location}</h1><Status status={t().status} /></div>
          <p class="mb-4 font-mono text-sm text-muted">{ticketRef(t().id)}</p>
          <div class="mb-4 flex flex-wrap gap-2 empty:hidden">
            <Show when={v().handles && !['resolved', 'closed'].includes(t().status)}><button class="btn" classList={{ 'btn-primary': t().status === 'open' }} onClick={() => setDrawer('assign')}>{t().assigned_to ? 'Reassign' : 'Assign'}</button></Show>
            <For each={steps(v())}>
              {(s, i) => <button class="btn" classList={{ 'btn-primary': i() === 0 && !s[2] }} disabled={busy()} onClick={() => (s[0] === 'closed' && !s[2]) || s[1] === 'Start work' ? step(s[0]) : setDrawer(s)}>{s[1]}</button>}
            </For>
          </div>
          <div class="mb-4 empty:hidden"><Message tone="danger">{!drawer() && error()}</Message></div>
          <section class="panel mb-6 p-4">
            <p class="max-w-prose whitespace-pre-line">{t().description}</p>
            <Show when={t().has_photo}>
              <a href={`/api/tickets/${t().id}/photo`} target="_blank" rel="noopener" class="mt-3 block w-fit"><img src={`/api/tickets/${t().id}/photo`} alt="Photo of the problem" class="max-h-72 rounded-md border border-line" /></a>
            </Show>
            <dl class="mt-4 grid grid-cols-[7rem_1fr] gap-x-3 gap-y-1 border-t border-line pt-3 text-sm">
              <For each={[['Department', DEPARTMENTS[t().department]], ['Priority', <Priority priority={t().priority} />], ['Filed by', `${t().filed_by}, ${when(t().created_at)}`], ['Assigned to', t().assigned_to ?? 'Nobody yet']]}>
                {([label, value]) => <><dt class="text-muted">{label}</dt><dd>{value}</dd></>}
              </For>
            </dl>
          </section>
          <h2 class="mb-2 font-semibold">History and comments</h2>
          <Show when={v().comments.length} fallback={<p class="panel p-4 text-muted">No comments yet.</p>}>
            <ul class="panel divide-y divide-line">
              <For each={v().comments}>
                {(c) => (
                  <li class="px-4 py-3">
                    <p class="text-sm text-muted"><span class="font-medium text-ink">{c.author}</span>, {when(c.created_at)}</p>
                    <Show when={c.event}><p class="text-sm font-medium">{c.event}</p></Show>
                    <Show when={c.body}><p class="max-w-prose whitespace-pre-line">{c.body}</p></Show>
                  </li>
                )}
              </For>
            </ul>
          </Show>
          <Show when={t().status !== 'closed'}>
            <form class="mt-4 space-y-3" onSubmit={comment}>
              <Field label="Add a comment"><textarea class="input py-2" name="body" rows="3" required maxlength="2000" /></Field>
              <button class="btn" disabled={busy()}>Post comment</button>
            </form>
          </Show>
          <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={drawer() === 'assign' ? 'Assign ticket' : drawer()?.[1] ?? ''}>
            <Show when={drawer() !== 'assign'} fallback={<AssignForm view={v()} onDone={done} />}>
              <form class="space-y-4" onSubmit={(e) => { e.preventDefault(); step(drawer()[0], new FormData(e.currentTarget).get('note')) }}>
                <Field label={drawer()[2] ? 'Why' : 'What was done (optional)'}><textarea class="input py-2" name="note" rows="4" required={drawer()[2]} maxlength="2000" /></Field>
                <Message tone="danger">{error()}</Message>
                <button class="btn btn-primary" disabled={busy()}>{drawer()[1]}</button>
              </form>
            </Show>
          </Drawer>
        </Show>
      </Show>
    </div>
  )
}
