import { A } from '@solidjs/router'
import { createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, Field, Message, peso } from '../components/ui'
import { api } from '../lib/api'
import { children, refetchChildren, selectedChild } from '../lib/children'
import { PrivacyLink } from '../components/PrivacyText'
import { STATUSES, offeredStrands, statusTone } from '../lib/enrollment'

function Reenroll(props) {
  const next = props.student.can_enroll
  const { busy, error, run } = createAction()
  const [done, setDone] = createSignal('')
  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    run(async () => setDone((await api(`/my/students/${props.student.id}/enroll`, { method: 'POST', body: { strand: f.strand ?? null, consent: f.consent === 'on' } })).reference))
      .then((ok) => ok && props.onDone())
  }
  return (
    <Show when={!done()} fallback={<Message tone="ok">Application {done()} sent to the Registrar.</Message>}>
      <form class="space-y-3 border-t border-line px-4 py-3" onSubmit={submit}>
        <p class="text-sm">Enrollment for {next.school_year} is open. Apply for {next.grade_level}.</p>
        <Message tone="danger">{error()}</Message>
        <Show when={next.needs_strand}>
          <Field label="Strand">
            <select class="input" name="strand" required>
              <option value="">Choose</option>
              <For each={offeredStrands()}>{(s) => <option>{s}</option>}</For>
            </select>
          </Field>
        </Show>
        <label class="flex gap-3 text-sm">
          <input type="checkbox" name="consent" required class="mt-1 size-4 shrink-0 accent-[var(--color-accent)]" />
          <span>The student's information on file is still correct, and I agree to its use for enrollment under the Data Privacy Act of 2012. <PrivacyLink /></span>
        </label>
        <button class="btn btn-primary w-full sm:w-auto" disabled={busy()}>Apply for {next.grade_level}</button>
      </form>
    </Show>
  )
}

/** Enrollment status for a student, or for each child of a parent. */
export default function MyStudents() {
  // Parents with several children see the one picked in the switcher.
  return (
    <Async resource={children} refetch={refetchChildren} rows={() => (selectedChild() ? [selectedChild()] : [])} empty="No student records are linked to this account yet.">
      {(rows) => (
        <div class="space-y-4">
          <For each={rows()}>
            {(s) => (
              <section class="panel overflow-hidden">
                <header class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 bg-accent px-4 py-3 text-surface">
                  <h2 class="text-lg leading-snug font-semibold">{s.name}</h2>
                  <Show when={s.student_number}><span class="font-mono text-sm tabular-nums">{s.student_number}</span></Show>
                </header>
                <ul class="divide-y divide-line text-sm">
                  <For each={s.enrollments}>
                    {(e) => (
                      <li class="px-4 py-3">
                        <div class="flex items-start justify-between gap-3">
                          <span>
                            <span class="block font-medium">{e.school_year}</span>
                            <span class="text-muted">{e.grade_level}{e.strand ? ` ${e.strand}` : ''}{e.section ? `, ${e.section}` : ''}</span>
                          </span>
                          <Badge tone={statusTone(e.status)}>{STATUSES[e.status]}</Badge>
                        </div>
                        <Show when={['enrolled', 'withdrawn'].includes(e.status) && e.section}>
                          <A href={`/report-cards/${e.id}`} class="btn mt-2">Report card</A>
                        </Show>
                        <Show when={e.status === 'registered'}>
                          <p class="mt-2 text-muted">The slot is reserved. Pay the downpayment before the enrollment period closes to complete enrollment.</p>
                        </Show>
                        <Show when={e.balance_centavos != null}>
                          <div class="mt-2 flex flex-wrap items-center justify-between gap-2">
                            <span>
                              {e.balance_centavos < 0 ? 'Refund due' : 'Balance'} <span class="font-medium tabular-nums">{peso(Math.abs(e.balance_centavos))}</span>
                              <Show when={e.past_due_centavos > 0}>
                                <span class="text-danger">, {peso(e.past_due_centavos)} past due</span>
                              </Show>
                            </span>
                            <A href={`/statements/${e.id}`} class="btn">{e.balance_centavos > 0 ? 'View and pay' : 'View statement'}</A>
                          </div>
                        </Show>
                        <Show when={e.rejection_reason}>
                          <p class="mt-2 text-muted">Reason: {e.rejection_reason}</p>
                        </Show>
                      </li>
                    )}
                  </For>
                </ul>
                <Show when={s.can_enroll}>
                  <Reenroll student={s} onDone={refetchChildren} />
                </Show>
              </section>
            )}
          </For>
        </div>
      )}
    </Async>
  )
}
