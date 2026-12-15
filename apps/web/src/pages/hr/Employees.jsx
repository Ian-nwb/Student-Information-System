import { A } from '@solidjs/router'
import { Plus } from 'lucide-solid'
import { createResource, createSignal, For, Index, Show } from 'solid-js'
import { Async, Badge, createAction, DataTable, DAYS, Drawer, Field, formatDate, hhmm, manila, Message, PageHeader, peso, toCentavos } from '../../components/ui'
import { api } from '../../lib/api'
import { me } from '../../lib/session'

const TYPES = { full_time: 'Full-time', part_time: 'Part-time' }
const BASES = { monthly: 'Monthly', hourly: 'Hourly' }
const WEEK = [...DAYS, 'Sunday']
const NUMBERS = [['sss_number', 'SSS number'], ['philhealth_number', 'PhilHealth number'], ['pagibig_number', 'Pag-IBIG number'], ['tin', 'TIN'], ['bank_account', 'Bank account for payroll']]
const rate = (e) => `${peso(e.rate_centavos)} ${e.pay_basis === 'hourly' ? 'per hour' : 'per month'}`
const amount = (centavos) => (centavos == null ? '' : (centavos / 100).toFixed(2))
/** "Mon to Fri 08:00 to 17:00", one part for each set of days with the same hours. */
function hoursText(shifts) {
  if (!shifts.length) return 'Rest days only'
  const groups = []
  for (const s of [...shifts].sort((a, b) => a.day - b.day)) {
    const time = `${hhmm(s.starts_at)} to ${hhmm(s.ends_at)}`
    const last = groups.at(-1)
    if (last && last.time === time && last.to === s.day - 1) last.to = s.day
    else groups.push({ from: s.day, to: s.day, time })
  }
  const day = (d) => WEEK[d - 1].slice(0, 3)
  return groups.map((g) => `${day(g.from)}${g.to > g.from ? ` to ${day(g.to)}` : ''} ${g.time}`).join(', ')
}

function Section(props) {
  return (
    <fieldset class="min-w-0 space-y-4 border-t border-line pt-4">
      <legend class="sr-only">{props.title}</legend>
      <h3 class="font-semibold" aria-hidden="true">{props.title}</h3>
      {props.children}
    </fieldset>
  )
}

// Tax-free up to the limits in the payroll tables.
const TAX_FREE = [['rice', 'Rice'], ['clothing', 'Uniform and clothing'], ['laundry', 'Laundry'], ['medical', 'Medical, for dependents']]

