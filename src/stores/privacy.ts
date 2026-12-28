import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { TauriCommand } from '@/enums'
import { invokeSilently } from '@/utils/TauriInvokeHandler'
import { parseVaultUnlockErrorCode } from '@/utils/privacyGuard'

export type VaultStatus = {
  configured: boolean
  unlocked: boolean
  failures: number
  lockRemainingMs: number
  authVerifier?: string | null
}

/** P1 隐私保险箱与违规处置运行时状态。 */
export const usePrivacyStore = defineStore('privacy', () => {
  const configured = ref(false)
  const unlocked = ref(false)
  const failures = ref(0)
  const lockRemainingMs = ref(0)
  const privateRoomIds = ref<string[]>([])
  const neutralPromptVisible = ref(false)
  const promptMode = ref<'unlock' | 'setup'>('unlock')
  const violationAlert = ref<string | null>(null)

  const privateRoomIdSet = computed(() => new Set(privateRoomIds.value))

  const refreshStatus = async (uid: string) => {
    try {
      const status = await invokeSilently<VaultStatus>(TauriCommand.PRIVACY_VAULT_STATUS, { uid })
      configured.value = Boolean(status?.configured)
      unlocked.value = Boolean(status?.unlocked)
      failures.value = Number(status?.failures ?? 0)
      lockRemainingMs.value = Number(status?.lockRemainingMs ?? 0)
      privateRoomIds.value = unlocked.value
        ? ((await invokeSilently<string[]>(TauriCommand.PRIVACY_LIST_ROOMS, { uid })) ?? []).map(String)
        : []
    } catch {
      // 保险箱未初始化或 Tauri 未就绪时保持默认锁定态
      configured.value = false
      unlocked.value = false
      privateRoomIds.value = []
    }
  }

  const openNeutralPrompt = (mode: 'unlock' | 'setup' = 'unlock') => {
    promptMode.value = mode
    neutralPromptVisible.value = true
  }

  const closeNeutralPrompt = () => {
    neutralPromptVisible.value = false
  }

  const setupVault = async (uid: string, password: string, confirm: string): Promise<boolean> => {
    await invokeSilently<string>(TauriCommand.PRIVACY_VAULT_SETUP, { uid, password, confirm })
    configured.value = true
    unlocked.value = false
    closeNeutralPrompt()
    return true
  }

  const unlockVault = async (uid: string, password: string) => {
    try {
      const status = await invokeSilently<VaultStatus>(TauriCommand.PRIVACY_VAULT_UNLOCK, { uid, password })
      unlocked.value = Boolean(status?.unlocked)
      failures.value = Number(status?.failures ?? 0)
      lockRemainingMs.value = Number(status?.lockRemainingMs ?? 0)
      privateRoomIds.value = unlocked.value
        ? ((await invokeSilently<string[]>(TauriCommand.PRIVACY_LIST_ROOMS, { uid })) ?? []).map(String)
        : []
      if (unlocked.value) closeNeutralPrompt()
      return { ok: unlocked.value, code: 'OK', lockRemainingMs: lockRemainingMs.value }
    } catch (err) {
      const parsed = parseVaultUnlockErrorCode(err)
      failures.value += 1
      lockRemainingMs.value = parsed.lockRemainingMs
      return { ok: false, code: parsed.code, lockRemainingMs: parsed.lockRemainingMs }
    }
  }

  const lockVault = async () => {
    try {
      await invokeSilently<VaultStatus>(TauriCommand.PRIVACY_VAULT_LOCK)
    } finally {
      unlocked.value = false
      privateRoomIds.value = []
      lockRemainingMs.value = 0
      closeNeutralPrompt()
    }
  }

  const markSession = async (uid: string, roomId: string, isPrivate: boolean) => {
    if (!unlocked.value) return
    await invokeSilently(TauriCommand.PRIVACY_MARK_SESSION, { uid, roomId, isPrivate })
    const set = new Set(privateRoomIds.value)
    if (isPrivate) set.add(String(roomId))
    else set.delete(String(roomId))
    privateRoomIds.value = [...set]
  }

  const reportViolation = async (
    eventType: string,
    severity: string,
    roomId?: string | null,
    detailJson?: string | null
  ) => {
    await invokeSilently<string>(TauriCommand.PRIVACY_REPORT_SECURITY_EVENT, {
      req: {
        eventType,
        severity,
        roomId: roomId ? String(roomId) : null,
        deviceId: 'desktop-client',
        clientTs: Date.now(),
        detailJson: detailJson ?? null
      }
    })
  }

  return {
    configured,
    unlocked,
    failures,
    lockRemainingMs,
    privateRoomIds,
    privateRoomIdSet,
    neutralPromptVisible,
    promptMode,
    violationAlert,
    refreshStatus,
    openNeutralPrompt,
    closeNeutralPrompt,
    setupVault,
    unlockVault,
    lockVault,
    markSession,
    reportViolation
  }
})
