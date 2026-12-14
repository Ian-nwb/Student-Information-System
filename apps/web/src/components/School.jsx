import { school } from '../lib/session'
import Seal from './Seal'

export default function School(props) {
  return (
    <div class="flex min-w-0 items-center gap-3">
      <Seal class={props.sealClass} />
      <span class="leading-tight font-semibold">{school()?.school_name}</span>
    </div>
  )
}
