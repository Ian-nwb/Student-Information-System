import { useNavigate } from '@solidjs/router'
import { createResource, createSignal } from 'solid-js'
import { Async, DataTable, PageHeader, when } from '../../components/ui'
import { partName } from '../../lib/academics'
import { api } from '../../lib/api'
import { school } from '../../lib/session'

/** The classes a student or teacher is in, or every class for Admin. */
export default function Classes() {
  const navigate = useNavigate()
  const [classes, { refetch }] = createResource(() => api('/lms/classes'))
  const [q, setQ] = createSignal('')
  const name = (c) => `${c.subject_name}${c.semester ? `, ${partName(school().periods, c.semester).toLowerCase()}` : ''}`
  const section = (c) => `${c.grade_level} ${c.section}`
  const match = (rows) => rows.filter((c) => `${c.subject_code} ${c.subject_name} ${section(c)} ${c.teacher ?? ''}`.toLowerCase().includes(q().trim().toLowerCase()))
  return (
    <>
      <PageHeader title="Classes" />
      <input class="input mb-3 max-w-sm" type="search" placeholder="Subject, section or teacher" aria-label="Search classes" onInput={(e) => setQ(e.currentTarget.value)} />
      <Async resource={classes} refetch={refetch} rows={match} empty={q() ? 'No classes match.' : 'No classes this school year.'}>
        {(rows) => (
          <DataTable
            csv="classes"
            rows={rows()}
            onSelect={(c) => navigate(`/classes/${c.offering_id}`)}
            selectLabel="Open"
            columns={[
              { label: 'Subject', cell: (c) => <span class="font-medium">{name(c)}</span> },
              { label: 'Section', cell: section },
              { label: 'Teacher', cell: (c) => c.teacher ?? 'Not assigned' },
              { label: 'Posts', cell: (c) => c.posts },
              { label: 'Last post', cell: (c) => (c.last_post_at ? when(c.last_post_at) : '') },
            ]}
            mobile={(c) => (
              <>
                <span class="block font-medium">{name(c)}</span>
                <span class="block text-sm text-muted">{section(c)}, {c.teacher ?? 'no teacher yet'}</span>
                <span class="block text-sm text-muted">{c.last_post_at ? `Last post ${when(c.last_post_at)}` : 'No posts yet'}</span>
              </>
            )}
          />
        )}
      </Async>
    </>
  )
}
