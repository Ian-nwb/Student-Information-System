export const SHEET_STATUSES = {
  not_started: 'Not started',
  draft: 'In progress',
  submitted: 'Submitted',
  locked: 'Locked',
  released: 'Released',
}

export const sheetTone = (s) => ({ released: 'ok', submitted: 'warn' })[s]

export const GRADING_GROUPS = {
  languages: 'Languages, Araling Panlipunan, EsP (30/50/20)',
  math_science: 'Mathematics and Science (40/40/20)',
  mapeh_tle: 'MAPEH, EPP and TLE (20/60/20)',
  shs_core: 'Senior High core (25/50/25)',
  shs_applied: 'Senior High academic track (25/45/30)',
  shs_research: 'Senior High research or immersion (35/40/25)',
  shs_tvl: 'Senior High TVL or sports and arts (20/60/20)',
}

export const ATTENDANCE = { present: 'Present', late: 'Late', absent: 'Absent', excused: 'Excused' }

export const quarterName = (q) => `Quarter ${q}`

/** The server computes the stored grade; this mirrors it so teachers see results while typing. */
const divRound = (a, b) => Math.floor((2 * a + b) / (2 * b))
export function initialGrade(scores, max, weights) {
  return [0, 1, 2].reduce((sum, i) => sum + divRound(divRound(scores[i] * 10000, max[i]) * weights[i], 100), 0)
}
export const transmute = (ig) => (ig >= 6000 ? 75 + Math.floor((ig - 6000) / 160) : 60 + Math.floor(ig / 400))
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
