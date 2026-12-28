import { onMounted, onUnmounted, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { TauriCommand } from '@/enums'
import { usePrivacyStore } from '@/stores/privacy'
import { useGlobalStore } from '@/stores/global'
import { useUserStore } from '@/stores/user'
import { invokeSilently } from '@/utils/TauriInvokeHandler'
import { recorderWarningText, parseEnvPolicy } from '@/utils/envGuard'

const AUTO_LOCK_MS = 30_000

/**
 * P1/P2 全局隐私守卫：
 * - 原生手势/全局热键 → 中性身份验证弹窗；
 * - 截屏/录屏事件 → 焚毁当前高敏消息 + 合规警示 + 签名事件上报；
 * - 后台/锁屏超时 → 自动重锁并清零内存 KEK；
 * - 移动端屏内三指上滑手势；
 * - P2：高敏会话剪贴板隔离（复制 N 秒自动清空、退出立即清空）、录音软件轮询警示。
 */
export const usePrivacyGuard = () => {
  const privacy = usePrivacyStore()
  const globalStore = useGlobalStore()
  const userStore = useUserStore()

  const unlisteners: Array<() => void> = []
  let hiddenAt: number | null = null
  let touchStartY = 0
  let touchStartFingers = 0

  const handleViolation = async (eventType: string) => {
    const roomId = String(globalStore.currentSessionRoomId ?? '')
    try {
      if (roomId) {
        // 违规处置：立即焚毁当前高敏会话（服务端 Tombstone + MSG_DELETE_CMD 双向广播）
        await invokeSilently(TauriCommand.LIFECYCLE_DELETE_ROOM, {
          roomId,
          deleteScope: 1
        })
      }
      await privacy.reportViolation(
        eventType,
        'CONFIRMED',
        roomId || null,
        JSON.stringify({ source: 'clientGuard', at: Date.now() })
      )
      window.$dialog?.warning({
        title: '安全合规提示',
        content: '检测到当前会话存在截屏/录屏行为，高敏消息已按策略焚毁并记录审计事件。',
        positiveText: '我知道了'
      })
    } catch {
      window.$message?.warning?.('已检测到异常捕获行为，请留意合规要求')
    } finally {
      await privacy.lockVault()
    }
  }

  const onVisibilityChange = () => {
    if (document.hidden) {
      hiddenAt = Date.now()
    } else {
      hiddenAt = null
      if (privacy.unlocked) {
        const uid = String(userStore.userInfo?.uid ?? '')
        if (uid) void privacy.refreshStatus(uid)
      }
    }
  }

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === 'PrintScreen' && privacy.unlocked) {
      void handleViolation('SCREENSHOT_DETECTED')
    }
  }

  const onAutoLockTick = () => {
    if (hiddenAt !== null && Date.now() - hiddenAt >= AUTO_LOCK_MS && privacy.unlocked) {
      void privacy.lockVault()
    }
  }

  const onTouchStart = (e: TouchEvent) => {
    touchStartFingers = e.touches.length
    touchStartY = e.touches[0]?.clientY ?? 0
  }

  const onTouchEnd = (e: TouchEvent) => {
    if (touchStartFingers < 3 || e.changedTouches.length === 0) return
    const dy = (e.changedTouches[0]?.clientY ?? 0) - touchStartY
    if (dy < -60) {
      void invokeSilently(TauriCommand.PRIVACY_EMIT_TOUCH_GESTURE, {
        source: 'threeFingerSwipeUp'
      })
    }
  }

  /** P2：高敏会话内复制/剪切 → 允许操作但 N 秒后自动清空剪贴板。 */
  const onClipboardCopy = () => {
    if (privacy.isPrivateRoom(globalStore.currentSessionRoomId)) {
      void privacy.armClipboardClear()
    }
  }

  /** P2：离开高敏会话或重锁时立即清空剪贴板。 */
  const clearClipboardIfLeavingPrivate = async (roomId: string | null) => {
    if (!privacy.isPrivateRoom(roomId)) {
      await privacy.clearClipboardNow().catch(() => {})
    }
  }

  /** P3：按策略快照驱动窗口级防截屏（Windows WDA / Android FLAG_SECURE）。 */
  const applyScreenshotGuard = async () => {
    try {
      await invokeSilently(TauriCommand.PRIVACY_SET_SCREENSHOT_GUARD, {
        enabled: parseEnvPolicy(privacy.policyJson).screenshot.prevent
      })
    } catch {
      // 窗口缺失等场景静默忽略（桌面端已有启动兜底）
    }
  }

  onMounted(async () => {
    const uid = String(userStore.userInfo?.uid ?? '')
    if (uid) await privacy.refreshStatus(uid)
    await privacy.refreshPolicy()
    // P3：策略加载/变更时同步防截屏开关（Android 上是唯一的触发路径）
    await applyScreenshotGuard()
    unlisteners.push(
      watch(
        () => privacy.policyJson,
        () => {
          void applyScreenshotGuard()
        }
      )
    )
    // P2 录音软件轮询（策略 warn 名单，3s 间隔）
    if (privacy.envPolicy.warnProcesses.length > 0) {
      await privacy.startRecorderWatch().catch(() => {})
    }

    unlisteners.push(
      await listen('privacy-gesture', () => {
        if (!privacy.configured) privacy.openNeutralPrompt('setup')
        else if (!privacy.unlocked) privacy.openNeutralPrompt('unlock')
        else void privacy.lockVault()
      })
    )
    unlisteners.push(
      await listen<{ eventType?: string }>('security-screen-capture', (e) => {
        void handleViolation(e.payload?.eventType ?? 'SCREENSHOT_DETECTED')
      })
    )
    // P3 Android / P4 iOS：原生截屏/录屏检测后经 evaluateJavaScript
    // 调用此钩子，与桌面端 security-screen-capture 事件走同一焚毁+上报+重锁链路。
    // iOS 屏幕录制检测传 'SCREEN_RECORDING_DETECTED'，截屏默认 'SCREENSHOT_DETECTED'。
    let captureHookFiredAt = 0
    ;(window as unknown as Record<string, unknown>).__cherryScreenCapture = (eventType?: string) => {
      const now = Date.now()
      if (now - captureHookFiredAt < 1000) return
      captureHookFiredAt = now
      void handleViolation(eventType || 'SCREENSHOT_DETECTED')
    }
    // P2 录音命中警示（不自动焚毁，仅提示 + SUSPECTED 上报）
    unlisteners.push(
      await listen<{ processes?: string[] }>('security-recorder', (e) => {
        const hits = (e.payload?.processes ?? []).map(String)
        privacy.recorderHits = hits
        const text = recorderWarningText(hits)
        if (text) {
          window.$message?.warning?.(text)
          void privacy
            .reportViolation(
              'RECORDING_SUSPECTED',
              'SUSPECTED',
              String(globalStore.currentSessionRoomId ?? ''),
              JSON.stringify({ processes: hits })
            )
            .catch(() => {})
        }
      })
    )
    document.addEventListener('visibilitychange', onVisibilityChange)
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('copy', onClipboardCopy, true)
    window.addEventListener('cut', onClipboardCopy, true)
    window.addEventListener('touchstart', onTouchStart, { passive: true })
    window.addEventListener('touchend', onTouchEnd, { passive: true })
    unlisteners.push(() => {
      document.removeEventListener('visibilitychange', onVisibilityChange)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('copy', onClipboardCopy, true)
      window.removeEventListener('cut', onClipboardCopy, true)
      window.removeEventListener('touchstart', onTouchStart)
      window.removeEventListener('touchend', onTouchEnd)
    })
    const timer = window.setInterval(onAutoLockTick, 5000)
    unlisteners.push(() => window.clearInterval(timer))

    // 离开高敏会话 → 立即清空剪贴板
    unlisteners.push(
      watch(
        () => globalStore.currentSessionRoomId,
        (_next, prev) => {
          void clearClipboardIfLeavingPrivate(prev ?? null)
        }
      )
    )
  })

  onUnmounted(() => {
    for (const fn of unlisteners) {
      try {
        fn()
      } catch {
        /* ignore */
      }
    }
    void privacy.stopRecorderWatch().catch(() => {})
  })
}
