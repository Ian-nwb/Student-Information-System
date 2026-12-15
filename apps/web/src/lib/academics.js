export const SHEET_STATUSES = {
  not_started: 'Not started',
  draft: 'In progress',
  submitted: 'Submitted',
  locked: 'Locked',
  released: 'Released',
}

export const sheetTone = (s) => ({ released: 'ok', submitted: 'warn' })[s]

export const GRADING_GROUPS = {
  languages: 'Languages, Araling Panlipunan, EsP',
  math_science: 'Mathematics and Science',
  mapeh_tle: 'MAPEH, EPP and TLE',
  shs_core: 'Senior High core',
  shs_applied: 'Senior High academic track',
  shs_research: 'Senior High research or immersion',
  shs_tvl: 'Senior High TVL or sports and arts',
}

export const ATTENDANCE = { present: 'Present', late: 'Late', absent: 'Absent', excused: 'Excused' }

/** How a school year is graded, by its number of grading periods. */
export const PERIODS = { 4: 'Four quarters', 3: 'Three terms', 2: 'Two semesters' }
const PERIOD = { 4: 'Quarter', 3: 'Term', 2: 'Semester' }
export const periodWord = (periods) => PERIOD[periods] ?? PERIOD[4]
export const periodName = (periods, n) => `${periodWord(periods)} ${n}`
export const periodList = (periods) => Array.from({ length: periods }, (_, i) => i + 1)
/** The part of the year a Senior High subject runs: a semester, or a term. */
export const partName = (periods, n) => `${periods === 3 ? 'Term' : 'Semester'} ${n}`
export const partList = (periods) => (periods === 3 ? [1, 2, 3] : [1, 2])

/**
 * The grading period a date falls in, or the nearest one outside the school year. Uses the
 * start days the school set, or else equal parts of the year.
 */
export function periodOn(year, today) {
  const starts = year.period_starts ?? []
  if (starts.length === year.periods - 1) return 1 + starts.filter((d) => d <= today).length
  const at = (d) => Date.parse(`${d}T00:00:00Z`)
  const part = (at(today) - at(year.starts_on)) / (at(year.ends_on) - at(year.starts_on))
  return Math.min(year.periods, Math.max(1, Math.floor(part * year.periods) + 1))
}

/** The server computes the stored grade; this mirrors it so teachers see results while typing. */
const divRound = (a, b) => Math.floor((2 * a + b) / (2 * b))
export function initialGrade(scores, max, weights) {
  return [0, 1, 2].reduce((sum, i) => sum + divRound(divRound(scores[i] * 10000, max[i]) * weights[i], 100), 0)
}
export const transmute = (ig, passing) =>
  ig >= passing ? 75 + Math.floor(((ig - passing) * 25) / (10000 - passing)) : 60 + Math.floor((ig * 15) / passing)
export const hundredths = (n) => (n / 100).toFixed(2)

export const DESCRIPTORS = [
  [90, 'Outstanding'],
  [85, 'Very Satisfactory'],
  [80, 'Satisfactory'],
  [75, 'Fairly Satisfactory'],
  [0, 'Did Not Meet Expectations'],
]
export const descriptor = (g) => DESCRIPTORS.find(([min]) => g >= min)[1]

/** Rows of a CSV file. Handles quoted fields with commas, doubled quotes and line breaks. */
export function parseCsv(text) {
  const rows = [[]]
  let field = ''
  let quoted = false
  for (let i = 0; i < text.length; i++) {
    const c = text[i]
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') field += text[++i]
      else if (c === '"') quoted = false
      else field += c
    } else if (c === '"') quoted = true
    else if (c === ',') rows.at(-1).push(field), (field = '')
    else if (c === '\n' || c === '\r') {
      if (c === '\r' && text[i + 1] === '\n') i++
      rows.at(-1).push(field)
      field = ''
      rows.push([])
    } else field += c
  }
  rows.at(-1).push(field)
  return rows.filter((r) => r.some((f) => f.trim() !== ''))
}

/** How Nursery and Kinder learners are rated on each skill. */
export const RATINGS = { B: 'Beginning', D: 'Developing', C: 'Consistent' }

/** Skills in order, under the area each belongs to: [[area, skills]]. */
export function byArea(skills) {
  const areas = new Map()
  for (const s of skills) areas.set(s.area, [...(areas.get(s.area) ?? []), s])
  return [...areas]
}
