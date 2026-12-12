import { A } from '@solidjs/router'
import { createResource, Show } from 'solid-js'
import { createAction, Field, Message } from '../../components/ui'
import { api } from '../../lib/api'
import { creditsLeft, daysText } from '../../lib/hr'
import { hasRole, me } from '../../lib/session'
import { LeaveDetail } from './LeaveParts'

/** One request, with the credits it would use and the decision. */
export default function Decide(props) {
  const r = props.request
  const year = r.starts_on.slice(0, 4)
  const [employee] = createResource(() => api(`/hr/employees/${r.employee_id}/leave?year=${year}`))
  const credit = () => !employee.error && employee()?.credits.find((c) => c.key === r.leave_type)
  const blocked = r.user_id === me().id ? 'This is your own request. Someone else has to decide it.' : r.for_owner && !hasRole('owner') && 'Leave filed by HR is decided by the Owner.'
  const { busy, error, run } = createAction()
  const open = r.status === 'pending' || r.status === 'approved'

  function decide(status, form) {
    const note = form.elements.note
    note.required = status !== 'approved'
    if (!form.reportValidity()) return
    run(() => api(`/hr/leave/${r.id}/decision`, { method: 'POST', body: { status, note: note.value } })).then((ok) => ok && props.onDone())
  }

  return (
    <div class="space-y-4">
      <div>
        <p class="font-medium">{r.full_name}</p>
        <A href={`/hr/employees/${r.employee_id}/leave`} class="text-sm text-muted underline underline-offset-2">Leave credits and history</A>
      </div>
      <LeaveDetail request={r} />
      <Show when={r.status === 'pending' && credit()}>
        {(c) => (
          <Message>
            {creditsLeft(c())} of {daysText(c().days + c().carried)} of {c().name.toLowerCase()} leave left in {year}.
            <Show when={r.days > creditsLeft(c()) && r.ends_on.startsWith(year)}> If approved, {daysText(r.days - creditsLeft(c()))} will be without pay.</Show>
          </Message>
        )}
      </Show>
      <Show when={open && blocked}><Message>{blocked}</Message></Show>
      <Show when={open && !blocked}>
        <form class="space-y-3 border-t border-line pt-4" onSubmit={(e) => e.preventDefault()}>
          <Field label="Note to the employee" hint={r.status === 'pending' ? 'Needed when rejecting.' : 'Cancelling gives the credits back.'}>
            <textarea class="input" name="note" rows="2" maxlength="300" onInput={(e) => { e.currentTarget.required = false }} />
          </Field>
          <Message tone="danger">{error()}</Message>
          <Show
            when={r.status === 'pending'}
            fallback={<button type="button" class="btn btn-danger" disabled={busy()} onClick={(e) => decide('cancelled', e.currentTarget.form)}>Cancel leave</button>}
          >
            <div class="flex gap-2">
              <button type="button" class="btn btn-primary" disabled={busy()} onClick={(e) => decide('approved', e.currentTarget.form)}>Approve</button>
              <button type="button" class="btn btn-danger" disabled={busy()} onClick={(e) => decide('rejected', e.currentTarget.form)}>Reject</button>
            </div>
          </Show>
        </form>
      </Show>
    </div>
  )
}
