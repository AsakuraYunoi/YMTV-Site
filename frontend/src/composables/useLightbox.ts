import { reactive } from 'vue'

interface LightboxState {
  open: boolean
  images: string[]
  index: number
  caption: string
}

const state = reactive<LightboxState>({
  open: false,
  images: [],
  index: 0,
  caption: ''
})

export function useLightbox() {
  function openLightbox(input: string | string[], startIndex = 0, caption = '') {
    const list = (Array.isArray(input) ? input : [input])
      .map((item) => item?.trim())
      .filter((item): item is string => Boolean(item))
    if (!list.length) return
    state.images = list
    state.index = Math.min(Math.max(0, startIndex), list.length - 1)
    state.caption = caption
    state.open = true
  }

  function closeLightbox() {
    state.open = false
  }

  function prevImage() {
    if (state.images.length <= 1) return
    state.index = (state.index - 1 + state.images.length) % state.images.length
  }

  function nextImage() {
    if (state.images.length <= 1) return
    state.index = (state.index + 1) % state.images.length
  }

  function setIndex(idx: number) {
    if (idx < 0 || idx >= state.images.length) return
    state.index = idx
  }

  return {
    state,
    openLightbox,
    closeLightbox,
    prevImage,
    nextImage,
    setIndex
  }
}
