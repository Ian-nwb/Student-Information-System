import { A, useNavigate, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, Show } from 'solid-js'
import { createAction, DataTable, Drawer, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { score } from '../../lib/learning'
import { dates, state } from './Evaluations'
import FormEditor from './FormEditor'
import Loading from '../../components/Loading'

/** Admin: one evaluation with the average of each teacher. */
export default function Evaluation() {
  const params = useParams()
  const navigate = useNavigate()
  const [data, { refetch }] = createResource(() => params.id, (id) => api(`/evaluations/${id}`))
  const [editing, setEditing] = createSignal(false)
  const { busy, error, run } = createAction()
  const f = () => data.latest.form
  const remove = () => confirm(`Delete ${f().title}?`) && run(() => api(`/evaluations/${params.id}`, { method: 'DELETE' })).then((ok) => ok && navigate('/evaluations'))
  return (
    <>
      <A href="/evaluations" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Faculty evaluation</A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<Loading />}>
          <PageHeader title={f().title}>
            <Show when={!f().responses}><button class="btn btn-danger" disabled={busy()} onClick={remove}>Delete</button></Show>
            <button class="btn" onClick={() => setEditing(true)}>Edit</button>
          </PageHeader>
          <p class="mb-4 flex flex-wrap items-center gap-2 text-sm text-muted">{state(f())} {dates(f())}. {f().responses} answers. Teachers see their own results after it closes, once at least 5 students have answered.</p>
          <div class="mb-3 empty:hidden"><Message tone="danger">{error()}</Message></div>
          <Show when={data.latest.results.length} fallback={<p class="panel p-4 text-muted">No teachers have enrolled students in the covered subjects.</p>}>
            <DataTable
              csv="evaluation-results"
              rows={data.latest.results}
              onSelect={(r) => navigate(`/evaluations/${params.id}/teachers/${r.teacher_id}`)}
              selectLabel="Open"
              columns={[
                { label: 'Teacher', cell: (r) => <span class="font-medium">{r.teacher}</span> },
                { label: 'Answered', cell: (r) => `${r.responses} of ${r.students} students` },
                { label: 'Average, out of 5', cell: (r) => score(r.average) },
              ]}
              mobile={(r) => <span class="flex justify-between gap-3"><span><span class="font-medium">{r.teacher}</span><span class="block text-sm text-muted">{r.responses} of {r.students} students</span></span><span class="tabular-nums">{score(r.average)}</span></span>}
            />
          </Show>
          <Drawer open={editing()} onClose={() => setEditing(false)} title="Edit evaluation">
            <FormEditor form={f()} questions={data.latest.questions.map((q) => q.text)} onDone={() => { setEditing(false); refetch() }} />
          </Drawer>
        </Show>
      </Show>
    </>
  )
}
