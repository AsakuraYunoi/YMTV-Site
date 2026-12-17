import { ref } from 'vue'

export interface ToastItem {
  id: number
  message: string
  tone: 'info' | 'success' | 'error'
}

const toasts = ref<ToastItem[]>([])
let seq = 1

export function useToast() {
  function push(message: string, tone: ToastItem['tone'] = 'info', duration = 3000) {
    const id = seq++
    toasts.value.push({ id, message, tone })
    window.setTimeout(() => {
      dismiss(id)
    }, duration)
  }

  function dismiss(id: number) {
    toasts.value = toasts.value.filter((item) => item.id !== id)
  }

  return {
    toasts,
    push,
    dismiss,
    success: (message: string) => push(message, 'success'),
    error: (message: string) => push(message, 'error', 4200),
    info: (message: string) => push(message, 'info')
  }
}
