import { useParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, For, Show } from 'solid-js'
import ChecklistCard from '../../components/ChecklistCard'
import School from '../../components/School'
import { formatDate } from '../../components/ui'
import { api } from '../../lib/api'
import { descriptor, DESCRIPTORS, periodList, periodWord } from '../../lib/academics'
import { school } from '../../lib/session'
import Loading from '../../components/Loading'

const MONTH = new Intl.DateTimeFormat('en-PH', { month: 'short' })
const monthName = (ym) => MONTH.format(new Date(`${ym}-01T00:00:00`))
const ageOn = (birthdate) => {
  const b = new Date(`${birthdate}T00:00:00`)
  const now = new Date()
  return now.getFullYear() - b.getFullYear() - (now < new Date(now.getFullYear(), b.getMonth(), b.getDate()) ? 1 : 0)
}

function Grades(props) {
  const cols = () => props.quarters
  return (
    <table class="w-full border-collapse text-sm">
      <thead>
        <tr class="border-b border-line text-left text-muted">
          <th class="py-1.5 pr-2 font-medium">Learning area</th>
          <For each={cols()}>{(q) => <th class="w-12 px-1 py-1.5 text-center font-medium" aria-label={`${props.word ?? 'Quarter'} ${q}`}>{q}</th>}</For>
          <th class="w-14 px-1 py-1.5 text-center font-medium">Final</th>
          <th class="w-20 py-1.5 pl-2 font-medium">Remarks</th>
        </tr>
      </thead>
      <tbody class="divide-y divide-line">
        <For each={props.subjects}>
          {(s) => (
            <tr>
              <td class="py-1.5 pr-2"><span classList={{ 'inline-block pl-4 text-muted': s.part }}>{s.subject_name}</span></td>
              <For each={cols()}>{(q) => <td class="px-1 py-1.5 text-center tabular-nums">{s.quarters[q - 1] ?? ''}</td>}</For>
              <td class="px-1 py-1.5 text-center font-medium tabular-nums">{s.final_grade ?? ''}</td>
              <td class="py-1.5 pl-2">{s.final_grade == null ? '' : s.final_grade >= 75 ? 'Passed' : 'Failed'}</td>
            </tr>
          )}
        </For>
        <tr class="border-t border-ink">
          <td class="py-1.5 pr-2 font-medium" colspan={cols().length + 1}>General average{props.semester ? ' for the semester' : ''}</td>
          <td class="px-1 py-1.5 text-center font-semibold tabular-nums">{props.average ?? ''}</td>
          <td class="py-1.5 pl-2">{props.average == null ? '' : props.average >= 75 ? 'Passed' : 'Failed'}</td>
        </tr>
      </tbody>
    </table>
  )
}

