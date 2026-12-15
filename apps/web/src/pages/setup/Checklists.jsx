import { A } from '@solidjs/router'
import { ChevronLeft, Plus, Trash2 } from 'lucide-solid'
import { createResource, createSignal, For, Index, Show } from 'solid-js'
import { createStore, produce } from 'solid-js/store'
import Loading from '../../components/Loading'
import { createAction, Message, PageHeader } from '../../components/ui'
import { byArea } from '../../lib/academics'
import { api } from '../../lib/api'
import { can } from '../../lib/session'

function Level(props) {
  const [areas, setAreas] = createStore(byArea(props.items).map(([name, skills]) => ({ name, skills: skills.map(({ id, skill }) => ({ id, skill })) })))
  const { busy, error, run } = createAction()
  const change = (f) => (setAreas(produce(f)), props.setSaved(false))
  const editable = can('setup.manage')
  const submit = (e) => {
    e.preventDefault()
    const items = areas.flatMap((a) => a.skills.map((s) => ({ id: s.id, area: a.name, skill: s.skill })))
    props.setSaved(false)
    run(() => api(`/setup/checklists/${props.level.id}`, { method: 'PUT', body: { items } })).then((ok) => ok && props.onSaved())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Index each={areas}>
        {(area, a) => (
          <fieldset class="panel">
            <legend class="sr-only">{area().name || 'New area'}</legend>
            <div class="border-b border-line p-3">
              <Show when={editable} fallback={<h2 class="font-semibold">{area().name}</h2>}>
                <input class="input font-semibold" aria-label="Area" placeholder="Area, for example Music and arts" required minlength="2" maxlength="80" value={area().name} onInput={(e) => change((s) => { s[a].name = e.target.value })} />
              </Show>
            </div>
            <ul class="divide-y divide-line">
              <Index each={area().skills}>
                {(skill, i) => (
                  <li class="flex items-center gap-2 px-3 py-1.5 text-sm">
                    <Show when={editable} fallback={<span class="py-1">{skill().skill}</span>}>
                      <input class="input" aria-label={`Skill ${i + 1} of ${area().name}`} required minlength="2" maxlength="200" value={skill().skill} onInput={(e) => change((s) => { s[a].skills[i].skill = e.target.value })} />
                      <button type="button" class="btn shrink-0 px-2" aria-label={`Remove ${skill().skill || 'the empty skill'}`} onClick={() => change((s) => { s[a].skills.splice(i, 1); if (!s[a].skills.length) s.splice(a, 1) })}><Trash2 size={16} /></button>
                    </Show>
                  </li>
                )}
              </Index>
            </ul>
            <Show when={editable}>
              <div class="border-t border-line p-3"><button type="button" class="btn" onClick={() => change((s) => { s[a].skills.push({ skill: '' }) })}><Plus size={16} /> Add a skill</button></div>
            </Show>
          </fieldset>
        )}
      </Index>
      <Show when={editable}>
        <button type="button" class="btn" onClick={() => change((s) => { s.push({ name: '', skills: [{ skill: '' }] }) })}><Plus size={16} /> Add an area</button>
        <Message tone="danger">{error()}</Message>
        <Message tone="ok">{props.saved && 'Saved.'}</Message>
        <div><button class="btn btn-primary" disabled={busy() || !areas.length}>Save {props.level.name}</button></div>
      </Show>
    </form>
  )
}

/** The skills Nursery and Kinder learners are rated on, for each level. */
export default function Checklists() {
  const [data, { refetch }] = createResource(async () => {
    const [levels, items] = await Promise.all([api('/setup/grade-levels'), api('/setup/checklists')])
    return { levels: levels.filter((g) => g.id <= 0), items }
  })
  const [picked, setPicked] = createSignal(null)
  const [saved, setSaved] = createSignal(false)
  const level = () => data.latest.levels.find((g) => g.id === picked()) ?? data.latest.levels.find((g) => g.offered) ?? data.latest.levels[0]
  return (
    <div class="max-w-2xl">
      <A href="/setup/grade-levels" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Grade levels</A>
      <PageHeader title="Progress checklist" />
      <p class="mb-4 text-muted">
        Advisers of Nursery and Kinder rate each learner on these skills as Beginning, Developing or Consistent. A skill you remove stays on the report cards that already rate it.
      </p>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<div class="panel"><Loading /></div>}>
          <div class="mb-4 flex flex-wrap gap-2" role="group" aria-label="Grade level">
            <For each={data.latest.levels}>
              {(g) => <button class="btn" classList={{ 'border-accent text-accent': level().id === g.id }} aria-pressed={level().id === g.id} onClick={() => { setPicked(g.id); setSaved(false) }}>{g.name}</button>}
            </For>
          </div>
          {/* Built again after a save, so new skills have their ids and are not added twice. */}
          <Show when={[level(), data.latest.items]} keyed>
            {([g, items]) => (
              <Level level={g} items={items.filter((i) => i.grade_level_id === g.id)} saved={saved()} setSaved={setSaved} onSaved={() => refetch().then(() => setSaved(true))} />
            )}
          </Show>
        </Show>
      </Show>
    </div>
  )
}
