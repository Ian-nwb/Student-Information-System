import { A, useParams, useSearchParams } from '@solidjs/router'
import { ChevronLeft, Printer } from 'lucide-solid'
import { createResource, createSignal, For, Match, Show, Switch } from 'solid-js'
import Loading from '../../components/Loading'
import Seal from '../../components/Seal'
import { formatDate, manila, Message } from '../../components/ui'
import { api } from '../../lib/api'
import { docRef } from '../../lib/documents'
import { can, school } from '../../lib/session'
import ReportCard from '../academics/ReportCard'
import Form137 from './Form137'
import PriorRecords from './PriorRecords'

const KINDS = {
  form137: 'Form 137 (SF10)',
  sf9: 'True copy of SF9',
  enrollment: 'Enrollment',
  good_moral: 'Good moral character',
  grades: 'Grades',
  graduation: 'Graduation',
}
const TITLES = {
  enrollment: 'Certificate of Enrollment',
  good_moral: 'Certificate of Good Moral Character',
  grades: 'Certificate of Grades',
  graduation: 'Certificate of Graduation',
}

const ordinal = (n) => `${n}${n % 100 >= 11 && n % 100 <= 13 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] ?? 'th'}`
const MONTH = new Intl.DateTimeFormat('en-PH', { month: 'long', year: 'numeric' })

function Signature(props) {
  return (
    <div class="min-w-52 text-center">
      <p class="border-t border-ink pt-1 font-semibold">{props.name || ' '}</p>
      <p class="text-xs text-muted">{props.title}</p>
    </div>
  )
}

