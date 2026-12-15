import { For, Show } from 'solid-js'
import { formatDate } from '../../components/ui'
import { periodList, periodWord } from '../../lib/academics'
import { school } from '../../lib/session'

const STAGES = [
  ['Elementary School', 'SF10-ES', (g) => g <= 6],
  ['Junior High School', 'SF10-JHS', (g) => g >= 7 && g <= 10],
  ['Senior High School', 'SF10-SHS', (g) => g >= 11],
]

function Line(props) {
  return (
    <span class="inline-flex min-w-0 items-baseline gap-1.5">
      <span class="text-muted">{props.label}</span>
      <span class="font-medium">{props.value || '________'}</span>
    </span>
  )
}

/** One school year of the record: where, when, and the grades. */
function Year(props) {
  const l = () => props.card.learner
  const averages = () => props.card.general_averages.filter(([, grade]) => grade != null)
  const failed = () => props.card.subjects.filter((s) => !s.part && s.final_grade != null && s.final_grade < 75)
  const subjects = () => props.card.subjects
  return (
    <section class="mb-5 break-inside-avoid border border-ink text-xs">
      <div class="flex flex-wrap gap-x-5 gap-y-1 border-b border-ink px-2 py-1.5">
        <Line label="School" value={school().school_name} />
        <Line label="School ID" value={props.settings.deped_school_id} />
        <Line label="District" value={props.settings.deped_district} />
        <Line label="Division" value={props.settings.deped_division} />
        <Line label="Region" value={props.settings.deped_region} />
        <Line label="Grade" value={`${l().grade_level}${l().strand ? `, ${l().strand}` : ''}`} />
        <Line label="Section" value={l().section} />
        <Line label="School year" value={l().school_year} />
        <Line label="Adviser" value={l().adviser} />
      </div>
      <Show when={l().grade_level_id > 0} fallback={<p class="px-2 py-2">Progress is reported on a checklist, without numeric grades. See the report card of the year.</p>}>
        <div class="overflow-x-auto">
          <table class="w-full">
            <thead>
              <tr class="border-b border-ink text-left">
                <th class="px-2 py-1 font-semibold">Learning area</th>
                <For each={periodList(l().periods)}>{(n) => <th class="w-12 border-l border-line px-1 py-1 text-center font-semibold" aria-label={`${periodWord(l().periods)} ${n}`}>{n}</th>}</For>
                <th class="w-14 border-l border-line px-1 py-1 text-center font-semibold">Final</th>
                <th class="w-20 border-l border-line px-2 py-1 font-semibold">Remarks</th>
              </tr>
            </thead>
            <tbody>
              <For each={subjects()}>
                {(s) => (
                  <tr class="border-b border-line">
                    <td class="px-2 py-0.5"><span classList={{ 'inline-block pl-4': s.part }}>{s.subject_name}</span>{s.semester ? <span class="text-muted"> ({l().periods === 3 ? 'term' : 'semester'} {s.semester})</span> : ''}</td>
                    <For each={periodList(l().periods)}>{(n) => <td class="border-l border-line px-1 py-0.5 text-center tabular-nums">{s.quarters[n - 1] ?? ''}</td>}</For>
                    <td class="border-l border-line px-1 py-0.5 text-center font-medium tabular-nums">{s.final_grade ?? ''}</td>
                    <td class="border-l border-line px-2 py-0.5">{s.final_grade == null ? '' : s.final_grade >= 75 ? 'Passed' : 'Failed'}</td>
                  </tr>
                )}
              </For>
              <For each={averages().length ? averages() : [[null, null]]}>
                {([semester, grade]) => (
                  <tr class="font-semibold">
                    <td class="px-2 py-1" colspan={l().periods + 1}>General average{semester ? `, semester ${semester}` : ''}</td>
                    <td class="border-l border-line px-1 py-1 text-center tabular-nums">{grade ?? ''}</td>
                    <td class="border-l border-line px-2 py-1">{grade == null ? (l().status === 'withdrawn' ? 'Withdrew' : 'In progress') : grade >= 75 ? 'Passed' : 'Failed'}</td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
        <Show when={failed().length}>
          <p class="border-t border-ink px-2 py-1.5">Remedial classes: <For each={failed()}>{(s, i) => <>{i() ? ', ' : ''}{s.subject_name} ________</>}</For></p>
        </Show>
      </Show>
    </section>
  )
}

/** A school year from before this system: the school, the final grades and the average. */
function PriorYear(props) {
  const p = () => props.record
  return (
    <section class="mb-5 break-inside-avoid border border-ink text-xs">
      <div class="flex flex-wrap gap-x-5 gap-y-1 border-b border-ink px-2 py-1.5">
        <Line label="School" value={p().school_name} />
        <Line label="School ID" value={p().deped_school_id} />
        <Line label="Grade" value={p().grade_level} />
        <Line label="School year" value={p().school_year} />
      </div>
      <table class="w-full">
        <thead>
          <tr class="border-b border-ink text-left">
            <th class="px-2 py-1 font-semibold">Learning area</th>
            <th class="w-14 border-l border-line px-1 py-1 text-center font-semibold">Final</th>
            <th class="w-20 border-l border-line px-2 py-1 font-semibold">Remarks</th>
          </tr>
        </thead>
        <tbody>
          <For each={p().subjects}>
            {(s) => (
              <tr class="border-b border-line">
                <td class="px-2 py-0.5">{s.subject_name}</td>
                <td class="border-l border-line px-1 py-0.5 text-center font-medium tabular-nums">{s.final_grade ?? ''}</td>
                <td class="border-l border-line px-2 py-0.5">{s.final_grade == null ? '' : s.final_grade >= 75 ? 'Passed' : 'Failed'}</td>
              </tr>
            )}
          </For>
          <tr class="font-semibold">
            <td class="px-2 py-1">General average</td>
            <td class="border-l border-line px-1 py-1 text-center tabular-nums">{p().general_average ?? ''}</td>
            <td class="border-l border-line px-2 py-1">{p().remarks}</td>
          </tr>
        </tbody>
      </table>
      <p class="border-t border-line px-2 py-1 text-muted">Copied from the records of {p().school_name}.</p>
    </section>
  )
}

/** The learner's permanent academic record, one part for each stage, earlier school years first. */
export default function Form137(props) {
  const s = () => props.records.student
  const parts = () =>
    STAGES.map(([name, code, fits]) => ({
      name,
      code,
      prior: (props.records.prior ?? []).filter((p) => fits(p.grade_level_id)),
      years: props.records.years.filter((y) => fits(y.learner.grade_level_id)),
    })).filter((p) => p.years.length || p.prior.length)
  return (
    <For each={parts()}>
      {(part, i) => (
        <article class="sheet panel mx-auto mb-6 max-w-[210mm] p-5 text-sm md:p-8" classList={{ 'break-before-page': i() > 0 }}>
          <header class="mb-4 grid grid-cols-[4rem_1fr_4rem] items-center gap-3 text-center">
            {props.seal()}
            <div>
              <p class="text-xs">Republic of the Philippines</p>
              <p class="text-xs">Department of Education</p>
              <h2 class="mt-1 font-semibold text-balance">Learner's Permanent Academic Record for {part.name}</h2>
              <p class="text-xs text-muted">(Formerly Form 137)</p>
            </div>
            <p class="self-start text-right text-xs text-muted">{part.code}</p>
          </header>
          <section class="mb-4 flex flex-wrap gap-x-6 gap-y-1 border-y border-ink py-2 text-xs">
            <Line label="Last name" value={s().last_name} />
            <Line label="First name" value={s().first_name} />
            <Line label="Name extension" value={s().suffix || 'None'} />
            <Line label="Middle name" value={s().middle_name || 'None'} />
            <Line label="LRN" value={s().lrn} />
            <Line label="Birthdate" value={formatDate(s().birthdate)} />
            <Line label="Sex" value={s().sex === 'female' ? 'Female' : 'Male'} />
            <Line label="Student number" value={s().student_number} />
            <Line label="Previous school" value={s().previous_school} />
          </section>
          <For each={part.prior}>{(record) => <PriorYear record={record} />}</For>
          <For each={part.years}>{(card) => <Year card={card} settings={props.records.school} />}</For>
          <section class="break-inside-avoid">
            <p class="mb-8">
              I certify that this is a true record of <span class="font-semibold">{props.name}</span>, with LRN {s().lrn || '____________'}, as kept by {school().school_name}.
              {' '}Issued {formatDate(props.date)}.{props.purpose ? ` Purpose: ${props.purpose}.` : ''}
            </p>
            {props.signatures()}
          </section>
        </article>
      )}
    </For>
  )
}
