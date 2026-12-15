import { For } from 'solid-js'
import { createAction, Field, manila, Message } from '../../components/ui'
import { api } from '../../lib/api'
import { offeredStrands } from '../../lib/enrollment'

/** Submits a research paper, or corrects `entry`. */
export default function EntryForm(props) {
  const e = props.entry
  const { busy, error, run } = createAction()
  const year = Number(manila().slice(0, 4)) - (Number(manila().slice(5, 7)) < 6 ? 1 : 0)
  const years = Array.from({ length: 12 }, (_, n) => `${year - n}-${year - n + 1}`)
  if (e && !years.includes(e.school_year)) years.push(e.school_year)
  function submit(event) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    if (!form.get('file').size) form.delete('file')
    run(() => api(e ? `/library/${e.id}` : '/library', { method: e ? 'PUT' : 'POST', form })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Title"><textarea class="input py-2" name="title" rows="2" required minlength="5" maxlength="300" value={e?.title ?? ''} /></Field>
      <Field label="Student authors" hint="Separate names with commas."><textarea class="input py-2" name="authors" rows="2" required minlength="3" maxlength="500" value={e?.authors ?? ''} /></Field>
      <div class="grid grid-cols-2 gap-3">
        <Field label="Strand"><select class="input" name="strand" required><option value="">Choose</option><For each={offeredStrands(e?.strand)}>{(s) => <option selected={s === e?.strand}>{s}</option>}</For></select></Field>
        <Field label="School year"><select class="input" name="school_year" required><For each={years}>{(y) => <option selected={y === (e?.school_year ?? years[0])}>{y}</option>}</For></select></Field>
      </div>
      <Field label="Abstract"><textarea class="input py-2" name="abstract" rows="8" required minlength="50" maxlength="5000" value={e?.abstract ?? ''} /></Field>
      <Field label="Keywords" hint="Separate with commas. Readers can search for them."><input class="input" name="keywords" maxlength="300" value={e?.keywords ?? ''} /></Field>
      <Field label={e ? 'Replace the PDF (optional)' : 'Research paper'} hint="PDF up to 10 MB. Get the authors' consent first, and take out signatures and contact details."><input class="input py-2" type="file" name="file" accept="application/pdf" required={!e} /></Field>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>{props.label ?? 'Submit for review'}</button>
    </form>
  )
}
