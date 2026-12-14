import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, createAction, DataTable, Drawer, Field, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { GRADING_GROUPS } from '../../lib/academics'
import { can } from '../../lib/session'

function SubjectForm(props) {
  const subject = props.subject
  const { busy, error, run } = createAction()
  const done = (ok) => ok && props.onSaved()

  function submit(e) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    const body = { ...form, grade_level_id: Number(form.grade_level_id) }
    run(() => (subject ? api(`/setup/subjects/${subject.id}`, { method: 'PUT', body }) : api('/setup/subjects', { method: 'POST', body }))).then(done)
  }

  const remove = () => confirm(`Delete ${subject.code}?`) && run(() => api(`/setup/subjects/${subject.id}`, { method: 'DELETE' })).then(done)

  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="Grade level">
        <select class="input" name="grade_level_id" required>
          <For each={props.gradeLevels.filter((g) => g.offered || g.id === subject?.grade_level_id)}>
            {(g) => <option value={g.id} selected={g.id === (subject?.grade_level_id ?? props.defaultGrade)}>{g.name}</option>}
          </For>
        </select>
      </Field>
      <Field label="Code" hint="Short and unique, for example MATH7.">
        <input class="input font-mono uppercase" name="code" value={subject?.code ?? ''} required maxlength="30" />
      </Field>
      <Field label="Name">
        <input class="input" name="name" value={subject?.name ?? ''} required minlength="2" maxlength="120" />
      </Field>
      <Field label="Grading group" hint="Sets the weights of written works, performance tasks and assessment, which are under Grading rules. Senior High groups are for Grades 11 and 12 only.">
        <select class="input" name="grading_group" required>
          <For each={Object.entries(GRADING_GROUPS)}>
            {([key, label]) => <option value={key} selected={key === (subject?.grading_group ?? 'languages')}>{label}</option>}
          </For>
        </select>
      </Field>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{subject ? 'Save changes' : 'Add subject'}</button>
        <Show when={subject}>
          <button type="button" class="btn btn-danger" disabled={busy()} onClick={remove}>Delete</button>
        </Show>
      </div>
    </form>
  )
}

export default function Subjects() {
  const [grade, setGrade] = createSignal('all')
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [subjects, { refetch }] = createResource(grade, (g) => api(`/setup/subjects${g === 'all' ? '' : `?grade_level_id=${g}`}`))
  const [editing, setEditing] = createSignal(null)
  const manage = can('setup.manage')
  const gradeName = (id) => lookups.latest?.grade_levels.find((g) => g.id === id)?.name ?? ''

  return (
    <>
      <PageHeader title="Subjects">
        <Show when={manage}>
          <button class="btn btn-primary" onClick={() => setEditing({})}><Plus size={16} /> New subject</button>
        </Show>
      </PageHeader>
      <select class="input mb-3 sm:w-64" aria-label="Filter by grade level" onChange={(e) => setGrade(e.currentTarget.value)}>
        <option value="all">All grade levels</option>
        <For each={lookups.latest?.grade_levels}>{(g) => <option value={g.id}>{g.name}</option>}</For>
      </select>
      <Async resource={subjects} refetch={refetch} empty="No subjects for this grade level yet.">
        {(rows) => (
          <DataTable
            csv="subjects"
            rows={rows()}
            onSelect={manage ? (subject) => setEditing({ subject }) : undefined}
            columns={[
              { label: 'Code', cell: (s) => <span class="font-mono">{s.code}</span> },
              { label: 'Name', cell: (s) => s.name },
              { label: 'Grade level', cell: (s) => gradeName(s.grade_level_id) },
              { label: 'Grading group', cell: (s) => <span class="text-muted">{GRADING_GROUPS[s.grading_group]}</span> },
            ]}
            mobile={(s) => (
              <>
                <span class="block font-medium">{s.name}</span>
                <span class="block text-sm text-muted"><span class="font-mono">{s.code}</span>, {gradeName(s.grade_level_id)}</span>
              </>
            )}
          />
        )}
      </Async>
      <Drawer open={!!editing()} onClose={() => setEditing(null)} title={editing()?.subject ? 'Edit subject' : 'New subject'}>
        <SubjectForm
          subject={editing().subject}
          gradeLevels={lookups.latest?.grade_levels ?? []}
          defaultGrade={grade() === 'all' ? 0 : Number(grade())}
          onSaved={() => { refetch(); setEditing(null) }}
        />
      </Drawer>
    </>
  )
}
