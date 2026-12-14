import { createResource, For, Show } from 'solid-js'
import { api } from '../lib/api'
import { createAction, Field, Message } from './ui'
import Loading from './Loading'

/** One section out of several, with the places taken in each. Full ones cannot be picked. */
export function SectionChoice(props) {
  return (
    <fieldset class="space-y-2">
      <legend class="mb-1 text-sm font-medium">Section</legend>
      <For each={props.sections}>
        {(s) => (
          <label class="flex min-h-11 items-center justify-between gap-3 rounded-md border border-line px-3 text-sm" classList={{ 'text-muted': s.filled + (props.places ?? 1) > s.capacity }}>
            <span class="flex items-center gap-3">
              <input type="radio" name="section_id" value={s.id} required disabled={s.filled + (props.places ?? 1) > s.capacity} class="accent-[var(--color-accent)]" />
              {s.name}
            </span>
            <span class="tabular-nums">{s.filled} of {s.capacity}{s.filled >= s.capacity ? ', full' : s.filled + (props.places ?? 1) > s.capacity ? ', not enough places' : ''}</span>
          </label>
        )}
      </For>
    </fieldset>
  )
}

/** Moves `students` out of `section` to another one of the same grade level and strand. */
export default function MoveSection(props) {
  const students = props.students
  const [sections] = createResource(async () => (await api(`/enrollments/${students[0].enrollment_id}/sections`)).filter((s) => s.id !== props.section.id))
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const body = { enrollment_ids: students.map((s) => s.enrollment_id), section_id: Number(f.get('section_id')), reason: f.get('reason') }
    run(() => api('/enrollments/transfer', { method: 'POST', body })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Show when={students[0].name}>
        <ul class="panel divide-y divide-line text-sm"><For each={students}>{(s) => <li class="px-3 py-2">{s.name}</li>}</For></ul>
      </Show>
      <p class="text-sm text-muted">
        Now in {props.section.name}. Submitted grades and attendance stay with the student, and the statement of account does not change.
        Scores not submitted yet have to be entered again by the new teachers.
      </p>
      <Message tone="danger">{error() || sections.error?.message}</Message>
      <Show when={!sections.error && sections.latest} fallback={!sections.error && <Loading small />}>
        <Show when={sections.latest.length} fallback={<p class="text-sm">There is no other section for this grade level{props.section.strand ? ' and strand' : ''}. Add one under Sections and schedules.</p>}>
          <SectionChoice sections={sections.latest} places={students.length} />
          <Field label="Reason" hint="Kept in the audit log.">
            <input class="input" name="reason" required minlength="5" maxlength="300" placeholder="Requested by the parent" />
          </Field>
          <button class="btn btn-primary" disabled={busy()}>{students.length > 1 ? `Move ${students.length} students` : 'Move student'}</button>
        </Show>
      </Show>
    </form>
  )
}
