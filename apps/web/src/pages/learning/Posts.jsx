import { ExternalLink, FileDown } from 'lucide-solid'
import { createSignal, For, Show } from 'solid-js'
import { createAction, Drawer, Field, Message, when } from '../../components/ui'
import { api } from '../../lib/api'
import { school } from '../../lib/session'

const FILE_TYPES = '.pdf,.jpg,.jpeg,.png,.docx,.pptx,.xlsx'

const GROUPS = [
  ['families', 'Families', 'Parents and guardians of learners enrolled this school year'],
  ['students', 'Students', 'Learners enrolled this school year'],
  ['staff', 'Staff', 'Everyone with a staff account'],
]
const names = (to) => GROUPS.filter(([key]) => to.includes(key)).map(([, name]) => name.toLowerCase()).join(' and ')

/** Who a school announcement is also emailed to. `grades` is the list of grade levels offered. */
function EmailChoice(props) {
  const [to, setTo] = createSignal([])
  const learners = () => to().some((g) => g !== 'staff')
  const toggle = (key, on) => setTo(on ? [...to(), key] : to().filter((g) => g !== key))
  return (
    <fieldset class="border-t border-line pt-4" disabled={!school()?.can_email}>
      <legend class="mb-1 text-sm font-medium">Also send by email (optional)</legend>
      <Show when={school()?.can_email} fallback={<p class="text-sm text-muted">Email is not set up yet. IT fills in the email settings first.</p>}>
        <For each={GROUPS}>
          {([key, name, hint]) => (
            <label class="flex min-h-11 items-start gap-3 py-1 md:min-h-0">
              <input type="checkbox" name="email_to" value={key} class="mt-1 size-4 shrink-0 accent-accent" onChange={(e) => toggle(key, e.currentTarget.checked)} />
              <span>{name}<span class="block text-sm text-muted">{hint}</span></span>
            </label>
          )}
        </For>
        <Show when={learners() && props.grades?.length}>
          <p class="mt-3 text-sm font-medium">Grade levels</p>
          <p class="text-sm text-muted">For families and students. Leave all unticked to send to every grade level.</p>
          <div class="mt-1 grid grid-cols-2 gap-x-4 sm:grid-cols-3">
            <For each={props.grades}>
              {(g) => (
                <label class="flex min-h-11 items-center gap-2 text-sm md:min-h-8">
                  <input type="checkbox" name="email_grades" value={g.id} class="size-4 accent-accent" />
                  {g.name}
                </label>
              )}
            </For>
          </div>
        </Show>
        <Show when={to().length}><p class="mt-3 text-sm text-muted">An email cannot be taken back once sent. Each address gets one copy.</p></Show>
      </Show>
    </fieldset>
  )
}

/** How far the email of a school announcement got. Shown to those who post. */
function EmailStatus(props) {
  const p = () => props.post
  const grades = () => p().email_grades.map((id) => props.grades?.find((g) => g.id === id)?.name).filter(Boolean).join(', ')
  return (
    <Show when={p().email_to.length}>
      <p class="mt-1 text-sm text-muted">
        Emailed to {names(p().email_to)}{grades() ? ` (${grades()})` : ''}:{' '}
        {p().email_done ? `${p().email_sent} of ${p().email_total} addresses reached` : `sending, ${p().email_sent} of ${p().email_total} so far`}
      </p>
    </Show>
  )
}

/** Adds a post to `path`, or edits `post`. The file of a post cannot be swapped; post it again instead. */
function PostForm(props) {
  const { busy, error, run } = createAction()
  function submit(e) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    if (props.post) return run(() => api(`/lms/posts/${props.post.id}`, { method: 'PUT', body: Object.fromEntries(form) })).then((ok) => ok && props.onDone())
    const file = form.get('file')
    if (file.size) form.append('file_name', file.name)
    else form.delete('file')
    for (const key of ['email_to', 'email_grades']) {
      const values = form.getAll(key)
      form.delete(key)
      if (values.length) form.append(key, values.join(','))
    }
    const to = form.get('email_to')
    if (to && !confirm(`Post this and email it to ${names(to)}? An email cannot be taken back.`)) return
    run(() => api(props.path, { method: 'POST', form })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Title"><input class="input" name="title" required minlength="3" maxlength="150" value={props.post?.title ?? ''} /></Field>
      <Field label="Message (optional)"><textarea class="input py-2" name="body" rows="7" maxlength="5000" value={props.post?.body ?? ''} /></Field>
      <Field label="Link (optional)" hint="A website, or the Google Meet or Zoom link of an online class."><input class="input" name="link" type="url" maxlength="500" placeholder="https://" value={props.post?.link ?? ''} /></Field>
      <Show when={!props.post}>
        <Field label="File (optional)" hint="PDF, JPG, PNG, Word, PowerPoint or Excel, up to 10 MB."><input class="input py-2" type="file" name="file" accept={FILE_TYPES} /></Field>
        <Show when={props.email}><EmailChoice grades={props.grades} /></Show>
      </Show>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>{props.post ? 'Save' : 'Post'}</button>
    </form>
  )
}

/** Announcements and materials, newest first. `canPost` adds the form and the edit buttons; `email` lets a school announcement be emailed too. */
export default function Posts(props) {
  const [drawer, setDrawer] = createSignal(null) // 'new' | a post
  const { busy, error, run } = createAction()
  const remove = (p) => confirm(`Delete "${p.title}"${p.file_name ? ' and its file' : ''}?`) && run(() => api(`/lms/posts/${p.id}`, { method: 'DELETE' })).then((ok) => ok && props.onChange())
  return (
    <>
      <Show when={props.canPost}><button class="btn btn-primary mb-3" onClick={() => setDrawer('new')}>New post</button></Show>
      <div class="mb-3 empty:hidden"><Message tone="danger">{error()}</Message></div>
      <Show when={props.posts.length} fallback={<p class="panel p-4 text-muted">{props.empty}</p>}>
        <ul class="panel divide-y divide-line">
          <For each={props.posts}>
            {(p) => (
              <li class="px-4 py-3">
                <h2 class="font-medium">{p.title}</h2>
                <p class="text-sm text-muted">{p.author}, {when(p.created_at)}{p.edited_at ? ', edited' : ''}</p>
                <Show when={props.canPost && props.email}><EmailStatus post={p} grades={props.grades} /></Show>
                <Show when={p.body}><p class="mt-2 max-w-prose whitespace-pre-line">{p.body}</p></Show>
                <div class="mt-2 flex flex-wrap items-center gap-2 empty:hidden">
                  <Show when={p.file_name}><a class="btn max-w-full" href={`/api/lms/posts/${p.id}/file`} target="_blank" rel="noopener"><FileDown size={16} class="shrink-0" /> <span class="truncate">{p.file_name}</span></a></Show>
                  <Show when={p.link}><a class="btn max-w-full" href={p.link} target="_blank" rel="noopener noreferrer"><ExternalLink size={16} class="shrink-0" /> <span class="truncate">{p.link.replace(/^https?:\/\//, '')}</span></a></Show>
                  <Show when={props.canPost}>
                    <button class="btn" onClick={() => setDrawer(p)}>Edit</button>
                    <button class="btn btn-danger" disabled={busy()} onClick={() => remove(p)}>Delete</button>
                  </Show>
                </div>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={drawer() === 'new' ? 'New post' : 'Edit post'}>
        <PostForm path={props.path} email={props.email} grades={props.grades} post={drawer() === 'new' ? null : drawer()} onDone={() => { setDrawer(null); props.onChange() }} />
      </Drawer>
    </>
  )
}
