import { A } from '@solidjs/router'
import { Download, Upload } from 'lucide-solid'
import { createSignal, onCleanup, Show } from 'solid-js'
import Loading from '../components/Loading'
import { Badge, createAction, Field, formatDate, Message, PageHeader } from '../components/ui'
import { api } from '../lib/api'
import { loadMe, loadSchool, school } from '../lib/session'

const size = (bytes) => (bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(1)} GB` : `${Math.max(0.1, bytes / 1024 ** 2).toFixed(1)} MB`)

/** Covers the page while the database is saved or restored, with how far it has got. */
function BusyScreen(props) {
  return (
    <div class="fixed inset-0 z-50 flex items-center justify-center bg-canvas/95 p-6" role="alertdialog" aria-modal="true" aria-labelledby="busy-title">
      <div class="w-full max-w-sm text-center">
        <Loading />
        <h2 id="busy-title" class="text-lg font-semibold">{props.title}</h2>
        <p class="mt-1 text-sm text-muted" aria-live="polite">{props.detail}</p>
        <Show when={props.percent != null}>
          <div class="mt-4 h-1.5 overflow-hidden rounded-sm bg-line" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(props.percent)}>
            <div class="h-full bg-accent transition-[width]" style={{ width: `${props.percent}%` }} />
          </div>
        </Show>
        <p class="mt-4 text-sm text-muted">Keep this tab open until it finishes.</p>
      </div>
    </div>
  )
}

/** Sends the file and reports how much has gone up. Resolves to the server's reply. */
function send(file, onProgress, onSent) {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest()
    xhr.open('POST', '/api/database/restore')
    xhr.setRequestHeader('Content-Type', 'application/octet-stream')
    xhr.upload.onprogress = (e) => e.lengthComputable && onProgress(e.loaded / e.total)
    xhr.upload.onload = onSent
    xhr.onload = () => {
      let data = null
      try {
        data = JSON.parse(xhr.responseText)
      } catch {
        // An empty or non-JSON reply.
      }
      if (xhr.status === 200) resolve(data)
      else reject(new Error(data?.error || 'The backup could not be restored. Nothing was changed.'))
    }
    xhr.onerror = () => reject(new Error('The connection was lost. If the upload had finished, the restore may still complete; reload this page in a few minutes to check.'))
    xhr.send(file)
  })
}

export default function Backup() {
  const [busy, setBusy] = createSignal(null) // { title, detail, percent }
  const [error, setError] = createSignal('')
  const [restored, setRestored] = createSignal(null)
  const [file, setFile] = createSignal(null)
  const [sure, setSure] = createSignal(false)
  const maintenance = createAction()
  let picker

  // Closing the tab mid-way would lose the download, or leave the upload unfinished.
  const warn = (e) => busy() && e.preventDefault()
  window.addEventListener('beforeunload', warn)
  onCleanup(() => window.removeEventListener('beforeunload', warn))

  async function download() {
    setError('')
    setBusy({ title: 'Preparing the backup', detail: 'Copying every record. A large school can take a few minutes.' })
    try {
      const res = await fetch('/api/database/export')
      if (!res.ok) throw new Error((await res.json().catch(() => null))?.error || 'The backup could not be made')
      const total = Number(res.headers.get('content-length')) || 0
      const name = res.headers.get('content-disposition')?.match(/filename="?([^";]+)/)?.[1] ?? 'sis-backup.gz'
      const reader = res.body.getReader()
      const parts = []
      let got = 0
      for (;;) {
        const { done, value } = await reader.read()
        if (done) break
        parts.push(value)
        got += value.length
        setBusy({ title: 'Downloading the backup', detail: total ? `${size(got)} of ${size(total)}` : size(got), percent: total ? (got / total) * 100 : null })
      }
      const link = document.createElement('a')
      link.href = URL.createObjectURL(new Blob(parts, { type: 'application/gzip' }))
      link.download = name
      link.click()
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000)
    } catch (e) {
      setError(e.message === 'Failed to fetch' ? 'The server could not be reached. Check your connection and try again.' : e.message)
    } finally {
      setBusy(null)
    }
  }

  async function restore(e) {
    e.preventDefault()
    const chosen = file()
    if (!chosen || !sure()) return
    if (!confirm(`Replace every record with the backup in ${chosen.name}? Everything entered since that backup is lost.`)) return
    setError('')
    setRestored(null)
    setBusy({ title: 'Uploading the backup', detail: `0 of ${size(chosen.size)}`, percent: 0 })
    try {
      const reply = await send(
        chosen,
        (part) => setBusy({ title: 'Uploading the backup', detail: `${size(part * chosen.size)} of ${size(chosen.size)}`, percent: part * 100 }),
        () => setBusy({ title: 'Restoring the records', detail: 'Checking the file, then replacing every record. Everyone else sees the maintenance page meanwhile.' }),
      )
      setRestored(reply)
      setFile(null)
      setSure(false)
      picker.value = ''
      await loadSchool()
      // The accounts are now the backup's, so this one may no longer exist.
      await loadMe()
    } catch (err) {
      setError(err.message)
    } finally {
      setBusy(null)
    }
  }

  const turnOff = () => maintenance.run(async () => {
    await api('/settings/maintenance', { method: 'PUT', body: { on: false, message: school().maintenance_message } })
    await loadSchool()
    setRestored(null)
  })

  return (
    <>
      <Show when={busy()}>{(b) => <BusyScreen {...b()} />}</Show>
      <PageHeader title="Backup and restore">
        <A href="/maintenance" class="flex items-center gap-2 text-sm text-muted hover:text-ink">
          Maintenance mode <Badge tone={school().maintenance_on ? 'danger' : 'ok'}>{school().maintenance_on ? 'On' : 'Off'}</Badge>
        </A>
      </PageHeader>
      <div class="max-w-2xl space-y-4">
        <Message tone="danger">{error()}</Message>

        <Show when={restored()}>
          <div class="panel space-y-3 border-ok p-4" role="status">
            <h2 class="font-semibold text-ok">Backup restored</h2>
            <p class="text-sm">
              The records are now as they were on {formatDate(restored().created_at.slice(0, 10))}. Maintenance mode is on, so only Superadmins can sign in.
              Look over the school's records, then turn it off to let everyone back in.
            </p>
            <Message tone="danger">{maintenance.error()}</Message>
            <button type="button" class="btn btn-primary" disabled={maintenance.busy()} onClick={turnOff}>Turn off maintenance mode</button>
          </div>
        </Show>

        <section class="panel space-y-3 p-4">
          <h2 class="font-semibold">Download a backup</h2>
          <p class="text-sm text-muted">
            One file with every record: students, grades, payments, payroll, accounts and the files kept in the database.
            Files kept in Cloudinary stay there; the backup keeps the links to them. The file includes password hashes and personal data, so store it where only you can open it.
          </p>
          <button type="button" class="btn btn-primary" disabled={!!busy()} onClick={download}><Download size={16} /> Download a backup</button>
        </section>

        <form class="panel space-y-4 p-4" onSubmit={restore}>
          <div>
            <h2 class="font-semibold">Restore a backup</h2>
            <p class="mt-1 text-sm text-muted">
              Replaces every record with the ones in the file. It is all or nothing: if the file is damaged or from another version of the system, nothing changes.
              While it runs, everyone else sees the maintenance page, and maintenance mode stays on afterwards until you turn it off.
              Accounts and passwords become the backup's, so you may have to sign in again.
            </p>
          </div>
          <Field label="Backup file" hint="A .gz file downloaded from this page.">
            <input ref={picker} class="input" type="file" accept=".gz,application/gzip" disabled={!!busy()} onChange={(e) => setFile(e.currentTarget.files[0] ?? null)} />
          </Field>
          <label class="flex gap-3 text-sm">
            <input type="checkbox" class="mt-0.5 size-4 accent-accent" checked={sure()} onChange={(e) => setSure(e.currentTarget.checked)} />
            <span>I understand that everything entered after this backup was made will be lost.</span>
          </label>
          <button class="btn btn-danger" disabled={!!busy() || !file() || !sure()}><Upload size={16} /> Restore this backup</button>
        </form>
      </div>
    </>
  )
}
