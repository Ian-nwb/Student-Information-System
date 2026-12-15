import { A, useNavigate, useParams } from '@solidjs/router'
import { ArrowRightLeft, ChevronLeft, Pencil, Plus } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import MoveSection from '../../components/MoveSection'
import { Async, Badge, createAction, DAYS, Drawer, Field, hhmm, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { partList, partName } from '../../lib/academics'
import { STATUSES, statusTone } from '../../lib/enrollment'
import { can } from '../../lib/session'
import SectionForm from './SectionForm'

function OfferingForm(props) {
  const offering = props.offering
  const shs = props.section.grade_level_id >= 11
  const { busy, error, run } = createAction()
  const done = (ok) => ok && props.onSaved()

  function submit(e) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    const details = {
      teacher_id: form.teacher_id ? Number(form.teacher_id) : null,
      semester: shs && form.semester ? Number(form.semester) : null,
    }
    run(() =>
      offering
        ? api(`/setup/offerings/${offering.id}`, { method: 'PUT', body: details })
        : api('/setup/offerings', { method: 'POST', body: { ...details, section_id: props.section.id, subject_id: Number(form.subject_id) } }),
    ).then(done)
  }

  const remove = () =>
    confirm(`Remove ${offering.subject} from this section? Its class times are removed too.`) &&
    run(() => api(`/setup/offerings/${offering.id}`, { method: 'DELETE' })).then(done)

  return (
    <form class="space-y-4" onSubmit={submit}>
      <Message tone="danger">{error()}</Message>
      <Show when={!offering} fallback={<p class="font-medium">{offering.subject_code} {offering.subject}</p>}>
        <Field label="Subject" hint={props.subjects.length ? '' : `No ${props.section.grade_level} subjects yet. Add them on the Subjects page.`}>
          <select class="input" name="subject_id" required>
            <For each={props.subjects}>{(s) => <option value={s.id}>{s.code} {s.name}</option>}</For>
          </select>
        </Field>
      </Show>
      <Field label="Teacher">
        <select class="input" name="teacher_id">
          <option value="">Not assigned yet</option>
          <For each={props.faculty}>{(f) => <option value={f.id} selected={f.id === offering?.teacher_id}>{f.full_name}</option>}</For>
        </select>
      </Field>
      <Show when={shs}>
        <Field label={props.periods === 3 ? 'Runs in' : 'Semester'}>
          <select class="input" name="semester">
            <Show when={props.periods === 3}><option value="">The whole year</option></Show>
            <For each={partList(props.periods)}>{(n) => <option value={n} selected={n === offering?.semester}>{partName(props.periods, n)}</option>}</For>
          </select>
        </Field>
      </Show>
      <div class="flex flex-wrap gap-2">
        <button class="btn btn-primary" disabled={busy()}>{offering ? 'Save changes' : 'Add subject'}</button>
        <Show when={offering}>
          <button type="button" class="btn btn-danger" disabled={busy()} onClick={remove}>Remove subject</button>
        </Show>
      </div>
    </form>
  )
}

function SlotForm(props) {
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    const body = { day: Number(form.day), starts_at: form.starts_at, ends_at: form.ends_at, room_id: form.room_id ? Number(form.room_id) : null }
    run(() => api(`/setup/offerings/${props.offering.id}/slots`, { method: 'POST', body })).then((ok) => ok && props.onSaved())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <p class="font-medium">{props.offering.subject_code} {props.offering.subject}</p>
      <Message tone="danger">{error()}</Message>
      <Field label="Day">
        <select class="input" name="day">
          <For each={DAYS}>{(d, i) => <option value={i() + 1}>{d}</option>}</For>
        </select>
      </Field>
      <div class="grid grid-cols-2 gap-3">
        <Field label="Start">
          <input class="input" name="starts_at" type="time" step="300" value="08:00" required />
        </Field>
        <Field label="End">
          <input class="input" name="ends_at" type="time" step="300" value="09:00" required />
        </Field>
      </div>
      <Field label="Room">
        <select class="input" name="room_id">
          <option value="">No room</option>
          <For each={props.rooms}>{(r) => <option value={r.id}>{r.name}</option>}</For>
        </select>
      </Field>
      <button class="btn btn-primary" disabled={busy()}>Add class time</button>
    </form>
  )
}

