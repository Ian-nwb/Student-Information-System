import { ExternalLink, FileDown } from 'lucide-solid'
import { createSignal, For, Show } from 'solid-js'
import { createAction, Drawer, Field, Message, when } from '../../components/ui'
import { api } from '../../lib/api'

const FILE_TYPES = '.pdf,.jpg,.jpeg,.png,.docx,.pptx,.xlsx'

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
    run(() => api(props.path, { method: 'POST', form })).then((ok) => ok && props.onDone())
  }
  return (
    <form class="space-y-4" onSubmit={submit}>
      <Field label="Title"><input class="input" name="title" required minlength="3" maxlength="150" value={props.post?.title ?? ''} /></Field>
      <Field label="Message (optional)"><textarea class="input py-2" name="body" rows="7" maxlength="5000" value={props.post?.body ?? ''} /></Field>
      <Field label="Link (optional)" hint="A website, or the Google Meet or Zoom link of an online class."><input class="input" name="link" type="url" maxlength="500" placeholder="https://" value={props.post?.link ?? ''} /></Field>
      <Show when={!props.post}>
        <Field label="File (optional)" hint="PDF, JPG, PNG, Word, PowerPoint or Excel, up to 10 MB."><input class="input py-2" type="file" name="file" accept={FILE_TYPES} /></Field>
      </Show>
      <Message tone="danger">{error()}</Message>
      <button class="btn btn-primary" disabled={busy()}>{props.post ? 'Save' : 'Post'}</button>
    </form>
  )
}

/** Announcements and materials, newest first. `canPost` adds the form and the edit buttons. */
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
        <PostForm path={props.path} post={drawer() === 'new' ? null : drawer()} onDone={() => { setDrawer(null); props.onChange() }} />
      </Drawer>
    </>
  )
}
