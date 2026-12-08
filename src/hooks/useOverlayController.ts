import type { ComputedRef, Ref } from 'vue'

type OverlayControllerOptions = {
  /** 是否为首次登录（需要阻塞首屏） */
  isInitialSync: ComputedRef<boolean>
  /** 进度条数值（会被本工具在就绪时自动置为 100） */
  progress: Ref<number>
  /** 异步子模块总数，默认 3 */
  asyncTotal?: number
  /** 最小展示时长，默认 600ms */
  minDisplayMs?: number
  /** 最长等待兜底时长，默认 20000ms；超时后强制隐藏遮罩，避免永久卡在闪屏 */
  maxWaitMs?: number
}

/**
 * 控制首次登录的遮罩与 LoadingSpinner：
 * - 只有 isInitialSync 为 true 时才显示遮罩
 * - 等待异步子模块全部加载完毕后，将进度置为 100%，再等待 minDisplayMs 后隐藏
 * - 非首次登录直接不显示遮罩
 * - 兜底：任意子模块 Promise 永不返回时，超过 maxWaitMs 也强制隐藏，避免卡死闪屏
 */
export const useOverlayController = (options: OverlayControllerOptions) => {
  const asyncTarget = options.asyncTotal ?? 3
  const minDisplayMs = options.minDisplayMs ?? 600
  const maxWaitMs = options.maxWaitMs ?? 20000

  // 是否已经触发过“首次登录遮罩”逻辑。一旦触发，直到流程结束才会隐藏。
  const activated = ref(options.isInitialSync.value)
  const overlayVisible = ref(activated.value)
  const asyncLoadedCount = ref(0)
  const asyncComponentsReady = computed(() => asyncLoadedCount.value >= asyncTarget)

  let hideTimer: number | null = null
  let forceHideTimer: number | null = null

  const clearHideTimer = () => {
    if (hideTimer) {
      clearTimeout(hideTimer)
      hideTimer = null
    }
  }

  const clearForceHideTimer = () => {
    if (forceHideTimer) {
      clearTimeout(forceHideTimer)
      forceHideTimer = null
    }
  }

  const scheduleHide = () => {
    clearHideTimer()
    hideTimer = window.setTimeout(() => {
      overlayVisible.value = false
      hideTimer = null
    }, minDisplayMs)
  }

  /** 兜底：即使有子模块永远不返回，也强制隐藏遮罩 */
  const armForceHide = () => {
    clearForceHideTimer()
    forceHideTimer = window.setTimeout(() => {
      console.warn('[overlay] 异步面板未在预期时间内全部就绪，强制隐藏遮罩')
      overlayVisible.value = false
      forceHideTimer = null
    }, maxWaitMs)
  }

  const evaluateOverlay = () => {
    // 未触发首次登录遮罩：直接隐藏
    if (!activated.value) {
      overlayVisible.value = false
      clearHideTimer()
      clearForceHideTimer()
      return
    }

    // 首次登录：保持显示，等待异步全部就绪
    overlayVisible.value = true
    if (!asyncComponentsReady.value) {
      clearHideTimer()
      armForceHide()
      return
    }

    // 异步全部就绪，将进度置为 100%，再等待最小展示时长后隐藏
    if (options.progress.value < 100) {
      options.progress.value = 100
    }
    clearForceHideTimer()
    scheduleHide()
  }

  // 仅当 isInitialSync 首次为 true 时激活遮罩，之后不再因 isInitialSync 变 false 而提前隐藏
  watch(
    options.isInitialSync,
    (val) => {
      if (val) {
        activated.value = true
        overlayVisible.value = true
        clearHideTimer()
        armForceHide()
      }
      evaluateOverlay()
    },
    { immediate: true }
  )

  watch(asyncComponentsReady, evaluateOverlay)

  const markAsyncLoaded = () => {
    asyncLoadedCount.value = Math.min(asyncLoadedCount.value + 1, asyncTarget)
    evaluateOverlay()
  }

  const resetOverlay = () => {
    asyncLoadedCount.value = 0
    activated.value = options.isInitialSync.value
    overlayVisible.value = activated.value
    clearHideTimer()
    clearForceHideTimer()
    if (activated.value) {
      armForceHide()
    }
  }

  return {
    overlayVisible,
    asyncComponentsReady,
    markAsyncLoaded,
    resetOverlay
  }
}
