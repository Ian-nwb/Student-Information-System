import { createResource, Show } from 'solid-js'
import { Async, PageHeader, Timetable } from '../components/ui'
import { partName } from '../lib/academics'
import { api } from '../lib/api'
import { school } from '../lib/session'

export default function MySchedule() {
  const [data, { refetch }] = createResource(() => api('/my/schedule'))
  return (
    <>
      <PageHeader title="My teaching schedule" />
      <Show when={data.latest?.school_year}>
        <p class="mb-3 text-sm text-muted">School year {data.latest.school_year}</p>
      </Show>
      <Async resource={data} refetch={refetch} rows={(d) => d.rows} empty="No classes are assigned to you yet.">
        {(rows) => (
          <Timetable rows={rows()}>
            {(r) => (
              <>
                <span class="block font-medium">{r.subject}</span>
                <span class="block text-muted">
                  {r.grade_level} {r.section}{r.room ? `, ${r.room}` : ''}{r.semester ? `, ${partName(school().periods, r.semester).toLowerCase()}` : ''}
                </span>
              </>
            )}
          </Timetable>
        )}
      </Async>
    </>
  )
}
