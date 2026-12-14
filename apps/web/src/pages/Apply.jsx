import { A, useNavigate } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { GuardianFields, StudentFields } from '../components/PersonFields'
import School from '../components/School'
import { createAction, Field, formatDate, Message } from '../components/ui'
import { api } from '../lib/api'
import { DOCUMENTS, STRANDS } from '../lib/enrollment'
import { school } from '../lib/session'

function Section(props) {
  return (
    <fieldset class="panel space-y-4 p-4">
      <legend class="sr-only">{props.title}</legend>
      <h2 class="font-semibold" aria-hidden="true">{props.title}</h2>
      {props.children}
    </fieldset>
  )
}

/** Public enrollment application for new students and transferees. */
export default function Apply() {
  const navigate = useNavigate()
  const [status] = createResource(() => api('/public/enrollment'))
  const [grade, setGrade] = createSignal(null)
  const [kind, setKind] = createSignal('new')
  const [done, setDone] = createSignal(null)
  const { busy, error, run } = createAction()
  const shs = () => grade() >= 11

  function submit(e) {
    e.preventDefault()
    const f = Object.fromEntries(new FormData(e.currentTarget))
    const body = {
      ...f,
      grade_level_id: Number(f.grade_level_id),
      strand: shs() ? f.strand : null,
      student_email: f.student_email || null,
      previous_school: f.previous_school ?? '',
      consent: f.consent === 'on',
    }
    run(async () => {
      const result = await api('/public/applications', { method: 'POST', body })
      if (result.upload_token) navigate(`/apply/documents#${result.upload_token}`, { state: { reference: result.reference } })
      else setDone(result)
    })
  }

  return (
    <main class="mx-auto max-w-2xl p-4">
      <A href="/" class="mb-3 inline-flex min-h-11 items-center gap-1 text-sm text-muted"><ChevronLeft size={16} /> Back</A>
      <div class="mb-4"><School /></div>
      <h1 class="mb-1 text-xl font-semibold">Enrollment application</h1>
      <Show when={status.latest} fallback={<p class="text-muted" role="status">{status.error ? status.error.message : 'Loading'}</p>}>
        <Show
          when={status.latest.open}
          fallback={<p class="panel p-4">Enrollment is closed right now. Contact the school for the next enrollment period.</p>}
        >
          <p class="mb-4 text-sm text-muted">
            School year {status.latest.period.name}. Applications close on {formatDate(status.latest.period.enrollment_closes_on)}.
            Returning students apply from their parent or student account instead.
          </p>
          <Show
            when={!done()}
            fallback={
              <div class="panel space-y-3 p-4">
                <p class="font-medium">Application received. Reference number <span class="font-mono">{done().reference}</span>.</p>
                <p class="text-sm">Bring these documents to the Registrar's office. A confirmation was sent to the email you gave.</p>
                <ul class="list-inside list-disc text-sm">
                  <For each={Object.values(DOCUMENTS)}>{(d) => <li>{d}</li>}</For>
                </ul>
              </div>
            }
          >
            <form class="space-y-4" onSubmit={submit}>
              <Section title="Student">
                <StudentFields />
              </Section>

              <Section title="Grade level">
                <div class="grid gap-4 sm:grid-cols-2">
                  <Field label="Applying for">
                    <select class="input" name="grade_level_id" required onChange={(e) => setGrade(Number(e.currentTarget.value))}>
                      <option value="">Choose</option>
                      <For each={status.latest.grade_levels}>{(g) => <option value={g.id}>{g.name}</option>}</For>
                    </select>
                  </Field>
                  <Show when={shs()}>
                    <Field label="Strand">
                      <select class="input" name="strand" required>
                        <option value="">Choose</option>
                        <For each={STRANDS}>{(s) => <option>{s}</option>}</For>
                      </select>
                    </Field>
                  </Show>
                  <Field label="Type of applicant">
                    <select class="input" name="kind" onChange={(e) => setKind(e.currentTarget.value)}>
                      <option value="new">New student</option>
                      <option value="transferee">Transferee from another school</option>
                    </select>
                  </Field>
                  <Show when={kind() === 'transferee'}>
                    <Field label="Previous school"><input class="input" name="previous_school" required maxlength="120" /></Field>
                  </Show>
                </div>
              </Section>

              <Section title="Parent or guardian">
                <p class="text-sm text-muted">A parent account is created for this email once the student is registered.</p>
                <GuardianFields />
              </Section>

              <label class="panel flex gap-3 p-4 text-sm">
                <input type="checkbox" name="consent" required class="mt-1 size-4 shrink-0 accent-[var(--color-accent)]" />
                <span>
                  I am the parent or guardian of this student. I agree that {school().name || 'the school'} collects and keeps the
                  information in this form for enrollment and school records, in line with the Data Privacy Act of 2012.
                </span>
              </label>

              <Message tone="danger">{error()}</Message>
              <button class="btn btn-primary w-full sm:w-auto" disabled={busy()}>{busy() ? 'Submitting' : 'Submit application'}</button>
            </form>
          </Show>
        </Show>
      </Show>
    </main>
  )
}
