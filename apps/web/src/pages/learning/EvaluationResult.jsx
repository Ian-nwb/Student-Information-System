import { A, useParams } from '@solidjs/router'
import { ChevronLeft } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import { PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { score, SCORES } from '../../lib/learning'
import { can } from '../../lib/session'
import Loading from '../../components/Loading'

/** One teacher's results, for Admin, the Owner and the teacher. */
export default function EvaluationResult() {
  const params = useParams()
  const [data] = createResource(() => api(`/evaluations/${params.id}/teachers/${params.teacher}`))
  const back = can('evaluation.manage') ? `/evaluations/${params.id}` : '/my/evaluation-results'
  const order = [5, 4, 3, 2, 1]
  return (
    <div class="max-w-3xl">
      <A href={back} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> Results</A>
      <Show when={!data.error} fallback={<p class="panel p-4 text-danger" role="alert">{data.error.message}</p>}>
        <Show when={data.latest} fallback={<Loading />}>
          <PageHeader title={data.latest.summary.teacher} />
          <p class="mb-4 text-sm text-muted">{data.latest.form.title}. {data.latest.summary.responses} of {data.latest.summary.students} students answered. Average {score(data.latest.summary.average)} out of 5.</p>
          <div class="panel mb-6 overflow-x-auto">
            <table class="w-full text-sm">
              <thead class="border-b border-line text-muted">
                <tr><th class="px-4 py-2 text-left font-medium">Statement</th><For each={order}>{(n) => <th class="px-2 py-2 text-right font-medium max-sm:hidden">{SCORES[n]}</th>}</For><th class="px-4 py-2 text-right font-medium">Average</th></tr>
              </thead>
              <tbody class="divide-y divide-line">
                <For each={data.latest.questions}>
                  {(q) => <tr><td class="px-4 py-2">{q.text}</td><For each={order}>{(n) => <td class="px-2 py-2 text-right max-sm:hidden">{q.counts[n - 1]}</td>}</For><td class="px-4 py-2 text-right font-medium">{score(q.average)}</td></tr>}
                </For>
              </tbody>
            </table>
          </div>
          <h2 class="mb-2 font-semibold">Comments</h2>
          <Show when={data.latest.comments.length} fallback={<p class="panel p-4 text-muted">No comments.</p>}>
            <ul class="panel divide-y divide-line"><For each={data.latest.comments}>{(c) => <li class="px-4 py-2 whitespace-pre-line">{c}</li>}</For></ul>
          </Show>
        </Show>
      </Show>
    </div>
  )
}
