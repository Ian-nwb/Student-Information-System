import { parseCsv } from './academics'

/**
 * Rows of a CSV file, or of the first sheet of an Excel (.xlsx) file. An .xlsx file is a zip
 * of XML files; the browser unzips it, so no spreadsheet library is needed. Dates formatted
 * as dates in Excel come back as 2026-12-11.
 */
export async function readRows(file) {
  if (/\.xls$/i.test(file.name)) throw new Error('This is an old Excel file (.xls). Open it, choose Save As, and pick Excel Workbook (.xlsx) or CSV.')
  if (!/\.xlsx$/i.test(file.name)) return parseCsv((await file.text()).replace(/^﻿/, ''))
  try {
    return await readXlsx(new Uint8Array(await file.arrayBuffer()))
  } catch {
    throw new Error('This Excel file could not be read. Open it, choose Save As, pick CSV UTF-8, and choose that file here.')
  }
}

/** The files inside a zip, by name, read only when asked for. */
function unzip(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  let end = bytes.length - 22
  while (end >= 0 && view.getUint32(end, true) !== 0x06054b50) end--
  if (end < 0) throw new Error('not a zip file')
  const count = view.getUint16(end + 10, true)
  let at = view.getUint32(end + 16, true)
  const files = new Map()
  for (let i = 0; i < count; i++) {
    if (view.getUint32(at, true) !== 0x02014b50) throw new Error('broken zip directory')
    const method = view.getUint16(at + 10, true)
    const size = view.getUint32(at + 20, true)
    const nameLength = view.getUint16(at + 28, true)
    const skip = nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true)
    const local = view.getUint32(at + 42, true)
    const name = new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + nameLength))
    const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true)
    files.set(name, { method, data: bytes.subarray(start, start + size) })
    at += 46 + skip
  }
  return async (name) => {
    const f = files.get(name)
    if (!f) return null
    if (f.method === 0) return new TextDecoder().decode(f.data)
    const stream = new Blob([f.data]).stream().pipeThrough(new DecompressionStream('deflate-raw'))
    return new Response(stream).text()
  }
}

const xml = (text) => (text ? new DOMParser().parseFromString(text, 'application/xml') : null)
const all = (doc, tag) => (doc ? [...doc.getElementsByTagName(tag)] : [])
/** Built-in Excel number formats that show a date. */
const DATE_FORMATS = new Set([14, 15, 16, 17, 22, 45, 46, 47])

function columnIndex(ref) {
  let n = 0
  for (const ch of ref.replace(/[0-9]/g, '')) n = n * 26 + ch.charCodeAt(0) - 64
  return n - 1
}

function excelDate(serial) {
  return new Date(Date.UTC(1899, 11, 30) + Math.round(serial * 86400) * 1000).toISOString().slice(0, 10)
}

async function readXlsx(bytes) {
  const read = unzip(bytes)
  const [workbook, rels, shared, styles] = await Promise.all(['xl/workbook.xml', 'xl/_rels/workbook.xml.rels', 'xl/sharedStrings.xml', 'xl/styles.xml'].map(read).map((p) => p.then(xml)))
  // The first sheet, as the workbook lists them.
  const first = all(workbook, 'sheet')[0]
  const target = all(rels, 'Relationship').find((r) => r.getAttribute('Id') === first?.getAttribute('r:id'))?.getAttribute('Target')
  const path = target ? (target.startsWith('/') ? target.slice(1) : `xl/${target}`) : 'xl/worksheets/sheet1.xml'
  const sheet = xml(await read(path))
  if (!sheet) throw new Error('no sheet')
  const strings = all(shared, 'si').map((si) => all(si, 't').map((t) => t.textContent).join(''))
  // Which cell styles show dates: built-in date formats, or custom ones with day, month or year.
  const custom = new Map(all(styles, 'numFmt').map((f) => [Number(f.getAttribute('numFmtId')), f.getAttribute('formatCode') ?? '']))
  const isDate = (id) => DATE_FORMATS.has(id) || /[dmy]/i.test((custom.get(id) ?? '').replace(/"[^"]*"|\[[^\]]*\]/g, ''))
  const xfs = all(styles?.getElementsByTagName('cellXfs')[0] ?? null, 'xf').map((xf) => isDate(Number(xf.getAttribute('numFmtId'))))
  const rows = []
  for (const row of all(sheet, 'row')) {
    const cells = []
    for (const c of all(row, 'c')) {
      const type = c.getAttribute('t')
      const value = c.getElementsByTagName('v')[0]?.textContent ?? ''
      let text = value
      if (type === 's') text = strings[Number(value)] ?? ''
      else if (type === 'inlineStr') text = all(c, 't').map((t) => t.textContent).join('')
      else if (type === 'b') text = value === '1' ? 'TRUE' : 'FALSE'
      else if (!type || type === 'n') {
        if (value !== '' && xfs[Number(c.getAttribute('s') ?? 0)]) text = excelDate(Number(value))
      }
      cells[c.getAttribute('r') ? columnIndex(c.getAttribute('r')) : cells.length] = text
    }
    const index = Number(row.getAttribute('r') ?? rows.length + 1) - 1
    rows[index] = Array.from(cells, (v) => v ?? '')
  }
  // Blank rows above the data are dropped; a gap inside it stays an empty row.
  return Array.from(rows, (r) => r ?? []).filter((r, i, list) => r.some((v) => v !== '') || list.slice(0, i).some((p) => p?.some((v) => v !== '')))
}
