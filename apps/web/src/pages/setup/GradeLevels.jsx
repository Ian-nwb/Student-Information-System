import { A } from '@solidjs/router'
import { createResource, createSignal, For, Show } from 'solid-js'
import Loading from '../../components/Loading'
import { createAction, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { levelRange, STRANDS } from '../../lib/enrollment'
import { can, loadSchool, school } from '../../lib/session'

const STAGES = [['kinder', 'Preschool'], ['elementary', 'Elementary'], ['junior_high', 'Junior High School'], ['senior_high', 'Senior High School']]
const count = (n, one) => `${n} ${n === 1 ? one : `${one}s`}`

/** Which grade levels the school has. The rest do not show on forms. */
export default function GradeLevels() {
  const [levels, { refetch }] = createResource(() => api('/setup/grade-levels'))
  return (
    <div class="max-w-2xl">
      <PageHeader title="Grade levels" />
      <p class="mb-4 text-muted">
        Tick the levels the school offers. The others do not show on the application form, in re-enrollment and in new sections. Records
        already in a level stay when it is turned off.
      </p>
      <Show when={!levels.error} fallback={<p class="panel p-4 text-danger" role="alert">{levels.error.message}</p>}>
        <Show when={levels.latest} fallback={<div class="panel"><Loading /></div>}>
          <Levels levels={levels.latest} onSaved={refetch} />
        </Show>
      </Show>
    </div>
  )
}

function Levels(props) {
  const manage = can('setup.manage')
  const [on, setOn] = createSignal(new Set(props.levels.filter((g) => g.offered).map((g) => g.id)))
  const [strands, setStrands] = createSignal(school().strands)
  const senior = () => props.levels.some((g) => g.stage === 'senior_high' && on().has(g.id))
  const [saved, setSaved] = createSignal(false)
  const { busy, error, run } = createAction()
  const set = (ids, value) => {
    const next = new Set(on())
    for (const id of ids) value ? next.add(id) : next.delete(id)
    setOn(next)
    setSaved(false)
  }
  const leaving = () => props.levels.filter((g) => !on().has(g.id) && g.students)

  function save(e) {
    e.preventDefault()
    run(async () => {
      await api('/setup/grade-levels', { method: 'PUT', body: { offered: [...on()], strands: strands() } })
      await loadSchool()
    }).then((ok) => {
      if (!ok) return
      setSaved(true)
      props.onSaved()
    })
  }

  return (
    <form onSubmit={save} class="space-y-4">
      <For each={STAGES}>
        {([stage, label]) => {
          const inStage = () => props.levels.filter((g) => g.stage === stage)
          const ticked = () => inStage().filter((g) => on().has(g.id)).length
          return (
            <fieldset class="panel" disabled={!manage}>
              <legend class="sr-only">{label}</legend>
              <label class="flex min-h-11 items-center gap-3 border-b border-line px-4 py-2 font-semibold">
                <input
                  type="checkbox" class="size-4 shrink-0 accent-[var(--color-accent)]"
                  checked={ticked() === inStage().length} prop:indeterminate={ticked() > 0 && ticked() < inStage().length}
                  onChange={(e) => set(inStage().map((g) => g.id), e.currentTarget.checked)}
                />
                {label}
              </label>
              <div class="divide-y divide-line">
                <For each={inStage()}>
                  {(g) => (
                    <label class="flex min-h-11 items-center gap-3 px-4 py-2 pl-8 text-sm">
                      <input type="checkbox" class="size-4 shrink-0 accent-[var(--color-accent)]" checked={on().has(g.id)} onChange={(e) => set([g.id], e.currentTarget.checked)} />
                      <span class="flex-1">{g.name}</span>
                      <span class="text-muted tabular-nums">{g.sections || g.students ? `${count(g.sections, 'section')}, ${count(g.students, 'student')}` : 'No sections this year'}</span>
                    </label>
                  )}
                </For>
              </div>
              <Show when={stage === 'kinder' && ticked()}>
                <div class="border-t border-line px-4 py-3 pl-8 text-sm">
                  <A href="/setup/checklists" class="underline underline-offset-2">Skills on the progress checklist</A>
                </div>
              </Show>
              <Show when={stage === 'senior_high' && senior()}>
                <div class="border-t border-line px-4 py-3 pl-8 text-sm">
                  <p class="mb-1 font-medium">Strands offered</p>
                  <div class="flex flex-wrap gap-x-6">
                    <For each={STRANDS}>
                      {(s) => (
                        <label class="flex min-h-11 items-center gap-2 md:min-h-9">
                          <input
                            type="checkbox" class="size-4 shrink-0 accent-[var(--color-accent)]" checked={strands().includes(s)}
                            onChange={(e) => { setStrands(e.currentTarget.checked ? [...strands(), s] : strands().filter((x) => x !== s)); setSaved(false) }}
                          />
                          {s}
                        </label>
                      )}
                    </For>
                  </div>
                </div>
              </Show>
            </fieldset>
          )
        }}
      </For>
      <Show when={manage}>
        <Show when={leaving().length}>
          <p class="text-sm text-warn" role="status">
            {levelRange(leaving())} {leaving().length === 1 ? 'has' : 'have'} students this school year. They finish the year as usual, but nobody new can apply.
          </p>
        </Show>
        <Message tone="danger">{error()}</Message>
        <Message tone="ok">{saved() && 'Saved.'}</Message>
        <button class="btn btn-primary" disabled={busy() || !on().size || !strands().length}>Save</button>
      </Show>
    </form>
  )
}
