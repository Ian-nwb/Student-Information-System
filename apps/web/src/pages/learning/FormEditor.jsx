import { createResource, For, Show } from 'solid-js'
import { createAction, Field, manila, Message } from '../../components/ui'
import { partList, partName } from '../../lib/academics'
import { api } from '../../lib/api'
import { school } from '../../lib/session'
import Loading from '../../components/Loading'

const STARTER = ['Explains lessons clearly', 'Comes to class prepared and on time', 'Treats learners with respect', 'Returns work with useful comments', 'Encourages questions and participation']

/** Creates an evaluation, starting from the statements of the previous one, or changes `form`. */
export default function FormEditor(props) {
  const f = props.form
  const { busy, error, run } = createAction()
  const [statements] = createResource(async () => {
    if (props.questions) return props.questions
    return props.previous ? (await api(`/evaluations/${props.previous.id}`)).questions.map((q) => q.text) : STARTER
  })
  const locked = () => f?.responses > 0
  function submit(e) {
    e.preventDefault()
    const { semester, questions, ...rest } = Object.fromEntries(new FormData(e.currentTarget))
    const body = { ...rest, semester: semester ? Number(semester) : null, questions: locked() ? props.questions : questions.split('\n').map((q) => q.trim()).filter(Boolean) }
    run(() => api(f ? `/evaluations/${f.id}` : '/evaluations', { method: f ? 'PUT' : 'POST', body })).then((ok) => ok && props.onDone())
  }
  return (
    <Show when={!statements.error} fallback={<p class="text-danger" role="alert">{statements.error.message}</p>}>
      <Show when={statements()} fallback={<Loading />}>
        <form class="space-y-4" onSubmit={submit}>
          <Field label="Title"><input class="input" name="title" required minlength="3" maxlength="120" placeholder="Second quarter faculty evaluation" value={f?.title ?? ''} /></Field>
          <Field label="Subjects covered" hint="Leaves out Senior High teachers of the other parts of the year.">
            <select class="input" name="semester">
              <option value="" selected={!f?.semester}>Whole year</option>
              <For each={partList(school().periods)}>{(n) => <option value={n} selected={f?.semester === n}>{partName(school().periods, n)}</option>}</For>
            </select>
          </Field>
          <div class="grid grid-cols-2 gap-3">
            <Field label="Opens"><input class="input" type="date" name="opens_on" required value={f?.opens_on ?? manila()} /></Field>
            <Field label="Closes"><input class="input" type="date" name="closes_on" required value={f?.closes_on ?? ''} /></Field>
          </div>
          <Field label="Statements to rate, one per line" hint={locked() ? 'Students have answered, so the statements can no longer change.' : 'Students rate each from 1 (Poor) to 5 (Excellent) and can add a comment.'}>
            <textarea class="input py-2 disabled:text-muted" name="questions" rows="9" required disabled={locked()} value={statements().join('\n')} />
          </Field>
          <Message tone="danger">{error()}</Message>
          <button class="btn btn-primary" disabled={busy()}>{f ? 'Save' : 'Create evaluation'}</button>
        </form>
      </Show>
    </Show>
  )
}
