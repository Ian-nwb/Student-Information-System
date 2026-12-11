import { Show } from 'solid-js'
import { school } from '../lib/session'

export default function School(props) {
  return (
    <div class="flex min-w-0 items-center gap-3" classList={{ 'flex-col text-center': props.stacked }}>
      <Show
        when={school()?.logo_url}
        fallback={
          <div class="flex size-10 shrink-0 items-center justify-center rounded-md border border-dashed border-line text-center text-[0.5rem] leading-tight text-muted">
            Your school logo here
          </div>
        }
      >
        <img src={school().logo_url} alt="School logo" class="size-10 shrink-0 object-contain" />
      </Show>
      <span class="font-semibold leading-tight">{school()?.school_name}</span>
    </div>
  )
}
