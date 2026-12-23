import { onBeforeUnmount } from 'vue'
import type { ActionButtonState } from '../components/admin/AdminActionButton.vue'

export interface FeedbackOptions {
  minLoadingMs?: number
  holdMs?: number
}

/**
 * 统一的按钮动效延时控制器：
 * 即使本地后端在几毫秒内返回，也会保底播放加载态并保持成功/失败确认状态，
 * 确保用户在每次点击后都能完整感受到细腻的微交互反馈。
 */
export function useActionFeedback() {
  const timers = new Set<ReturnType<typeof setTimeout>>()

  function sleep(ms: number) {
    return new Promise<void>((resolve) => {
      const timer = setTimeout(() => {
        timers.delete(timer)
        resolve()
      }, ms)
      timers.add(timer)
    })
  }

  function scheduleReset(stateRef: { value: ActionButtonState }, delayMs = 1600) {
    const timer = setTimeout(() => {
      timers.delete(timer)
      if (stateRef.value !== 'loading') {
        stateRef.value = 'idle'
      }
    }, delayMs)
    timers.add(timer)
  }

  async function run<T>(
    stateRef: { value: ActionButtonState },
    task: () => Promise<T>,
    options: FeedbackOptions = {}
  ): Promise<{ ok: true; value: T } | { ok: false; error: unknown }> {
    const minLoadingMs = options.minLoadingMs ?? 480
    const holdMs = options.holdMs ?? 1600
    stateRef.value = 'loading'
    const startedAt = performance.now()
    try {
      const value = await task()
      const elapsed = performance.now() - startedAt
      if (elapsed < minLoadingMs) {
        await sleep(minLoadingMs - elapsed)
      }
      stateRef.value = 'success'
      scheduleReset(stateRef, holdMs)
      return { ok: true, value }
    } catch (error) {
      const elapsed = performance.now() - startedAt
      if (elapsed < minLoadingMs) {
        await sleep(minLoadingMs - elapsed)
      }
      stateRef.value = 'error'
      scheduleReset(stateRef, holdMs)
      return { ok: false, error }
    }
  }

  onBeforeUnmount(() => {
    for (const timer of timers) clearTimeout(timer)
    timers.clear()
  })

  return { run, sleep }
}
