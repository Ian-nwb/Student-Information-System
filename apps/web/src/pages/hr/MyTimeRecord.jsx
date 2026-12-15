import { createEffect, createResource, createSignal, For, onCleanup, onMount, Show } from 'solid-js'
import { createAction, Drawer, formatDate, manila, Message, PageHeader } from '../../components/ui'
import { api } from '../../lib/api'
import { cutoffOf, dayBefore, entryText, todaysEntries } from '../../lib/hr'
import { CutoffPicker, Days, EntryDetail, Totals } from './TimeRecord'
import Loading from '../../components/Loading'

const WIDTH = 480

/** Live camera view. The photo is taken and sent when the employee presses the button. */
function Camera(props) {
  let video
  let stream
  let closed = false
  const [ready, setReady] = createSignal(false)
  const [blocked, setBlocked] = createSignal('')
  const { busy, error, run } = createAction()

  onMount(async () => {
    try {
      const opened = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'user', width: { ideal: 640 } }, audio: false })
      // The drawer may have closed while the browser was asking for permission.
      if (closed) return opened.getTracks().forEach((t) => t.stop())
      stream = opened
      video.srcObject = stream
    } catch {
      setBlocked('The camera is blocked or this device has none. Allow the camera for this site and try again, or ask HR to record your time.')
    }
  })
  onCleanup(() => {
    closed = true
    stream?.getTracks().forEach((t) => t.stop())
  })

  function send() {
    const canvas = document.createElement('canvas')
    canvas.width = WIDTH
    canvas.height = Math.round((WIDTH * video.videoHeight) / video.videoWidth)
    canvas.getContext('2d').drawImage(video, 0, 0, canvas.width, canvas.height)
    run(async () => {
      const photo = await new Promise((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.75))
      const form = new FormData()
      form.set('action', props.action)
      form.set('file', photo, 'photo.jpg')
      await api('/my/time-clock', { method: 'POST', form })
    }).then((ok) => ok && props.onDone())
  }

  return (
    <div class="space-y-4">
      <Show when={!blocked()} fallback={<Message tone="danger">{blocked()}</Message>}>
        <video ref={video} autoplay playsinline muted aria-label="Camera preview" class="aspect-[4/3] w-full rounded-md border border-line bg-canvas object-cover" onLoadedData={() => setReady(true)} />
        <Message tone="danger">{error()}</Message>
        <button class="btn btn-primary w-full" disabled={!ready() || busy()} onClick={send}>
          {busy() ? 'Saving' : `Take photo and time ${props.action}`}
        </button>
        <p class="text-sm text-muted">
          The time comes from the school's server. Only you and HR can see the photo, and it is deleted after {props.photoDays} days.
        </p>
      </Show>
    </div>
  )
}

/** Every employee's own time record, and where they time in and out. */
export default function MyTimeRecord() {
  const [day, setDay] = createSignal(manila())
  const [cutoff, setCutoff] = createSignal(cutoffOf(manila()))
  const load = (from, to) => api(`/my/time-record?from=${from}&to=${to}`)
  // Today stays on screen while looking at another cutoff.
  const [data, { refetch }] = createResource(
    () => ({ day: day(), ...cutoff() }),
    async (r) => {
      // From yesterday, for a shift that started before midnight.
      const [now, shown] = await Promise.all([load(dayBefore(r.day), r.day), load(r.from, r.to)])
      return { today: now.today, photoDays: now.photo_days, now: now.record, shown: shown.record }
    },
  )
  const [drawer, setDrawer] = createSignal(null) // 'in' | 'out' | a day
  // The server decides what day it is, in case this device's clock is wrong.
  createEffect(() => {
    const today = data.latest?.today
    if (today && today !== day()) {
      setDay(today)
      setCutoff(cutoffOf(today))
    }
  })
  const today = () => todaysEntries(data.latest.now.days)
  const entries = () => today().entries
  const open = () => today().open
  const done = () => { setDrawer(null); refetch() }

  return (
    <>
      <PageHeader title="My time record" />
      <Show when={!data.error} fallback={<div class="panel p-4"><p class="mb-3 text-danger" role="alert">{data.error.message}</p><button class="btn" onClick={done}>Try again</button></div>}>
        <Show when={data.latest} fallback={<Loading />}>
          <Show when={data.latest.now && data.latest.shown} fallback={<p class="panel p-4">HR has not added your employee record yet. Time in and out will open here once they do.</p>}>
            <section class="panel mb-6 flex flex-wrap items-center justify-between gap-3 p-4">
              <div>
                <h2 class="font-semibold">Today, {formatDate(day())}</h2>
                <Show when={entries().length} fallback={<p class="text-sm text-muted">Not timed in yet.</p>}>
                  <For each={entries()}>
                    {(t) => <p class="text-sm tabular-nums">{entryText(t)}</p>}
                  </For>
                </Show>
              </div>
              <button class="btn btn-primary w-full sm:w-auto" onClick={() => setDrawer(open() ? 'out' : 'in')}>
                {open() ? 'Time out' : 'Time in'}
              </button>
            </section>
            <CutoffPicker cutoff={cutoff()} onChange={setCutoff} />
            <Totals totals={data.latest.shown.totals} />
            <Days days={data.latest.shown.days} onSelect={setDrawer} selectLabel="Details" />
          </Show>
        </Show>
      </Show>
      <Drawer open={!!drawer()} onClose={() => setDrawer(null)} title={{ in: 'Time in', out: 'Time out' }[drawer()] ?? (drawer() ? formatDate(drawer().day) : '')}>
        <Show when={typeof drawer() === 'string'} fallback={<DayEntries day={drawer()} />}>
          <Camera action={drawer()} photoDays={data.latest.photoDays} onDone={done} />
        </Show>
      </Drawer>
    </>
  )
}

function DayEntries(props) {
  return (
    <Show when={props.day.entries.length} fallback={<p class="text-sm text-muted">No time entries. If you worked this day, ask HR to add it.</p>}>
      <div class="space-y-6"><For each={props.day.entries}>{(t) => <EntryDetail entry={t} />}</For></div>
    </Show>
  )
}
