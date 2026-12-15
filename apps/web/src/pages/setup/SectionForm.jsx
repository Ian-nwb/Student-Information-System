import { createSignal, For, Show } from 'solid-js'
import { createAction, Field, Message } from '../../components/ui'
import { api } from '../../lib/api'
import { offeredStrands } from '../../lib/enrollment'

/** Create or edit a section. School year and grade level are fixed once created. */
export default function SectionForm(props) {
  const section = props.section
  // An existing section keeps its level, even one the school no longer offers.
  const levels = section ? props.gradeLevels : props.gradeLevels.filter((g) => g.offered)
  const [grade, setGrade] = createSignal(section?.grade_level_id ?? (levels.find((g) => g.id === props.defaultGrade) ?? levels[0])?.id)
  const { busy, error, run } = createAction()
  const done = (ok) => ok && props.onSaved()

  function submit(e) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    const details = {
      name: form.name,
      strand: grade() >= 11 ? form.strand : null,
      capacity: Number(form.capacity),
      adviser_id: form.adviser_id ? Number(form.adviser_id) : null,
    }
    run(() =>
      section
        ? api(`/setup/sections/${section.id}`, { method: 'PUT', body: details })
        : api('/setup/sections', { method: 'POST', body: { ...details, school_year_id: props.schoolYearId, grade_level_id: grade() } }),
    ).then(done)
  }

  const remove = () =>
    confirm(`Delete section ${section.name}? Its subjects and schedule are deleted too.`) &&
    run(() => api(`/setup/sections/${section.id}`, { method: 'DELETE' })).then((ok) => ok && props.onDeleted())

  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Grade level">
        <select class="input" disabled={!!section} onChange={(e) => setGrade(Number(e.currentTarget.value))}>
          <For each={levels}>{(g) => <option value={g.id} selected={g.id === grade()}>{g.name}</option>}</For>
        </select>
      </Field>
      <Field label="Section name">
        <input class="input" name="name" value={section?.name ?? ''} required maxlength="60" />
      </Field>
      <Show when={grade() >= 11}>
        <Field label="Strand">
          <select class="input" name="strand" required>
            <For each={offeredStrands(section?.strand)}>{(s) => <option selected={s === section?.strand}>{s}</option>}</For>
          </select>
        </Field>
      </Show>
      <Field label="Capacity" hint="The most students this section can take.">
        <input class="input" name="capacity" type="number" inputmode="numeric" min="1" max="100" value={section?.capacity ?? 40} required />
      </Field>
      <Field label="Adviser">
        <select class="input" name="adviser_id">
          <option value="">No adviser yet</option>
          <For each={props.faculty}>{(f) => <option value={f.id} selected={f.id === section?.adviser_id}>{f.full_name}</option>}</For>
        </select>
      </Field>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{section ? 'Save changes' : 'Create section'}</button>
        <Show when={section}>
          <button type="button" class="btn btn-danger" disabled={busy()} onClick={remove}>Delete section</button>
        </Show>
      </div>
    </form>
  )
}
