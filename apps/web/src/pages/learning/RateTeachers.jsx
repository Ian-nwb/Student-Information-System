import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, Badge, createAction, Drawer, Field, formatDate, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { SCORES } from '../../lib/learning'

function RateForm(props) {
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const answers = props.form.questions.map((q) => ({ question_id: q.id, score: Number(f.get(`q${q.id}`)) }))
    run(() => api(`/my/evaluations/${props.form.id}/${props.teacher.teacher_id}`, { method: 'POST', body: { answers, comment: f.get('comment') } })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-5" onSubmit={submit}>
      <p class="text-sm text-muted">Your name is not saved with your answers. You can answer once, and cannot change it after.</p>
      <For each={props.form.questions}>
        {(q) => (
          <fieldset class="min-w-0">
            <legend class="mb-1 text-sm font-medium">{q.text}</legend>
            <div class="grid grid-cols-5 gap-1">
              <For each={[1, 2, 3, 4, 5]}>
                {(n) => (
                  <label class="flex min-h-14 flex-col items-center justify-center rounded-md border border-line px-0.5 text-center text-xs has-checked:border-accent has-checked:bg-accent has-checked:text-surface has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent">
                    <input class="sr-only" type="radio" name={`q${q.id}`} value={n} required />
                    <span class="text-base font-semibold">{n}</span>{SCORES[n]}
                  </label>
                )}
              </For>
            </div>
          </fieldset>
        )}
      </For>
      <Field label="Comment (optional)" hint="Your teacher can read this. Leave out anything that tells who you are."><textarea class="input py-2" name="comment" rows="3" maxlength="1000" /></Field>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>Send answers</button>
    </form>
  )
}

/** A student's teachers in each open evaluation. */
export default function RateTeachers() {
  const [forms, { refetch }] = createResource(() => api('/my/evaluations'))
  const [picked, setPicked] = createSignal(null)
  return (
    <>
      <PageHeader title="Rate your teachers" />
      <Async resource={forms} refetch={refetch} empty="No evaluation is open right now. You are notified when one opens.">
        {(rows) => (
          <For each={rows()}>
            {(form) => (
              <section class="mb-6">
                <h2 class="font-medium">{form.title}</h2>
                <p class="mb-2 text-sm text-muted">Open until {formatDate(form.closes_on)}. {form.teachers.filter((t) => t.done).length} of {form.teachers.length} done.</p>
                <ul class="panel divide-y divide-line">
                  <For each={form.teachers}>
                    {(t) => (
                      <li class="flex items-center justify-between gap-3 px-4 py-2">
                        <span><span class="font-medium">{t.teacher}</span><span class="block text-sm text-muted">{t.subjects}</span></span>
                        <Show when={!t.done} fallback={<Badge tone="ok">Done</Badge>}><button class="btn" onClick={() => setPicked({ form, teacher: t })}>Rate</button></Show>
                      </li>
                    )}
                  </For>
                </ul>
              </section>
            )}
          </For>
        )}
      </Async>
      <Drawer open={!!picked()} onClose={() => setPicked(null)} title={picked()?.teacher.teacher ?? ''}>
        <RateForm form={picked().form} teacher={picked().teacher} onDone={() => { setPicked(null); refetch() }} />
      </Drawer>
    </>
  )
}
