import { createEffect, createSignal, For, on, Show } from 'solid-js'
import { children, refetchChildren, selectedChild } from '../lib/children'
import ReportCard from './academics/ReportCard'
import Statement from './billing/Statement'
import Loading from '../components/Loading'

/** The report card or statement of the student, or of the child a parent picked, for the year in progress. */
function MyRecord(props) {
  const years = () => (selectedChild()?.enrollments ?? []).filter(props.has)
  const [picked, setPicked] = createSignal(null)
  createEffect(on(() => selectedChild()?.id, () => setPicked(null), { defer: true }))
  const shown = () => years().find((e) => e.id === picked()) ?? years().find((e) => e.status === 'enrolled') ?? years()[0]
  return (
    <Show
      when={!children.error}
      fallback={
        <div class="panel p-4">
          <p class="mb-3 text-danger" role="alert">{children.error.message}</p>
          <button class="btn" onClick={refetchChildren}>Try again</button>
        </div>
      }
    >
      <Show when={children.latest} fallback={<Loading />}>
        <Show when={shown()} fallback={<p class="panel p-4 text-muted">{props.empty}</p>}>
          <Show when={years().length > 1}>
            <select class="input mb-3 max-w-xs print:hidden" aria-label="School year" onChange={(e) => setPicked(Number(e.currentTarget.value))}>
              <For each={years()}>{(e) => <option value={e.id} selected={e.id === shown().id}>{e.school_year}, {e.grade_level}</option>}</For>
            </select>
          </Show>
          {props.children(() => shown().id)}
        </Show>
      </Show>
    </Show>
  )
}

export const MyGrades = () => (
  <MyRecord has={(e) => ['enrolled', 'withdrawn'].includes(e.status) && e.section} empty="The report card opens once the student is enrolled.">
    {(id) => <ReportCard id={id()} />}
  </MyRecord>
)

export const MyBills = () => (
  <MyRecord has={(e) => e.balance_centavos != null} empty="The statement of account opens once the student is registered.">
    {(id) => <Statement id={id()} />}
  </MyRecord>
)
