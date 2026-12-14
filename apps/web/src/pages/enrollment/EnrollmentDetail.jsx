import { A, useParams } from '@solidjs/router'
import { ChevronLeft, ExternalLink } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { GuardianFields, StudentFields } from '../../components/PersonFields'
import { Badge, createAction, Drawer, Field, formatDate, Message, PageHeader, peso, when } from '../../components/ui'
import { api } from '../../lib/api'
import { DOCUMENTS, KINDS, STATUSES, statusTone } from '../../lib/enrollment'
import { can } from '../../lib/session'

function Facts(props) {
  return (
    <section class="panel">
      <h2 class="border-b border-line px-4 py-2 text-sm font-semibold">{props.title}</h2>
      <dl class="divide-y divide-line text-sm">
        <For each={props.rows.filter(([, v]) => v)}>
          {([label, value]) => (
            <div class="grid grid-cols-[8rem_1fr] gap-3 px-4 py-2">
              <dt class="text-muted">{label}</dt>
              <dd class="break-words">{value}</dd>
            </div>
          )}
        </For>
      </dl>
    </section>
  )
}

/** One-time links to hand over when the emails could not be sent. */
function Links(props) {
  return (
    <For each={props.links}>
      {(l) => (
        <Field label={l.account}>
          <input class="input font-mono" readOnly value={l.link} onFocus={(e) => e.currentTarget.select()} />
        </Field>
      )}
    </For>
  )
}

/** One section out of several, with the places taken in each. Full ones cannot be picked. */
function SectionChoice(props) {
  return (
    <fieldset class="space-y-2">
      <legend class="mb-1 text-sm font-medium">Section</legend>
      <For each={props.sections}>
        {(s) => (
          <label class="flex min-h-11 items-center justify-between gap-3 rounded-md border border-line px-3 text-sm" classList={{ 'text-muted': s.filled >= s.capacity }}>
            <span class="flex items-center gap-3">
              <input type="radio" name="section_id" value={s.id} required disabled={s.filled >= s.capacity} class="accent-[var(--color-accent)]" />
              {s.name}
            </span>
            <span class="tabular-nums">{s.filled} of {s.capacity}{s.filled >= s.capacity ? ', full' : ''}</span>
          </label>
        )}
      </For>
    </fieldset>
  )
}

function TransferForm(props) {
  const [sections] = createResource(async () => (await api(`/enrollments/${props.application.id}/sections`)).filter((s) => s.id !== props.application.section_id))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const body = { section_id: Number(f.get('section_id')), reason: f.get('reason') }
    run(() => api(`/enrollments/${props.application.id}/transfer`, { method: 'POST', body })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="text-sm text-muted">
        Now in {props.application.section}. Submitted grades and attendance stay with the student, and the statement of account does not change.
        Scores not submitted yet have to be entered again by the new teachers.
      </p>
      <Message tone="danger">{error() || sections.error?.message}</Message>
      <Show when={!sections.error && sections.latest} fallback={<p class="text-muted" role="status">{sections.error ? '' : 'Loading sections'}</p>}>
        <Show when={sections.latest.length} fallback={<p class="text-sm">There is no other section for this grade level{props.application.strand ? ' and strand' : ''}.</p>}>
          <SectionChoice sections={sections.latest} />
          <Field label="Reason" hint="Kept in the audit log.">
            <input class="input" name="reason" required minlength="5" maxlength="300" placeholder="Requested by the parent" />
          </Field>
          <button class="btn btn-primary" disabled={busy()}>Move student</button>
        </Show>
      </Show>
    </form>
  )
}