function EmployeeForm(props) {
  const e = props.employee
  const own = e?.user_id === me().id
  const { busy, error, run } = createAction()
  const [basis, setBasis] = createSignal(e?.pay_basis ?? 'monthly')
  // A new employee starts with office hours, Monday to Friday.
  const hours = WEEK.map((_, i) => {
    const s = e ? e.shifts.find((s) => s.day === i + 1) : i < 5 && { starts_at: '08:00', ends_at: '17:00' }
    return s ? [hhmm(s.starts_at), hhmm(s.ends_at)] : ['', '']
  })

  function submit(ev) {
    ev.preventDefault()
    const form = new FormData(ev.currentTarget)
    const f = Object.fromEntries(form)
    const pay = toCentavos(f.rate)
    const allowances = Object.fromEntries(['allowance', ...TAX_FREE.map(([k]) => k)].map((k) => [`${k}_centavos`, toCentavos(f[k] || '0')]))
    if ([pay, ...Object.values(allowances)].some(Number.isNaN)) return run(() => Promise.reject(new Error('Enter the pay as a number, for example 28000 or 350.50')))
    const starts = form.getAll('starts_at')
    const ends = form.getAll('ends_at')
    const half = WEEK.find((_, i) => !starts[i] !== !ends[i])
    if (half) return run(() => Promise.reject(new Error(`Enter both times for ${half}, or leave both blank`)))
    const body = {
      ...Object.fromEntries(['employee_number', 'position', 'department', 'employment_type', 'pay_basis', 'hired_on', ...NUMBERS.map(([k]) => k)].map((k) => [k, f[k]])),
      rate_centavos: pay,
      ...allowances,
      separated_on: f.separated_on || null,
      break_starts_at: f.break_starts_at || null,
      break_ends_at: f.break_ends_at || null,
      shifts: WEEK.map((_, i) => ({ day: i + 1, starts_at: starts[i], ends_at: ends[i] })).filter((s) => s.starts_at),
      schedule_from: f.schedule_from || null,
    }
    run(() => (e ? api(`/hr/employees/${e.id}`, { method: 'PUT', body }) : api('/hr/employees', { method: 'POST', body: { ...body, user_id: Number(f.user_id) } }))).then((ok) => ok && props.onSaved())
  }

  return (
    <form class="space-y-5" onSubmit={submit}>
      <Show when={own}><Message>This is your own record. Another HR user or the Owner has to change it.</Message></Show>
      <fieldset class="min-w-0 space-y-5" disabled={own}>
        <legend class="sr-only">Employee</legend>
        <Show when={!e} fallback={<p class="font-medium">{e.full_name}<span class="block text-sm font-normal text-muted">{e.email}</span><A href={`/hr/employees/${e.id}/leave`} class="text-sm font-normal underline underline-offset-2">Leave credits and history</A></p>}>
          <Field label="Staff account" hint="Accounts are created under Users. Those with an employee record are not listed.">
            <select class="input" name="user_id" required>
              <option value="">Choose</option>
              <For each={props.candidates}>{(c) => <option value={c.user_id} disabled={c.user_id === me().id}>{c.full_name} ({c.roles})</option>}</For>
            </select>
          </Field>
        </Show>
        <div class="grid grid-cols-2 gap-3">
          <Field label="Employee number"><input class="input font-mono" name="employee_number" required maxlength="20" value={e?.employee_number ?? ''} /></Field>
          <Field label="Employment">
            <select class="input" name="employment_type">
              <For each={Object.entries(TYPES)}>{([v, l]) => <option value={v} selected={v === e?.employment_type}>{l}</option>}</For>
            </select>
          </Field>
          <Field label="Position"><input class="input" name="position" required minlength="2" maxlength="80" value={e?.position ?? ''} /></Field>
          <Field label="Department">
            <input class="input" name="department" required minlength="2" maxlength="80" list="departments" value={e?.department ?? ''} />
            <datalist id="departments"><For each={props.departments}>{(d) => <option value={d} />}</For></datalist>
          </Field>
          <Field label="Hired on"><input class="input" type="date" name="hired_on" required value={e?.hired_on ?? ''} /></Field>
          <Field label="Last day" hint="Blank while employed."><input class="input" type="date" name="separated_on" value={e?.separated_on ?? ''} /></Field>
        </div>

        <Section title="Work schedule">
          <p class="text-sm text-muted">Leave both times blank on a rest day. An end earlier than the start is the next morning, as for a night guard on 22:00 to 06:00; the shift belongs to the day it starts.</p>
          <div class="space-y-2">
            <Index each={WEEK}>
              {(name, i) => (
                <div class="grid grid-cols-2 items-center gap-2 text-sm sm:grid-cols-[6rem_1fr_1fr]">
                  <span class="col-span-2 sm:col-span-1">{name()}</span>
                  <input class="input" type="time" name="starts_at" aria-label={`${name()} start`} value={hours[i][0]} />
                  <input class="input" type="time" name="ends_at" aria-label={`${name()} end`} value={hours[i][1]} />
                </div>
              )}
            </Index>
            <div class="grid grid-cols-2 items-center gap-2 text-sm sm:grid-cols-[6rem_1fr_1fr]">
              <span class="col-span-2 sm:col-span-1">Unpaid break</span>
              <input class="input" type="time" name="break_starts_at" aria-label="Break start" value={e ? (e.break_starts_at ? hhmm(e.break_starts_at) : '') : '12:00'} />
              <input class="input" type="time" name="break_ends_at" aria-label="Break end" value={e ? (e.break_ends_at ? hhmm(e.break_ends_at) : '') : '13:00'} />
            </div>
          </div>
          <Show when={e}>
            <Field label="A changed schedule takes effect on" hint="Days before keep the earlier schedule, so their lates and absences stay as they were. To correct a mistake from the start, choose the hiring date.">
              <input class="input sm:w-48" type="date" name="schedule_from" value={manila()} />
            </Field>
            <Show when={e.schedules?.length > 1}>
              <div class="text-sm">
                <h4 class="mb-1 font-medium">Schedules</h4>
                <ul class="space-y-1 text-muted">
                  <For each={[...e.schedules].reverse()}>{(s) => <li><span class="text-ink">From {formatDate(s.starts_on)}:</span> {hoursText(s.shifts)}</li>}</For>
                </ul>
              </div>
            </Show>
          </Show>
        </Section>

        <Section title="Pay">
          <div class="grid grid-cols-2 gap-3">
            <Field label="Paid">
              <select class="input" name="pay_basis" onChange={(ev) => setBasis(ev.currentTarget.value)}>
                <For each={Object.entries(BASES)}>{([v, l]) => <option value={v} selected={v === basis()}>{l}</option>}</For>
              </select>
            </Field>
            <Field label={basis() === 'hourly' ? 'Rate per hour (PHP)' : 'Basic pay per month (PHP)'}>
              <input class="input tabular-nums" name="rate" inputmode="decimal" required value={amount(e?.rate_centavos)} />
            </Field>
          </div>
          <h4 class="text-sm font-medium">Allowances per month (PHP)</h4>
          <div class="grid grid-cols-2 gap-3">
            <For each={TAX_FREE}>
              {([key, label]) => <Field label={label}><input class="input tabular-nums" name={key} inputmode="decimal" value={amount(e?.[`${key}_centavos`])} /></Field>}
            </For>
          </div>
          <p class="text-sm text-muted">These four are tax-free up to the limits in Contribution and tax tables.</p>
          <Field label="Other allowances" hint="Transport, communication and the like. Taxed in full."><input class="input tabular-nums" name="allowance" inputmode="decimal" value={amount(e?.allowance_centavos)} /></Field>
        </Section>

        <Section title="Government numbers and bank">
          <div class="grid grid-cols-2 gap-3">
            <For each={NUMBERS}>
              {([key, label]) => <Field label={label}><input class="input font-mono" name={key} maxlength={key === 'bank_account' ? 80 : 30} value={e?.[key] ?? ''} /></Field>}
            </For>
          </div>
        </Section>
      </fieldset>
      <Message tone="danger">{error()}</Message>
      <Show when={!own}><button class="btn btn-primary" disabled={busy()}>{e ? 'Save changes' : 'Add employee'}</button></Show>
    </form>
  )
}

