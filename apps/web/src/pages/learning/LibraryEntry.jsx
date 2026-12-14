import { A, useNavigate, useParams } from '@solidjs/router'
import { BookOpen, ChevronLeft } from 'lucide-solid'
import { createResource, createSignal, For, Show } from 'solid-js'
import { Badge, createAction, Drawer, Field, Message, when } from '../../components/ui'
import { api } from '../../lib/api'
import { LIBRARY_STATUSES, libraryTone } from '../../lib/learning'
import { can, me } from '../../lib/session'
import EntryForm from './EntryForm'
import Loading from '../../components/Loading'

export default function LibraryEntry() {
  const params = useParams()
  const navigate = useNavigate()
  const [entry, { refetch }] = createResource(() => params.id, (id) => api(`/library/${id}`))
  const [drawer, setDrawer] = createSignal('') // 'edit' | 'returned' | 'unpublished'
  const { busy, error, run } = createAction()
  const manages = can('library.manage')
  const e = () => entry.latest
  const own = () => e().submitted_by_id === me().id
  const decide = (status, reason = '') => run(() => api(`/library/${params.id}/status`, { method: 'POST', body: { status, reason } })).then((ok) => ok && (setDrawer(''), refetch()))
  const remove = () => confirm('Remove this entry and its PDF for good?') && run(() => api(`/library/${params.id}`, { method: 'DELETE' })).then((ok) => ok && navigate('/library'))
  return (
    <div class="max-w-3xl">
      <A href="/library" class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm text-muted md:min-h-0"><ChevronLeft size={16} /> E-library</A>
      <Show when={!entry.error} fallback={<p class="panel p-4 text-danger" role="alert">{entry.error.message}</p>}>
        <Show when={e()} fallback={<Loading />}>
          <h1 class="text-xl font-semibold">{e().title}</h1>
          <p class="mt-1 text-muted">{e().authors}</p>
          <div class="my-4 flex flex-wrap gap-2">
            <a class="btn btn-primary" href={`/api/library/${params.id}/file`} target="_blank" rel="noopener"><BookOpen size={16} /> Read PDF</a>
            <Show when={manages || (own() && e().status === 'returned')}><button class="btn" onClick={() => setDrawer('edit')}>{manages ? 'Edit details' : 'Correct and submit again'}</button></Show>
            <Show when={manages && ['submitted', 'unpublished'].includes(e().status)}><button class="btn" disabled={busy()} onClick={() => decide('published')}>Publish</button></Show>
            <Show when={manages && e().status === 'submitted'}><button class="btn" onClick={() => setDrawer('returned')}>Return</button></Show>
            <Show when={manages && e().status === 'published'}><button class="btn" onClick={() => setDrawer('unpublished')}>Unpublish</button></Show>
            <Show when={manages}><button class="btn btn-danger" disabled={busy()} onClick={remove}>Remove</button></Show>
          </div>
          <div class="mb-4 space-y-2 empty:hidden">
            <Message tone="danger">{error()}</Message>
            <Show when={(manages || own()) && e().reason}><Message tone="danger">{LIBRARY_STATUSES[e().status]}: {e().reason}</Message></Show>
          </div>
          <dl class="panel divide-y divide-line text-sm">
            <For each={[
              ['Strand', e().strand],
              ['School year', e().school_year],
              ['Keywords', e().keywords || 'None'],
              ['Submitted by', `${e().submitted_by}, ${when(e().submitted_at)}`],
              ...(manages || own() ? [['Status', <Badge tone={libraryTone(e().status)}>{LIBRARY_STATUSES[e().status]}</Badge>]] : []),
            ]}>
              {([label, value]) => <div class="grid grid-cols-[7rem_1fr] gap-3 px-4 py-2"><dt class="text-muted">{label}</dt><dd>{value}</dd></div>}
            </For>
          </dl>
          <h2 class="mt-5 mb-1 font-semibold">Abstract</h2>
          <p class="max-w-prose whitespace-pre-line">{e().abstract}</p>
          <Drawer open={!!drawer()} onClose={() => setDrawer('')} title={{ edit: 'Edit details', returned: 'Return to the submitter', unpublished: 'Unpublish' }[drawer()] ?? ''}>
            <Show when={drawer() === 'edit'} fallback={
              <form class="space-y-4" onSubmit={(ev) => { ev.preventDefault(); decide(drawer(), new FormData(ev.currentTarget).get('reason')) }}>
                <Field label="Reason" hint={`${e().submitted_by} sees this.`}><textarea class="input py-2" name="reason" rows="4" required maxlength="500" /></Field>
                <Message tone="danger">{error()}</Message>
                <button class="btn btn-primary" disabled={busy()}>{drawer() === 'returned' ? 'Return' : 'Unpublish'}</button>
              </form>
            }>
              <EntryForm entry={e()} label={manages ? 'Save' : undefined} onDone={() => { setDrawer(''); refetch() }} />
            </Show>
          </Drawer>
        </Show>
      </Show>
    </div>
  )
}