function RegisterForm(props) {
  const [sections] = createResource(() => api(`/enrollments/${props.id}/sections`))
  const { busy, error, run } = createAction()
  const [result, setResult] = createSignal(null)
  function submit(e) {
    e.preventDefault()
    const section_id = Number(new FormData(e.currentTarget).get('section_id'))
    run(async () => setResult(await api(`/enrollments/${props.id}/register`, { method: 'POST', body: { section_id } }))).then((ok) => ok && props.onDone())
  }
  return (
    <Show
      when={!result()}
      fallback={
        <div class="space-y-3">
          <Message tone="ok">Registered. Student number {result().student_number}.</Message>
          <Show when={result().email_sent && !result().links.length}>
            <p class="text-sm">The set-password links were emailed to the parent or guardian.</p>
          </Show>
          <Show when={result().links.length}>
            <Message>Some emails could not be sent. Give these one-time links to the family. They expire in 48 hours.</Message>
            <Links links={result().links} />
          </Show>
        </div>
      }
    >
      <form class="space-y-4" onSubmit={submit}>
        <p class="text-sm text-muted">
          The slot is reserved until the enrollment period closes. The student becomes Enrolled once the downpayment is paid.
          Parent and student accounts are created now.
        </p>
        <Message tone="danger">{error()}</Message>
        <Show when={sections.latest} fallback={<p class="text-muted" role="status">Loading sections</p>}>
          <Show when={sections.latest.length} fallback={<p class="text-sm">No sections for this grade level{props.strand ? ' and strand' : ''} yet. Add one under School setup.</p>}>
            <SectionChoice sections={sections.latest} />
            <button class="btn btn-primary" disabled={busy()}>Register</button>
          </Show>
        </Show>
      </form>
    </Show>
  )
}

function WithdrawForm(props) {
  const [policy] = createResource(() => api('/billing/payment-details'))
  const { busy, error, run } = createAction()
  const [result, setResult] = createSignal(null)
  const today = new Date(Date.now() + 8 * 3600e3).toISOString().slice(0, 10)
  function submit(e) {
    e.preventDefault()
    const body = Object.fromEntries(new FormData(e.currentTarget))
    run(async () => setResult(await api(`/enrollments/${props.id}/withdraw`, { method: 'POST', body }))).then((ok) => ok && props.onDone())
  }
  return (
    <Show
      when={!result()}
      fallback={
        <div class="space-y-3 text-sm">
          <Message tone="ok">Withdrawn. The slot is released.</Message>
          <p>The school keeps {result().charge_pct}% of the amount due: <span class="font-semibold tabular-nums">{peso(result().charge_centavos)}</span>.</p>
          <p>
            {result().refundable_centavos > 0
              ? `Refund due to the family: ${peso(result().refundable_centavos)}. The Cashier records it from the statement of account.`
              : result().refundable_centavos < 0
                ? `Still owed to the school: ${peso(-result().refundable_centavos)}.`
                : 'Nothing is owed and nothing is refunded.'}
          </p>
          <Show when={can('billing.view')}><A href={`/statements/${props.id}`} class="btn">Open statement of account</A></Show>
        </div>
      }
    >
      <form class="space-y-4" onSubmit={submit}>
        <Show when={policy.latest}>
          <div class="rounded-md border border-line p-3 text-sm">
            <p class="mb-1 font-medium">Refund policy</p>
            <p class="text-muted">
              The school keeps {policy.latest.refund_charge_before_pct}% of the amount due before classes start,
              {' '}{policy.latest.refund_charge_week1_pct}% in the first week of classes, {policy.latest.refund_charge_week2_pct}% in the second week,
              and the full amount after that. Anything paid above that is refunded.
            </p>
          </div>
        </Show>
        <Message tone="danger">{error()}</Message>
        <Field label="Date of withdrawal" hint="The date the written request was received.">
          <input class="input" type="date" name="withdrawn_on" max={today} value={today} required />
        </Field>
        <Field label="Reason">
          <textarea class="input min-h-20" name="reason" required minlength="5" maxlength="300" />
        </Field>
        <button class="btn btn-danger" disabled={busy()}>Withdraw student</button>
      </form>
    </Show>
  )
}

function CorrectForm(props) {
  // Kept as it was when the form opened, so a refresh behind it does not undo typing.
  const before = props.application
  const { busy, error, run } = createAction()
  const [result, setResult] = createSignal(null)
  function submit(e) {
    e.preventDefault()
    const body = Object.fromEntries(new FormData(e.currentTarget))
    body.student_email ||= null
    run(async () => setResult(await api(`/enrollments/${before.id}/details`, { method: 'PUT', body }))).then((ok) => ok && props.onDone())
  }
  return (
    <Show
      when={!result()}
      fallback={
        <div class="space-y-3">
          <Message tone="ok">Details corrected.</Message>
          <Show when={result().emailed.length}>
            <p class="text-sm">A new link was emailed to {result().emailed.join(' and ')}.</p>
          </Show>
          <Show when={result().links.length}>
            <Message>Give these links to the family. The old ones no longer work. A set-password link expires in 48 hours, an upload link in 7 days.</Message>
            <Links links={result().links} />
          </Show>
        </div>
      }
    >
      <form class="space-y-6" onSubmit={submit}>
        <fieldset class="space-y-4">
          <legend class="mb-3 font-semibold">Student</legend>
          <StudentFields values={before} />
          <Field label="Previous school"><input class="input" name="previous_school" maxlength="120" value={before.previous_school} /></Field>
        </fieldset>
        <fieldset class="space-y-4">
          <legend class="mb-3 font-semibold">Parent or guardian</legend>
          <GuardianFields values={before} />
          <p class="text-sm text-muted">
            <Show
              when={before.student_number}
              fallback="If the email changes, any upload link sent before stops working and a new one is sent."
            >
              If the email changes, the parent account moves to the new one and needs a new password. The old email can no longer open this student's records.
            </Show>
          </p>
        </fieldset>
        <Field label="Reason" hint="Kept in the audit log with the old and new details.">
          <input class="input" name="reason" required minlength="5" maxlength="300" placeholder="As on the PSA birth certificate" />
        </Field>
        <Message tone="danger">{error()}</Message>
        <button class="btn btn-primary" disabled={busy()}>Save corrections</button>
      </form>
    </Show>
  )
}