/** DepEd Form 9 (SF9), the learner's progress report card. "Save as PDF" in the print dialog makes the PDF copy. */
export default function ReportCard(props) {
  const params = useParams()
  const [card] = createResource(() => props.id ?? params.id, (id) => api(`/report-cards/${id}`))
  const c = () => card.latest
  // Only quarters split the Senior High year into two halves with their own averages.
  const senior = () => c().learner.grade_level_id >= 11 && c().learner.periods === 4
  const average = (semester) => c().general_averages.find(([s]) => s === semester)?.[1]

  return (
    <Show when={!card.error} fallback={<p class="panel p-4 text-danger" role="alert">{card.error.message}</p>}>
      <Show when={c()} fallback={<Loading />}>
        <div class="mb-3 flex items-center justify-between gap-3 print:hidden">
          <Show when={!props.id} fallback={<h1 class="text-xl font-semibold">Report card</h1>}>
            <button class="inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0" onClick={() => history.back()}>
              <ChevronLeft size={16} /> Back
            </button>
          </Show>
          <button class="btn" onClick={() => window.print()}><Printer size={16} /> Print or save as PDF</button>
        </div>
        <Show when={!c().released_only}>
          <p class="mb-3 text-sm text-muted print:hidden">Staff copy: shows {c().checklist ? 'submitted ratings' : 'locked grades'} that are not yet released to the family.</p>
        </Show>
        <article class="panel mx-auto max-w-3xl p-5 md:p-8 print:border-0 print:p-0">
          <header class="mb-5 flex flex-wrap items-start justify-between gap-4 border-b border-line pb-4">
            <div>
              <School />
              <Show when={school().address}><p class="mt-1 text-sm text-muted">{school().address}</p></Show>
            </div>
            <div class="text-right">
              <p class="text-xs text-muted">SF9</p>
              <p class="text-sm font-semibold tracking-wide uppercase">Learner's progress report card</p>
              <p class="text-sm text-muted">School year {c().learner.school_year}</p>
            </div>
          </header>

          <dl class="mb-6 grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2">
            <For
              each={[
                ['Name', c().learner.name],
                ['LRN', c().learner.lrn ?? 'None on file'],
                ['Age', ageOn(c().learner.birthdate)],
                ['Sex', c().learner.sex === 'female' ? 'Female' : 'Male'],
                ['Grade', `${c().learner.grade_level}${c().learner.strand ? `, ${c().learner.strand}` : ''}`],
                ['Section', c().learner.section ?? 'Not placed'],
                ['Adviser', c().learner.adviser ?? 'Not assigned'],
                ['Student number', c().learner.student_number ?? ''],
              ]}
            >
              {([label, value]) => (
                <div class="grid grid-cols-[7.5rem_1fr] gap-2">
                  <dt class="text-muted">{label}</dt>
                  <dd class="font-medium">{value}</dd>
                </div>
              )}
            </For>
          </dl>

          <section class="mb-6 break-inside-avoid">
            <h2 class="mb-2 text-sm font-semibold">Report on learning progress and achievement{c().learner.periods === 4 ? '' : `, by ${periodWord(c().learner.periods).toLowerCase()}`}</h2>
            <Show when={c().checklist}><ChecklistCard checklist={c().checklist} periods={c().learner.periods} /></Show>
            <Show
              when={!c().checklist && c().subjects.length}
              fallback={!c().checklist && <p class="text-sm text-muted">No grades have been released yet.</p>}
            >
              <Show when={senior()} fallback={<Grades subjects={c().subjects} quarters={periodList(c().learner.periods)} word={periodWord(c().learner.periods)} average={average(null)} />}>
                <For each={[1, 2]}>
                  {(sem) => (
                    <div class="mb-4">
                      <h3 class="mb-1 text-xs font-medium text-muted uppercase">{sem === 1 ? 'First semester, quarters 1 and 2' : 'Second semester, quarters 3 and 4'}</h3>
                      <Grades semester subjects={c().subjects.filter((s) => s.semester === sem)} quarters={sem === 1 ? [1, 2] : [3, 4]} average={average(sem)} />
                    </div>
                  )}
                </For>
              </Show>
              <dl class="mt-3 grid gap-x-4 text-xs text-muted sm:grid-cols-2">
                <For each={DESCRIPTORS}>
                  {([min], i) => (
                    <div class="flex justify-between gap-2">
                      <dt>{descriptor(min)}</dt>
                      <dd class="tabular-nums">{i() === 0 ? '90 to 100' : i() === DESCRIPTORS.length - 1 ? 'Below 75' : `${min} to ${DESCRIPTORS[i() - 1][0] - 1}`}</dd>
                    </div>
                  )}
                </For>
              </dl>
            </Show>
          </section>

          <section class="break-inside-avoid">
            <h2 class="mb-2 text-sm font-semibold">Attendance record</h2>
            <Show when={c().attendance.length} fallback={<p class="text-sm text-muted">No attendance recorded yet.</p>}>
              <div class="overflow-x-auto">
                <table class="w-full border-collapse text-sm">
                  <thead>
                    <tr class="border-b border-line text-muted">
                      <th class="py-1.5 pr-2 text-left font-medium"><span class="sr-only">Count</span></th>
                      <For each={c().attendance}>{(m) => <th class="px-1 py-1.5 text-center font-medium">{monthName(m.month)}</th>}</For>
                      <th class="px-1 py-1.5 text-center font-medium">Total</th>
                    </tr>
                  </thead>
                  <tbody class="divide-y divide-line">
                    <For each={[['school_days', 'School days'], ['present', 'Days present'], ['absent', 'Days absent'], ['late', 'Times late']]}>
                      {([k, label]) => (
                        <tr>
                          <td class="py-1.5 pr-2 whitespace-nowrap">{label}</td>
                          <For each={c().attendance}>{(m) => <td class="px-1 py-1.5 text-center tabular-nums">{m[k]}</td>}</For>
                          <td class="px-1 py-1.5 text-center font-medium tabular-nums">{c().attendance.reduce((t, m) => t + m[k], 0)}</td>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
              </div>
            </Show>
          </section>

          <footer class="mt-10 grid gap-8 text-sm sm:grid-cols-2">
            <div>
              <p class="border-t border-ink pt-1 text-center">{c().learner.adviser ?? ''}</p>
              <p class="text-center text-xs text-muted">Adviser</p>
            </div>
            <div>
              <p class="border-t border-ink pt-1 text-center">&nbsp;</p>
              <p class="text-center text-xs text-muted">School head</p>
            </div>
          </footer>
          {props.certified}
          <p class="mt-6 text-xs text-muted">Printed {formatDate(new Date().toLocaleDateString('en-CA', { timeZone: 'Asia/Manila' }))}</p>
        </article>
      </Show>
    </Show>
  )
}
