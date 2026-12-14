import { createRoot } from 'solid-js'

/** The text a table cell shows. Buttons are left out, and second lines follow a comma. */
function textOf(node) {
  if (node == null || typeof node === 'boolean') return ''
  if (typeof node === 'function') return textOf(node())
  if (Array.isArray(node)) return node.map(textOf).join('')
  if (!(node instanceof Node)) return String(node)
  if (node.nodeType !== Node.ELEMENT_NODE) return node.nodeValue ?? ''
  if (node.matches('button, .btn')) return ''
  const text = [...node.childNodes].map(textOf).join('')
  return node.classList.contains('block') && text ? `, ${text}` : text
}

/** What a table cell shows, as text. `owner` is the component the cell belongs to. */
export const cellText = (column, row, owner) => createRoot((dispose) => {
  const text = column.csv ? String(column.csv(row) ?? '') : textOf(column.cell(row))
  dispose()
  return text.replace(/^, /, '').trim()
}, owner)

function field(value) {
  let text = String(value).replace(/^, /, '').trim()
  // Amounts become plain numbers so a spreadsheet can add them.
  if (/^-?₱[\d,]+(\.\d+)?$/.test(text)) text = text.replace(/[₱,]/g, '')
  // Names and notes are typed by users. This keeps a spreadsheet from running one as a formula.
  if (/^[=+\-@\t\r]/.test(text) && Number.isNaN(Number(text))) text = `'${text}`
  return /[",\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text
}

/** Rows as the table shows them, one line each. A column can give its own `csv` value. */
export function toCsv(columns, rows, owner) {
  const shown = columns.filter((c) => typeof c.label === 'string' && c.label)
  const line = (row) => createRoot((dispose) => {
    const text = shown.map((c) => field(c.csv ? c.csv(row) ?? '' : textOf(c.cell(row)))).join(',')
    dispose()
    return text
  }, owner)
  return [shown.map((c) => field(c.label)).join(','), ...rows.map(line)].join('\r\n')
}

export function download(name, text) {
  // The mark at the start makes Excel read accented names correctly.
  const url = URL.createObjectURL(new Blob(['﻿', text], { type: 'text/csv' }))
  const link = Object.assign(document.createElement('a'), { href: url, download: `${name}.csv` })
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}

const MOST_PAGES = 200

/** Every row of a paged list. `load(page)` returns { rows, total }. */
// shortcut: one request per page, up to 200 pages. Export on the server if a list outgrows that.
export async function allRows(load) {
  const rows = []
  let total = 0
  for (let page = 1; page <= MOST_PAGES; page++) {
    const part = await load(page)
    rows.push(...part.rows)
    total = part.total
    if (!part.rows.length || rows.length >= total) break
  }
  return { rows, cut: rows.length < total }
}
