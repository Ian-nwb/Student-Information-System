import { createUniqueId, Show } from 'solid-js'
import { school } from '../lib/session'

const SMALL_WORDS = /^(of|the|and|de|del|ng|sa|at|for|inc\.?)$/i

/** Up to three initials: "Mabini Academy of Marikina" is MAM. */
export const initials = (name = '') =>
  name.split(/\s+/).filter((w) => w && !SMALL_WORDS.test(w)).slice(0, 3).map((w) => w[0].toUpperCase()).join('')

/**
 * The school's logo, or until one is uploaded, a seal drawn from its name.
 * `large` writes the name around the ring; smaller ones have only the initials.
 */
export default function Seal(props) {
  const id = createUniqueId()
  const name = () => school()?.school_name ?? ''
  const letters = () => initials(name())
  // The ring holds about 34 letters at full size before they have to shrink.
  const ringSize = () => Math.min(11.5, 390 / Math.max(name().length, 14))
  return (
    <Show
      when={!school()?.logo_url}
      fallback={<img src={school().logo_url} alt={`${name()} logo`} class={`shrink-0 object-contain ${props.class ?? 'size-10'}`} />}
    >
      <svg viewBox="0 0 120 120" role="img" aria-label={`${name()} seal`} class={`shrink-0 ${props.class ?? 'size-10'}`}>
        <circle cx="60" cy="60" r="59" fill="var(--color-surface)" />
        <circle cx="60" cy="60" r="57" fill="var(--color-deep)" />
        <circle cx="60" cy="60" r={props.large ? 38 : 47} fill="var(--color-surface)" stroke="var(--color-second)" stroke-width={props.large ? 3 : 5} />
        <Show when={props.large}>
          <path id={id} d="M 60 106.5 A 46.5 46.5 0 1 1 60.1 106.5" fill="none" />
          <text fill="var(--color-surface)" font-size={ringSize()} font-weight="600" letter-spacing="1.2" text-anchor="middle">
            <textPath href={`#${id}`} startOffset="50%">{name().toUpperCase()}</textPath>
          </text>
          <circle cx="60" cy="106" r="2.4" fill="var(--color-second)" />
        </Show>
        {/* An open book under the initials. */}
        <path
          d={props.large ? 'M60 78 C52 73 43 73 37 76 V70 C43 67 52 67 60 72 C68 67 77 67 83 70 V76 C77 73 68 73 60 78 Z' : 'M60 86 C50 80 39 80 31 83 V76 C39 73 50 73 60 79 C70 73 81 73 89 76 V83 C81 80 70 80 60 86 Z'}
          fill="var(--color-second)"
        />
        <text
          x="60"
          y={props.large ? 62 : 66}
          text-anchor="middle"
          font-weight="600"
          fill="var(--color-deep)"
          font-size={(props.large ? 26 : 34) * (letters().length > 2 ? 0.86 : 1)}
        >
          {letters()}
        </text>
      </svg>
    </Show>
  )
}