function RejectForm(props) {
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const reason = new FormData(e.currentTarget).get('reason')
    run(() => api(`/enrollments/${props.id}/reject`, { method: 'POST', body: { reason } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Reason" hint="Emailed to the parent or guardian.">
        <textarea class="input min-h-28" name="reason" required minlength="5" maxlength="500" />
      </Field>
      <button class="btn btn-danger" disabled={busy()}>Reject application</button>
    </form>
  )
}

export default function EnrollmentDetail() {
  const params = useParams()
  const manage = can('enrollment.manage')
  const [app, { refetch }] = createResource(() => params.id, (id) => api(`/enrollments/${id}`))
  const [drawer, setDrawer] = createSignal(null)
  const { busy, error, run } = createAction()
  const a = () => app.latest
  const undecided = () => ['submitted', 'under_review'].includes(a()?.status)
  const name = () => [a().first_name, a().middle_name, a().last_name, a().suffix].filter(Boolean).join(' ')
  const act = (fn) => run(fn).then((ok) => ok && refetch())
  const docState = (d) =>
    d.completed_at ? [`Received ${when(d.completed_at)} by ${d.completed_by}`, 'ok'] : d.uploaded ? ['Uploaded, not checked'] : d.bring_onsite ? ['Family will bring it'] : ['Missing', 'danger']

  return (
    <>
      <A href="/enrollment" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
        <ChevronLeft size={16} /> Enrollment
      </A>
      <Show when={!app.error} fallback={<p class="panel p-4 text-danger" role="alert">{app.error.message}</p>}>
        <Show when={a()} fallback={<p class="text-muted" role="status">Loading</p>}>
          <PageHeader title={name()}>
            <Show when={manage}><button class="btn" onClick={() => setDrawer('correct')}>Correct details</button></Show>
            <Show when={manage && undecided()}>
              <Show when={a().status === 'submitted'}>
                <button class="btn" disabled={busy()} onClick={() => act(() => api(`/enrollments/${a().id}/review`, { method: 'POST' }))}>Start review</button>
              </Show>
              <button class="btn btn-danger" onClick={() => setDrawer('reject')}>Reject</button>
              <button class="btn btn-primary" onClick={() => setDrawer('register')}>Register</button>
            </Show>
            <Show when={can('billing.view') && ['registered', 'enrolled', 'withdrawn'].includes(a().status)}>
              <A href={`/statements/${a().id}`} class="btn">Statement of account</A>
            </Show>
            <Show when={can('grades.view') && ['enrolled', 'withdrawn'].includes(a().status) && a().section_id}>
              <A href={`/report-cards/${a().id}`} class="btn">Report card</A>
            </Show>
            <Show when={manage && ['registered', 'enrolled'].includes(a().status)}>
              <button class="btn" onClick={() => setDrawer('transfer')}>Change section</button>
              <button class="btn btn-danger" onClick={() => setDrawer('withdraw')}>Withdraw</button>
            </Show>
          </PageHeader>
          <div class="mb-4 flex flex-wrap items-center gap-2 text-sm">
            <Badge tone={statusTone(a().status)}>{STATUSES[a().status]}</Badge>
            <span class="font-mono text-muted">APP-{String(a().id).padStart(6, '0')}</span>
            <span class="text-muted">
              Submitted {when(a().submitted_at)}
              <Show when={a().decided_at}>, last action {when(a().decided_at)}{a().decided_by ? ` by ${a().decided_by}` : ''}</Show>
            </span>
          </div>
          <Message tone="danger">{error()}</Message>
          <Show when={a().rejection_reason}>
            <p class="panel mb-4 p-4 text-sm"><span class="font-medium">Reason for rejection:</span> {a().rejection_reason}</p>
          </Show>
          <Show when={a().possible_duplicates.length}>
            <div class="panel mb-4 p-4 text-sm">
              <p class="mb-2 font-medium text-warn">Possible duplicate records</p>
              <ul class="space-y-1">
                <For each={a().possible_duplicates}>
                  {(d) => <li>{d.name}, born {formatDate(d.birthdate)}{d.student_number ? `, student no. ${d.student_number}` : ''}{d.lrn ? `, LRN ${d.lrn}` : ''}</li>}
                </For>
              </ul>
              <p class="mt-2 text-muted">A returning student should re-enroll from their account instead of a new application.</p>
            </div>
          </Show>

          <div class="grid gap-4 lg:grid-cols-2">
            <div class="space-y-4">
              <Facts
                title="Application"
                rows={[
                  ['School year', a().school_year],
                  ['Grade level', `${a().grade_level}${a().strand ? ` ${a().strand}` : ''}`],
                  ['Type', KINDS[a().kind]],
                  ['Previous school', a().previous_school],
                  ['Section', a().section],
                  ['Student no.', a().student_number],
                ]}
              />
              <Facts
                title="Student"
                rows={[
                  ['LRN', a().lrn],
                  ['Sex', a().sex === 'female' ? 'Female' : 'Male'],
                  ['Birthdate', formatDate(a().birthdate)],
                  ['Address', a().address],
                  ['Email', a().student_email],
                ]}
              />
              <Facts
                title="Parent or guardian"
                rows={[
                  ['Name', `${a().guardian_name} (${a().guardian_relationship})`],
                  ['Email', a().guardian_email],
                  ['Mobile', a().guardian_phone],
                  ['Privacy consent', when(a().consent_at)],
                ]}
              />
            </div>
            <section class="panel self-start">
              <h2 class="border-b border-line px-4 py-2 text-sm font-semibold">Documents</h2>
              <Show when={a().documents.length} fallback={<p class="px-4 py-3 text-sm text-muted">No documents are asked of returning students.</p>}>
                <ul class="divide-y divide-line">
                  <For each={a().documents}>
                    {(d) => (
                      <li class="flex flex-wrap items-center justify-between gap-2 px-4 py-3 text-sm">
                        <div>
                          <p class="font-medium">{DOCUMENTS[d.kind]}</p>
                          <Badge tone={docState(d)[1]}>{docState(d)[0]}</Badge>
                        </div>
                        <div class="flex flex-wrap gap-2">
                          <Show when={d.uploaded}>
                            <a class="btn" href={`/api/enrollments/${a().id}/documents/${d.kind}/file`} target="_blank" rel="noopener">
                              <ExternalLink size={16} /> View
                            </a>
                          </Show>
                          <Show when={manage}>
                            <button
                              class="btn"
                              disabled={busy()}
                              onClick={() => act(() => api(`/enrollments/${a().id}/documents/${d.kind}`, { method: 'PUT', body: { complete: !d.completed_at } }))}
                            >
                              {d.completed_at ? 'Undo' : 'Mark received'}
                            </button>
                          </Show>
                        </div>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </section>
          </div>

          <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={{ register: 'Register into a section', reject: 'Reject application', withdraw: 'Withdraw student', correct: 'Correct details', transfer: 'Change section' }[drawer()]}>
            <Show when={drawer() === 'register'}>
              <RegisterForm id={a().id} strand={a().strand} onDone={refetch} />
            </Show>
            <Show when={drawer() === 'transfer'}>
              <TransferForm application={a()} onDone={() => { refetch(); setDrawer(null) }} />
            </Show>
            <Show when={drawer() === 'correct'}>
              <CorrectForm application={a()} onDone={refetch} />
            </Show>
            <Show when={drawer() === 'withdraw'}>
              <WithdrawForm id={a().id} onDone={refetch} />
            </Show>
            <Show when={drawer() === 'reject'}>
              <RejectForm id={a().id} onDone={() => { refetch(); setDrawer(null) }} />
            </Show>
          </Drawer>
        </Show>
      </Show>
    </>
  )
}