export default function Employees() {
  const [data, { refetch }] = createResource(() => api('/hr/employees'))
  const [q, setQ] = createSignal('')
  const [editing, setEditing] = createSignal(null) // null: closed, {employee}: open
  const matches = (e) => `${e.full_name} ${e.employee_number} ${e.position} ${e.department}`.toLowerCase().includes(q().trim().toLowerCase())
  const left = (e) => e.separated_on && e.separated_on < manila()
  const status = (e) => <Badge tone={left(e) ? undefined : 'ok'}>{left(e) ? 'Separated' : 'Active'}</Badge>
  const departments = () => [...new Set((data.latest?.rows ?? []).map((e) => e.department))].sort()
  return (
    <>
      <PageHeader title="Employees">
        <button class="btn btn-primary" onClick={() => setEditing({})}><Plus size={16} /> New employee</button>
      </PageHeader>
      <Show when={data.latest?.rows.length > 0 && data.latest.candidates.length > 0}>
        <p class="mb-3 text-sm text-muted">{data.latest.candidates.length} staff {data.latest.candidates.length === 1 ? 'account has' : 'accounts have'} no employee record and cannot time in.</p>
      </Show>
      <input class="input mb-3 sm:max-w-sm" type="search" placeholder="Name, number, position or department" aria-label="Search employees" onInput={(e) => setQ(e.currentTarget.value)} />
      <Async resource={data} refetch={refetch} rows={(d) => d.rows.filter(matches)} empty={q() ? 'No employees match.' : 'No employee records yet. Add one for each staff account.'}>
        {(rows) => (
          <DataTable
            csv="employees"
            rows={rows()}
            onSelect={(employee) => setEditing({ employee })}
            columns={[
              { label: 'No.', cell: (e) => <span class="font-mono whitespace-nowrap">{e.employee_number}</span> },
              { label: 'Name', cell: (e) => <span class="font-medium">{e.full_name}</span> },
              { label: 'Position', cell: (e) => <>{e.position}<span class="block text-xs text-muted">{e.department}</span></> },
              { label: 'Employment', cell: (e) => TYPES[e.employment_type] },
              { label: 'Basic pay', cell: (e) => <span class="whitespace-nowrap">{rate(e)}</span> },
              { label: 'Status', cell: status },
            ]}
            mobile={(e) => (
              <>
                <span class="flex items-start justify-between gap-3"><span class="font-medium">{e.full_name}</span>{status(e)}</span>
                <span class="block text-sm text-muted">{e.position}, {e.department}</span>
              </>
            )}
          />
        )}
      </Async>
      <Drawer open={!!editing()} onClose={() => setEditing(null)} title={editing()?.employee ? 'Employee record' : 'New employee'}>
        <EmployeeForm employee={editing().employee} candidates={data.latest?.candidates ?? []} departments={departments()} onSaved={() => { refetch(); setEditing(null) }} />
      </Drawer>
    </>
  )
}
