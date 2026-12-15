import { A, useNavigate } from '@solidjs/router'
import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Async, DataTable, Drawer, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { can } from '../../lib/session'
import { pickYear, yearIn } from '../../lib/year'
import SectionForm from './SectionForm'

export default function Sections() {
  const navigate = useNavigate()
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [filter, setFilter] = createSignal({ grade: '' })
  const year = () => yearIn(lookups.latest?.school_years)?.id
  const [sections, { refetch }] = createResource(
    () => year() && { ...filter(), year: year() },
    (f) => api(`/setup/sections?school_year_id=${f.year}${f.grade === '' ? '' : `&grade_level_id=${f.grade}`}`),
  )
  const [creating, setCreating] = createSignal(false)
  const manage = can('setup.manage')
  const label = (s) => `${s.grade_level} ${s.name}${s.strand ? ` (${s.strand})` : ''}`

  return (
    <>
      <PageHeader title="Sections and schedules">
        <Show when={manage && year()}>
          <button class="btn btn-primary" onClick={() => setCreating(true)}><Plus size={16} /> New section</button>
        </Show>
      </PageHeader>
      <Show
        when={!lookups.latest || lookups.latest.school_years.length}
        fallback={<p class="panel p-4">Create a school year first. <A href="/setup/school-years" class="underline">Go to school years</A></p>}
      >
        <div class="mb-3 grid gap-2 sm:grid-cols-2 lg:w-2/3">
          <select class="input" aria-label="School year" onChange={(e) => pickYear(lookups.latest?.school_years, Number(e.currentTarget.value))}>
            <For each={lookups.latest?.school_years}>{(y) => <option value={y.id} selected={y.id === year()}>{y.name}{y.is_current ? ' (current)' : ''}</option>}</For>
          </select>
          <select class="input" aria-label="Grade level" onChange={(e) => setFilter({ ...filter(), grade: e.currentTarget.value })}>
            <option value="">All grade levels</option>
            <For each={lookups.latest?.grade_levels}>{(g) => <option value={g.id}>{g.name}</option>}</For>
          </select>
        </div>
        <Async resource={sections} refetch={refetch} empty="No sections for this school year yet.">
          {(rows) => (
            <DataTable
              csv="sections"
              rows={rows()}
              selectLabel="Open"
              onSelect={(s) => navigate(`/setup/sections/${s.id}`)}
              columns={[
                { label: 'Section', cell: (s) => <span class="font-medium">{label(s)}</span> },
                { label: 'Capacity', cell: (s) => s.capacity },
                { label: 'Adviser', cell: (s) => s.adviser ?? <span class="text-muted">None</span> },
                { label: 'Subjects', cell: (s) => s.offerings },
              ]}
              mobile={(s) => (
                <>
                  <span class="block font-medium">{label(s)}</span>
                  <span class="block text-sm text-muted">
                    {s.capacity} slots, {s.offerings} {s.offerings === 1 ? 'subject' : 'subjects'}, adviser {s.adviser ?? 'none'}
                  </span>
                </>
              )}
            />
          )}
        </Async>
      </Show>
      <Drawer open={creating()} onClose={() => setCreating(false)} title="New section">
        <SectionForm
          schoolYearId={year()}
          defaultGrade={filter().grade === '' ? undefined : Number(filter().grade)}
          gradeLevels={lookups.latest?.grade_levels ?? []}
          faculty={lookups.latest?.faculty ?? []}
          onSaved={() => { refetch(); setCreating(false) }}
        />
      </Drawer>
    </>
  )
}
