import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Index, Show } from 'solid-js'
import { createAction, Drawer, Field, Message } from '../../components/ui'
import { api } from '../../lib/api'

const ROWS = 8

/** Adds or corrects one earlier school year, typed from the old Form 137 or report card. */
function PriorForm(props) {
  const r = props.record
  const { busy, error, run } = createAction()
  const [rows, setRows] = createSignal(
    r ? [...r.subjects.map((s) => [s.subject_name, s.final_grade ?? '']), ...Array(Math.max(0, ROWS - r.subjects.length)).fill(['', ''])] : Array(ROWS).fill(['', '']),
  )
  const number = (v) => (v === '' || v == null ? null : Number(v))
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const names = f.getAll('subject_name')
    const grades = f.getAll('final_grade')
    const subjects = names.map((n, i) => ({ subject_name: n.trim(), final_grade: number(grades[i]) })).filter((s) => s.subject_name)
    const body = {
      school_name: f.get('school_name'), deped_school_id: f.get('deped_school_id'), school_year: f.get('school_year'),
      grade_level_id: Number(f.get('grade_level_id')), general_average: number(f.get('general_average')), remarks: f.get('remarks'), subjects,
    }
    run(() => (r ? api(`/prior-records/${r.id}`, { method: 'PUT', body }) : api(`/students/${props.student}/prior-records`, { method: 'POST', body }))).then((ok) => ok && props.onDone())
  }
  const remove = () => confirm(`Delete ${r.school_year}, ${r.grade_level}?`) && run(() => api(`/prior-records/${r.id}`, { method: 'DELETE' })).then((ok) => ok && props.onDone())
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Field label="School"><input class="input" name="school_name" required minlength="2" maxlength="150" value={r?.school_name ?? props.previousSchool ?? ''} /></Field>
      <div class="grid grid-cols-2 gap-3">
        <Field label="School year" hint="Such as 2024-2025."><input class="input" name="school_year" required minlength="4" maxlength="20" value={r?.school_year ?? ''} /></Field>
        <Field label="DepEd School ID" hint="Optional."><input class="input" name="deped_school_id" maxlength="20" value={r?.deped_school_id ?? ''} /></Field>
      </div>
      <Field label="Grade level">
        <select class="input" name="grade_level_id">
          <For each={props.grades}>{(g) => <option value={g.id} selected={g.id === r?.grade_level_id}>{g.name}</option>}</For>
        </select>
      </Field>
      <fieldset>
        <legend class="mb-1 text-sm font-medium">Final grades</legend>
        <p class="mb-2 text-sm text-muted">One subject per row, as on the old record. Leave extra rows blank.</p>
        <div class="space-y-2">
          <Index each={rows()}>
            {(row, i) => (
              <div class="grid grid-cols-[1fr_5.5rem] gap-2">
                <input class="input" name="subject_name" maxlength="120" aria-label={`Subject ${i + 1}`} value={row()[0]} />
                <input class="input tabular-nums" name="final_grade" type="number" min="60" max="100" step="0.01" aria-label={`Final grade ${i + 1}`} value={row()[1]} />
              </div>
            )}
          </Index>
        </div>
        <button type="button" class="btn mt-2" onClick={() => setRows([...rows(), ['', '']])}><Plus size={16} /> Add a row</button>
      </fieldset>
      <div class="grid grid-cols-2 gap-3">
        <Field label="General average"><input class="input tabular-nums" name="general_average" type="number" min="60" max="100" step="0.01" value={r?.general_average ?? ''} /></Field>
        <Field label="Remarks" hint="Such as Promoted."><input class="input" name="remarks" maxlength="100" value={r?.remarks ?? ''} /></Field>
      </div>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{r ? 'Save' : 'Add school year'}</button>
        <Show when={r}><button type="button" class="btn btn-danger" disabled={busy()} onClick={remove}>Delete</button></Show>
      </div>
    </form>
  )
}

/** Registrar: the school years before this system, which Form 137 prints first. */
export default function PriorRecords(props) {
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [drawer, setDrawer] = createSignal(null) // 'new' | a record
  const done = () => { setDrawer(null); props.onChange() }
  return (
    <section class="panel mb-4">
      <div class="flex flex-wrap items-center justify-between gap-3 border-b border-line px-4 py-3">
        <div>
          <h2 class="font-semibold">Earlier school years</h2>
          <p class="text-sm text-muted">From before this system, typed from the old Form 137 or report cards. They print before the years kept here.</p>
        </div>
        <button class="btn" onClick={() => setDrawer('new')}><Plus size={16} /> Add a school year</button>
      </div>
      <Show when={props.records.length} fallback={<p class="px-4 py-3 text-sm text-muted">None yet.</p>}>
        <ul class="divide-y divide-line text-sm">
          <For each={props.records}>
            {(p) => (
              <li>
                <button class="flex w-full items-center justify-between gap-3 px-4 py-2 text-left hover:bg-ink/5" onClick={() => setDrawer(p)}>
                  <span>{p.school_year}, {p.grade_level}<span class="block text-muted">{p.school_name}, {p.subjects.length} subjects</span></span>
                  <span class="tabular-nums">{p.general_average ?? ''}</span>
                </button>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={drawer() === 'new' ? 'Add an earlier school year' : 'Earlier school year'}>
        <Show when={drawer() && lookups.latest} keyed>
          <PriorForm record={drawer() === 'new' ? null : drawer()} student={props.student} previousSchool={props.previousSchool} grades={lookups.latest.grade_levels} onDone={done} />
        </Show>
      </Drawer>
    </section>
  )
}
