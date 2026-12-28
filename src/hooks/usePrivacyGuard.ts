import { onMounted, onUnmounted } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { TauriCommand } from '@/enums'
import { usePrivacyStore } from '@/stores/privacy'
import { useGlobalStore } from '@/stores/global'
import { useUserStore } from '@/stores/user'
import { invokeSilently } from '@/utils/TauriInvokeHandler'

const AUTO_LOCK_MS = 30_000

/**
 * P1 全局隐私守卫：
 * - 原生手势/全局热键 → 中性身份验证弹窗；
 * - 截屏/录屏事件 → 焚毁当前高敏消息 + 合规警示 + 签名事件上报；
 * - 后台/锁屏超时 → 自动重锁并清零内存 KEK；
 * - 移动端屏内三指上滑手势。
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

  onMounted(async () => {
    const uid = String(userStore.userInfo?.uid ?? '')
    if (uid) await privacy.refreshStatus(uid)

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
    document.addEventListener('visibilitychange', onVisibilityChange)
    window.addEventListener('keydown', onKeyDown)
    window.addEventListener('touchstart', onTouchStart, { passive: true })
    window.addEventListener('touchend', onTouchEnd, { passive: true })
    unlisteners.push(() => {
      document.removeEventListener('visibilitychange', onVisibilityChange)
      window.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('touchstart', onTouchStart)
      window.removeEventListener('touchend', onTouchEnd)
    })
    const timer = window.setInterval(onAutoLockTick, 5000)
    unlisteners.push(() => window.clearInterval(timer))
  })

  onUnmounted(() => {
    for (const fn of unlisteners) {
      try {
        fn()
      } catch {
        /* ignore */
      }
    }
  })
}
