import { A } from '@solidjs/router'
import { ClipboardCheck, ListChecks } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import { Async, Badge, manila, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { partName, periodOn, periodWord, SHEET_STATUSES, sheetTone } from '../../lib/academics'

/** A teacher's classes with the state of each quarter's class record, and advisory sections. */
export default function MyClasses() {
  const [data, { refetch }] = createResource(() => api('/my/classes'))
  return (
    <>
      <PageHeader title="My classes" />
      <Show when={data.latest?.school_year}>
        <p class="mb-3 text-sm text-muted">School year {data.latest.school_year}</p>
      </Show>
      <Show when={data.latest?.advisory.length}>
        <h2 class="mb-2 text-sm font-medium text-muted">Advisory</h2>
        <ul class="panel mb-6 divide-y divide-line">
          <For each={data.latest.advisory}>
            {(s) => (
              <li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
                <span>
                  <span class="block font-medium">{s.grade_level} {s.section}</span>
                  <span class="text-sm text-muted tabular-nums">{s.students} learners</span>
                </span>
                <span class="flex flex-wrap gap-2">
                  <Show when={s.grade_level_id <= 0}>
                    <A href={`/sections/${s.section_id}/checklist/${periodOn(data.latest, manila())}`} class="btn"><ListChecks size={16} /> Progress checklist</A>
                  </Show>
                  <A href={`/sections/${s.section_id}/attendance`} class="btn"><ClipboardCheck size={16} /> Attendance and report cards</A>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <h2 class="mb-2 text-sm font-medium text-muted">Class records</h2>
      <Async resource={data} refetch={refetch} rows={(d) => d.classes} empty="No classes are assigned to you this school year.">
        {(rows) => (
          <ul class="panel divide-y divide-line">
            <For each={rows()}>
              {(c) => (
                <li class="px-4 py-3">
                  <div class="mb-2 flex flex-wrap items-baseline justify-between gap-2">
                    <span>
                      <span class="font-medium">{c.subject_name}</span>
                      <span class="text-sm text-muted"> <span class="font-mono">{c.subject_code}</span>, {c.grade_level} {c.section}{c.semester ? `, ${partName(data.latest.periods, c.semester).toLowerCase()}` : ''}</span>
                    </span>
                    <span class="flex flex-wrap items-center gap-2">
                      <span class="mr-1 text-sm text-muted tabular-nums">{c.students} learners</span>
                      <A href={`/classes/${c.offering_id}/attendance`} class="btn"><ClipboardCheck size={16} /> Attendance</A>
                      <A href={`/classes/${c.offering_id}`} class="btn">Class page</A>
                    </span>
                  </div>
                  <Show when={c.grade_level_id > 0} fallback={<p class="text-sm text-muted">No class record in Nursery and Kinder.</p>}>
                    <div class="flex flex-wrap gap-2">
                      <For each={c.sheets}>
                        {([q, status]) => (
                          <A href={`/class-records/${c.offering_id}/${q}`} class="btn gap-3">
                            {periodWord(data.latest.periods)} {q} <Badge tone={sheetTone(status)}>{SHEET_STATUSES[status]}</Badge>
                          </A>
                        )}
                      </For>
                    </div>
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