export default function SectionSchedule() {
  const params = useParams()
  const navigate = useNavigate()
  const manage = can('setup.manage')
  // Subjects, teachers and class times; the Registrar may be given these alone.
  const schedules = manage || can('setup.schedule')
  const [section, { refetch: refetchSection }] = createResource(() => params.id, (id) => api(`/setup/sections/${id}`))
  const [offerings, { refetch }] = createResource(() => params.id, (id) => api(`/setup/sections/${id}/offerings`))
  const [lookups] = createResource(() => api('/setup/lookups'))
  const [students, { refetch: refetchStudents }] = createResource(() => params.id, (id) => api(`/sections/${id}/students`))
  const [subjects] = createResource(() => section.latest?.grade_level_id, (g) => api(`/setup/subjects?grade_level_id=${g}`))
  const [drawer, setDrawer] = createSignal(null) // { kind: 'section' | 'offering' | 'slot', offering? }
  const { error, run } = createAction()
  const close = () => setDrawer(null)
  const periods = () => lookups.latest?.school_years.find((y) => y.id === section.latest?.school_year_id)?.periods ?? 4
  const mover = can('enrollment.manage')
  const [picked, setPicked] = createSignal([]) // enrollment ids
  const pick = (id, on) => setPicked((ids) => (on ? [...ids, id] : ids.filter((i) => i !== id)))
  const pickedStudents = () => (students.latest ?? []).filter((s) => picked().includes(s.enrollment_id))
  const moved = () => { setPicked([]); refetchStudents(); close() }
  const saved = () => { refetch(); refetchSection(); close() }

  const removeSlot = (slot) =>
    confirm(`Remove ${DAYS[slot.day - 1]} ${hhmm(slot.starts_at)}-${hhmm(slot.ends_at)}?`) &&
    run(() => api(`/setup/slots/${slot.id}`, { method: 'DELETE' })).then((ok) => ok && refetch())

  const title = () => {
    const s = section.latest
    return s ? `${s.grade_level} ${s.name}${s.strand ? ` (${s.strand})` : ''}` : 'Section'
  }

  return (
    <>
      <A href="/setup/sections" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
        <ChevronLeft size={16} /> Sections
      </A>
      <PageHeader title={title()}>
        <Show when={can('attendance.view')}>
          <A href={`/sections/${params.id}/attendance`} class="btn">Attendance and report cards</A>
        </Show>
        <A href={`/sections/${params.id}/class-list`} class="btn">Class list</A>
        <Show when={manage && section.latest}>
          <button class="btn" onClick={() => setDrawer({ kind: 'section' })}><Pencil size={16} /> Edit section</button>
        </Show>
        <Show when={schedules && section.latest}>
          <button class="btn btn-primary" onClick={() => setDrawer({ kind: 'offering' })}><Plus size={16} /> Add subject</button>
        </Show>
      </PageHeader>
      <Show when={section.latest}>
        <p class="mb-4 text-sm text-muted">
          Capacity {section.latest.capacity}. Adviser {section.latest.adviser ?? 'not assigned'}.
        </p>
      </Show>
      <Message tone="danger">{error()}</Message>
      <Async resource={offerings} refetch={refetch} empty="No subjects in this section yet.">
        {(rows) => (
          <ul class="space-y-3">
            <For each={rows()}>
              {(o) => (
                <li class="panel">
                  <div class="flex flex-wrap items-start justify-between gap-2 border-b border-line px-4 py-3">
                    <div>
                      <p class="font-medium"><span class="font-mono text-sm">{o.subject_code}</span> {o.subject}</p>
                      <p class="text-sm text-muted">{o.teacher ?? 'No teacher assigned'}</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                      <Show when={o.semester}><Badge>{partName(periods(), o.semester)}</Badge></Show>
                      <Show when={schedules}>
                        <button class="btn" onClick={() => setDrawer({ kind: 'offering', offering: o })}>Edit</button>
                        <button class="btn" onClick={() => setDrawer({ kind: 'slot', offering: o })}><Plus size={16} /> Time</button>
                      </Show>
                    </div>
                  </div>
                  <Show when={o.slots.length} fallback={<p class="px-4 py-3 text-sm text-muted">No class times yet.</p>}>
                    <ul class="divide-y divide-line">
                      <For each={o.slots}>
                        {(slot) => (
                          <li class="flex items-center justify-between gap-3 px-4 py-1 text-sm">
                            <span>
                              <span class="inline-block w-24">{DAYS[slot.day - 1]}</span>
                              <span class="font-mono tabular-nums">{hhmm(slot.starts_at)}-{hhmm(slot.ends_at)}</span>
                              <span class="text-muted">{slot.room ? `, ${slot.room}` : ''}</span>
                            </span>
                            <Show when={schedules}>
                              <button class="btn border-0 btn-danger" aria-label={`Remove ${DAYS[slot.day - 1]} ${hhmm(slot.starts_at)}`} onClick={() => removeSlot(slot)}>
                                Remove
                              </button>
                            </Show>
                          </li>
                        )}
                      </For>
                    </ul>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        )}
      </Async>

      <div class="mt-6 mb-2 flex flex-wrap items-center justify-between gap-3">
        <h2 class="font-semibold">
          Class list
          <Show when={students.latest && section.latest}>
            <span class="ml-2 text-sm font-normal text-muted tabular-nums">{students.latest.length} of {section.latest.capacity}</span>
          </Show>
        </h2>
        <Show when={mover && students.latest?.length}>
          <div class="flex flex-wrap items-center gap-2">
            <button class="btn" onClick={() => setPicked(picked().length === students.latest.length ? [] : students.latest.map((s) => s.enrollment_id))}>
              {picked().length === students.latest.length ? 'Clear' : 'Select all'}
            </button>
            <button class="btn btn-primary" disabled={!picked().length} onClick={() => setDrawer({ kind: 'move' })}>
              <ArrowRightLeft size={16} /> Move section{picked().length ? ` (${picked().length})` : ''}
            </button>
          </div>
        </Show>
      </div>
      <Async resource={students} refetch={refetchStudents} empty="No students registered in this section yet.">
        {(rows) => (
          <ol class="panel divide-y divide-line text-sm">
            <For each={rows()}>
              {(s, i) => (
                <li>
                  <label class="grid min-h-11 grid-cols-[auto_1fr_auto] items-center gap-3 px-4 py-2">
                    <span class="flex items-center gap-3">
                      <Show when={mover}>
                        <input type="checkbox" class="size-4 accent-[var(--color-accent)]" aria-label={`Select ${s.name}`} checked={picked().includes(s.enrollment_id)} onChange={(e) => pick(s.enrollment_id, e.currentTarget.checked)} />
                      </Show>
                      <span class="w-5 text-muted tabular-nums">{i() + 1}</span>
                    </span>
                    <span>
                      <span class="block">{s.name}</span>
                      <span class="font-mono text-xs text-muted tabular-nums">{s.student_number}{s.lrn ? `, LRN ${s.lrn}` : ''}</span>
                    </span>
                    <Badge tone={statusTone(s.status)}>{STATUSES[s.status]}</Badge>
                  </label>
                </li>
              )}
            </For>
          </ol>
        )}
      </Async>

      <Drawer
        open={!!drawer()}
        onClose={close}
        title={{ section: 'Edit section', offering: drawer()?.offering ? 'Edit subject' : 'Add subject', slot: 'Add class time', move: 'Move section' }[drawer()?.kind]}
      >
        <Show when={drawer().kind === 'move'}>
          <MoveSection students={pickedStudents()} section={section.latest} onDone={moved} />
        </Show>
        <Show when={drawer().kind === 'section'}>
          <SectionForm
            section={section.latest}
            gradeLevels={lookups.latest?.grade_levels ?? []}
            faculty={lookups.latest?.faculty ?? []}
            onSaved={saved}
            onDeleted={() => navigate('/setup/sections', { replace: true })}
          />
        </Show>
        <Show when={drawer().kind === 'offering'}>
          <OfferingForm
            section={section.latest}
            periods={periods()}
            offering={drawer().offering}
            subjects={subjects.latest ?? []}
            faculty={lookups.latest?.faculty ?? []}
            onSaved={saved}
          />
        </Show>
        <Show when={drawer().kind === 'slot'}>
          <SlotForm offering={drawer().offering} rooms={lookups.latest?.rooms ?? []} onSaved={saved} />
        </Show>
      </Drawer>
    </>
  )
}