/** Registrar: a student's record as a document to print and sign. */
export default function PrintRecord() {
  const params = useParams()
  const [search] = useSearchParams()
  const [records, { refetch }] = createResource(() => params.student, (id) => api(`/students/${id}/records`))
  const [request] = createResource(() => search.request, (id) => api(`/document-requests/${id}`))
  const [picked, setPicked] = createSignal(null)
  const today = manila()

  const r = () => records.latest
  const s = () => r().student
  const name = () => [s().first_name, s().middle_name, s().last_name, s().suffix].filter(Boolean).join(' ')
  const years = () => r().years
  const card = () => years().find((y) => y.learner.enrollment_id === picked()) ?? years().at(-1)
  const l = () => card().learner
  const grade = () => `${l().grade_level}${l().strand ? `, ${l().strand} strand` : ''}`
  const lrn = () => (s().lrn ? ` with Learner Reference Number ${s().lrn},` : '')
  const purpose = () => (request.error ? '' : request.latest?.purpose ?? '')
  const finals = () => card().subjects.map((x) => x.final_grade)
  const passed = () => finals().length > 0 && finals().every((g) => g >= 75)
  const stage = () => ({ 6: 'elementary course', 10: 'Junior High School program', 12: `Senior High School program${l().strand ? `, ${l().strand} strand` : ''}` })[l().grade_level_id]

  /** What the records do not support, for the Registrar to settle before signing. Never printed. */
  const cautions = () => {
    const out = []
    if (!r().school.head_name) out.push('The school head has no name yet. Add it under School branding, Printed records.')
    if (params.kind === 'good_moral') out.push('The system keeps no record of conduct. Ask the adviser or the guidance office before this is signed.')
    if (params.kind === 'form137' && s().previous_school && !r().prior.length) out.push(`The student came from ${s().previous_school}. Add those school years under Earlier school years, or attach the old records.`)
    if (params.kind === 'form137' && !r().school.deped_school_id) out.push('The DepEd School ID is blank. Add it under School branding, Printed records.')
    if (params.kind === 'graduation' && !stage()) out.push(`${l().grade_level} does not complete a stage of basic education, so there is nothing to certify.`)
    if (params.kind === 'graduation' && stage() && !passed()) out.push(`The final grades of ${l().grade_level} are not complete, or one is below 75. This should not be signed yet.`)
    return out
  }

  const body = () =>
    ({
      enrollment: [
        `This is to certify that ${name()},${lrn()} ${l().status === 'withdrawn' ? 'was enrolled' : 'is officially enrolled'} in ${school().school_name} in ${grade()}, section ${l().section}, for School Year ${l().school_year}.`,
      ],
      good_moral: [
        `This is to certify that ${name()},${lrn()} ${l().status === 'withdrawn' ? 'was' : 'is'} a student of ${school().school_name} in ${grade()} for School Year ${l().school_year}.`,
        `As far as the records of this school show, the student has shown good moral character and has no pending case or unsettled obligation that concerns discipline.`,
      ],
      grades: [`This is to certify that ${name()},${lrn()} received the following grades in ${grade()}, section ${l().section}, for School Year ${l().school_year}.`],
      graduation: [`This is to certify that ${name()},${lrn()} has satisfactorily completed the requirements of the ${stage() ?? '________'} of ${school().school_name} in School Year ${l().school_year}.`],
    })[params.kind] ?? []

  const seal = () => <Seal large class="size-16" />
  const signatures = () => (
    <div class="mt-10 flex flex-wrap justify-between gap-8">
      <Signature name={r().school.registrar_name} title="Registrar" />
      <Signature name={r().school.head_name} title={r().school.head_title || 'School Principal'} />
    </div>
  )

  return (
    <Show when={!records.error} fallback={<p class="panel p-4 text-danger" role="alert">{records.error.message}</p>}>
      <Show when={r()} fallback={<Loading />}>
        <div class="print:hidden">
          <A href={search.request ? `/document-requests/${search.request}` : '/enrollment'} class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0">
            <ChevronLeft size={16} /> {search.request ? 'Document request' : 'Enrollment'}
          </A>
          <div class="mb-3 flex flex-wrap items-center justify-between gap-3">
            <h1 class="text-xl font-semibold">{name()}</h1>
            <button class="btn btn-primary" disabled={!years().length} onClick={() => window.print()}><Printer size={16} /> Print or save as PDF</button>
          </div>
          <nav aria-label="Document" class="mb-3 flex flex-wrap gap-2">
            <For each={Object.entries(KINDS)}>
              {([kind, label]) => (
                <A href={`/records/${params.student}/${kind}${search.request ? `?request=${search.request}` : ''}`} class="btn" classList={{ 'border-accent text-accent': params.kind === kind }} aria-current={params.kind === kind ? 'page' : undefined}>{label}</A>
              )}
            </For>
          </nav>
          <Show when={years().length > 1 && params.kind !== 'form137'}>
            <select class="input mb-3 max-w-xs" aria-label="School year" onChange={(e) => setPicked(Number(e.currentTarget.value))}>
              <For each={years()}>{(y) => <option value={y.learner.enrollment_id} selected={y === card()}>{y.learner.school_year}, {y.learner.grade_level}</option>}</For>
            </select>
          </Show>
          <Show when={params.kind === 'form137' && can('documents.manage')}>
            <PriorRecords student={params.student} records={r().prior} previousSchool={s().previous_school} onChange={refetch} />
          </Show>
          <Show when={years().length}>
            <div class="mb-4 space-y-2"><For each={cautions()}>{(text) => <Message><span class="text-warn">{text}</span></Message>}</For></div>
          </Show>
        </div>

        <Show when={years().length} fallback={<p class="panel p-4">There is no school year on record for this student yet.</p>}>
          <Switch>
            <Match when={params.kind === 'form137'}>
              <Form137 records={r()} name={name()} date={today} purpose={purpose()} seal={seal} signatures={signatures} />
            </Match>
            <Match when={params.kind === 'sf9'}>
              <ReportCard
                id={l().enrollment_id}
                certified={
                  <div class="mt-8 break-inside-avoid border-t border-ink pt-4 text-sm">
                    <p>Certified true copy of the report card on file. Issued {formatDate(today)}{search.request ? `, ${docRef(search.request)}` : ''}.</p>
                    {signatures()}
                  </div>
                }
              />
            </Match>
            <Match when={TITLES[params.kind]}>
              <p class="mb-2 text-sm text-muted print:hidden">Click the text to change the wording before printing. Changes are not saved.</p>
              <article class="sheet panel mx-auto max-w-[210mm] p-6 md:p-14">
                <header class="mb-10 flex flex-col items-center text-center">
                  <Seal large class="mb-3 size-24" />
                  <p class="text-lg font-semibold text-balance">{school().school_name}</p>
                  <Show when={school().address}><p class="text-sm">{school().address}</p></Show>
                  <Show when={school().contact_phone || school().contact_email}><p class="text-sm text-muted">{[school().contact_phone, school().contact_email].filter(Boolean).join(' | ')}</p></Show>
                </header>
                <h2 class="mb-8 text-center text-2xl font-semibold text-balance">{TITLES[params.kind]}</h2>
                <div class="space-y-5 leading-relaxed outline-offset-8" contentEditable role="textbox" aria-multiline="true" aria-label="Wording of the certificate" spellcheck="false">
                  <p>To whom it may concern:</p>
                  <For each={body()}>{(text) => <p>{text}</p>}</For>
                </div>
                <Show when={params.kind === 'grades'}>
                  <table class="my-6 w-full text-sm">
                    <thead><tr class="border-y border-ink text-left"><th class="py-1.5 font-semibold">Learning area</th><th class="py-1.5 text-right font-semibold">Final grade</th><th class="py-1.5 pl-6 font-semibold">Remarks</th></tr></thead>
                    <tbody>
                      <For each={card().subjects.filter((x) => x.quarters.some((g) => g != null))}>
                        {(x) => {
                          const given = x.quarters.filter((g) => g != null)
                          return (
                            <tr class="border-b border-line">
                              <td class="py-1.5"><span classList={{ 'inline-block pl-4': x.part }}>{x.subject_name}</span></td>
                              <td class="py-1.5 text-right tabular-nums">{x.final_grade ?? (given.length ? `${given.join(', ')} so far` : '')}</td>
                              <td class="py-1.5 pl-6">{x.final_grade == null ? 'In progress' : x.final_grade >= 75 ? 'Passed' : 'Failed'}</td>
                            </tr>
                          )
                        }}
                      </For>
                      <For each={card().general_averages.filter(([, g]) => g != null)}>
                        {([semester, g]) => <tr class="font-semibold"><td class="py-1.5">General average{semester ? `, semester ${semester}` : ''}</td><td class="py-1.5 text-right tabular-nums">{g}</td><td class="py-1.5 pl-6">{g >= 75 ? 'Passed' : 'Failed'}</td></tr>}
                      </For>
                    </tbody>
                  </table>
                </Show>
                <div class="mt-5 leading-relaxed outline-offset-8" contentEditable role="textbox" aria-multiline="true" aria-label="Purpose and date" spellcheck="false">
                  This certificate is issued upon the request of the student or the family{purpose() ? ` for the following purpose: ${purpose()}` : ''}. Given this {ordinal(Number(today.slice(8)))} day of {MONTH.format(new Date(`${today}T00:00:00`))}{school().address ? ` at ${school().address}` : ''}.
                </div>
                {signatures()}
                <footer class="mt-12 flex flex-wrap justify-between gap-3 text-xs text-muted">
                  <span>Not valid without the school's dry seal.</span>
                  <Show when={search.request}><span class="font-mono">{docRef(search.request)}</span></Show>
                </footer>
              </article>
            </Match>
            <Match when={true}><p class="panel p-4">That document does not exist.</p></Match>
          </Switch>
        </Show>
        <Show when={can('settings.manage')}><p class="mt-4 text-sm text-muted print:hidden"><A href="/branding" class="underline">Change who signs, and the DepEd details</A></p></Show>
      </Show>
    </Show>
  )
}
