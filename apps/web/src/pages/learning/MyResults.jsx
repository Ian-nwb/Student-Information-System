import { A } from '@solidjs/router'
import { createResource, For, Show } from 'solid-js'
import { Async, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { score } from '../../lib/learning'
import { me } from '../../lib/session'
import { dates } from './Evaluations'

/** A teacher's closed evaluations. */
export default function MyResults() {
  const [data, { refetch }] = createResource(() => api('/my/evaluation-results'))
  return (
    <>
      <PageHeader title="My evaluation results" />
      <p class="mb-4 text-sm text-muted">Students answer without their names. Results show after an evaluation closes, once at least 5 students have answered.</p>
      <Async resource={data} refetch={refetch} empty="No closed evaluations yet.">
        {(rows) => (
          <ul class="panel divide-y divide-line">
            <For each={rows()}>
              {(r) => (
                <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
                  <span><span class="font-medium">{r.form.title}</span><span class="block text-sm text-muted">{dates(r.form)}, {r.summary.responses} of {r.summary.students} students</span></span>
                  <Show when={r.enough} fallback={<span class="text-sm text-muted">Too few answers to show</span>}>
                    <span class="flex items-center gap-4"><span class="font-medium tabular-nums">{score(r.summary.average)} of 5</span><A class="btn" href={`/evaluations/${r.form.id}/teachers/${me().id}`}>Open</A></span>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        )}
      </Async>
    </>
  )
}
