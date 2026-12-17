import type { Directive } from 'vue'

interface SquircleOptions {
  radius?: number
  smoothing?: number
}

type SquircleBinding = number | SquircleOptions | undefined

const observerMap = new WeakMap<HTMLElement, ResizeObserver>()

function parseOptions(value: SquircleBinding): { radius: number; smoothing: number } {
  if (typeof value === 'number') {
    return { radius: value, smoothing: 0.6 }
  }
  return {
    radius: value?.radius ?? 24,
    smoothing: value?.smoothing ?? 0.6
  }
}

/**
 * Generates an exact G2-continuous smooth-corner SVG path (Apple / Figma squircle style).
 * Straight edge joins cubic transition with curvature k = 0, and cubic meets circular arc with k = 1/r.
 */
export function buildContinuousCornerPath(
  width: number,
  height: number,
  radius: number,
  smoothing = 0.6
): string {
  if (width <= 0 || height <= 0) return ''
  const maxHalf = Math.min(width, height) / 2
  const r = Math.max(0, Math.min(radius, maxHalf))
  if (r <= 0.5) {
    return `M 0 0 H ${width} V ${height} H 0 Z`
  }

  const s = Math.max(0, Math.min(1, smoothing))
  // Transition angle theta (at s = 0.6 -> 36deg, leaving a 18deg circular arc at corner apex)
  const theta = (Math.PI / 4) * (0.35 + 0.45 * s)
  const sinT = Math.sin(theta)
  const cosT = Math.cos(theta)

  const ax = r * (1 - sinT) // horizontal inset from side edge to circular arc join
  const ay = r * (1 - cosT) // vertical inset from top edge to circular arc join
  const L23 = ay / sinT
  const ix = ax + L23 * cosT // tangent intersection with straight edge
  const L12 = (1.5 * L23 * L23) / (r * sinT)
  const leadMult = 1.4 + 1.5 * s

  // Clamp transition length so adjacent corners never overlap
  const rawP = ix + L12 * leadMult
  const p = Math.min(maxHalf, rawP)
  const scale = rawP > 0 ? p / rawP : 1
  const p1 = Math.min(p, ix + L12) * scale
  const p2 = ix * scale
  const f = (n: number) => Number(n.toFixed(2))

  const w = width
  const h = height

  // Clockwise starting on top edge before top-right corner
  return [
    `M ${f(p)} 0`,
    `L ${f(w - p)} 0`,
    // Top-right corner: cubic-in -> circular arc -> cubic-out
    `C ${f(w - p1)} 0 ${f(w - p2)} 0 ${f(w - ax)} ${f(ay)}`,
    `A ${f(r)} ${f(r)} 0 0 1 ${f(w - ay)} ${f(ax)}`,
    `C ${f(w)} ${f(p2)} ${f(w)} ${f(p1)} ${f(w)} ${f(p)}`,
    `L ${f(w)} ${f(h - p)}`,
    // Bottom-right corner
    `C ${f(w)} ${f(h - p1)} ${f(w)} ${f(h - p2)} ${f(w - ay)} ${f(h - ax)}`,
    `A ${f(r)} ${f(r)} 0 0 1 ${f(w - ax)} ${f(h - ay)}`,
    `C ${f(w - p2)} ${f(h)} ${f(w - p1)} ${f(h)} ${f(w - p)} ${f(h)}`,
    `L ${f(p)} ${f(h)}`,
    // Bottom-left corner
    `C ${f(p1)} ${f(h)} ${f(p2)} ${f(h)} ${f(ax)} ${f(h - ay)}`,
    `A ${f(r)} ${f(r)} 0 0 1 ${f(ay)} ${f(h - ax)}`,
    `C 0 ${f(h - p2)} 0 ${f(h - p1)} 0 ${f(h - p)}`,
    `L 0 ${f(p)}`,
    // Top-left corner
    `C 0 ${f(p1)} 0 ${f(p2)} ${f(ay)} ${f(ax)}`,
    `A ${f(r)} ${f(r)} 0 0 1 ${f(ax)} ${f(ay)}`,
    `C ${f(p2)} 0 ${f(p1)} 0 ${f(p)} 0`,
    'Z'
  ].join(' ')
}

function applySquircle(el: HTMLElement, bindingValue: SquircleBinding) {
  const { radius, smoothing } = parseOptions(bindingValue)
  el.style.borderRadius = `${radius}px`
  const w = el.offsetWidth || el.getBoundingClientRect().width
  const h = el.offsetHeight || el.getBoundingClientRect().height
  if (w > 0 && h > 0) {
    const d = buildContinuousCornerPath(w, h, radius, smoothing)
    el.style.clipPath = `path('${d}')`
  }
}

export const vSquircle: Directive<HTMLElement, SquircleBinding> = {
  mounted(el, binding) {
    applySquircle(el, binding.value)
    if (typeof ResizeObserver !== 'undefined') {
      const ro = new ResizeObserver(() => {
        applySquircle(el, binding.value)
      })
      ro.observe(el)
      observerMap.set(el, ro)
    }
  },
  updated(el, binding) {
    applySquircle(el, binding.value)
  },
  unmounted(el) {
    observerMap.get(el)?.disconnect()
    observerMap.delete(el)
    el.style.clipPath = ''
  }
}
