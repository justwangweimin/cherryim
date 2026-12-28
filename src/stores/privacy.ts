import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { TauriCommand } from '@/enums'
import { invokeSilently } from '@/utils/TauriInvokeHandler'
import { parseVaultUnlockErrorCode } from '@/utils/privacyGuard'
import {
  canEnterSession,
  parseEnvPolicy,
  type ClipboardPolicy,
  type EnvGuardPolicy,
  type PrelightReport
} from '@/utils/envGuard'

export type VaultStatus = {
  configured: boolean
  unlocked: boolean
  failures: number
  lockRemainingMs: number
  authVerifier?: string | null
}

/** P1 隐私保险箱与违规处置运行时状态（含 P2 环境对抗扩展）。 */
export const usePrivacyStore = defineStore('privacy', () => {
  const configured = ref(false)
  const unlocked = ref(false)
  const failures = ref(0)
  const lockRemainingMs = ref(0)
  const privateRoomIds = ref<string[]>([])
  const neutralPromptVisible = ref(false)
  const promptMode = ref<'unlock' | 'setup'>('unlock')
  const violationAlert = ref<string | null>(null)

  // ===== P2：环境对抗 / 剪贴板隔离 / 会话前预检 =====
  const policyJson = ref<string | null>(null)
  const recorderHits = ref<string[]>([])
  const precheckVisible = ref(false)
  const precheckReport = ref<PrelightReport | null>(null)
  const precheckPendingRoomId = ref<string | null>(null)

  const envPolicy = computed<EnvGuardPolicy>(() => parseEnvPolicy(policyJson.value).env)
  const clipboardPolicy = computed<ClipboardPolicy>(() => parseEnvPolicy(policyJson.value).clipboard)

  const privateRoomIdSet = computed(() => new Set(privateRoomIds.value))

  const isPrivateRoom = (roomId: string | number | null | undefined): boolean =>
    roomId != null && privateRoomIdSet.value.has(String(roomId))

  /** 拉取验签后的策略快照（fail-closed 由 Rust 侧保证）。 */
  const refreshPolicy = async () => {
    try {
      const result = await invokeSilently<{ policyJson?: string }>(TauriCommand.LIFECYCLE_FETCH_POLICY, {})
      policyJson.value = result?.policyJson ?? null
    } catch {
      policyJson.value = null
    }
  }

  /** 进入受保护会话前的环境预检；BLOCKED 时弹窗禁入。 */
  const requestPrecheck = async (roomId: string): Promise<boolean> => {
    precheckPendingRoomId.value = roomId
    try {
      const report = await invokeSilently<PrelightReport>(TauriCommand.SECURITY_PRELIGHT, {
        roomId,
        clipboardClearSeconds: clipboardPolicy.value.clearAfterSeconds,
        policy: {
          blockDebugger: envPolicy.value.blockDebugger,
          blockProcesses: envPolicy.value.blockProcesses,
          warnProcesses: envPolicy.value.warnProcesses
        }
      })
      if (!report) {
        precheckReport.value = null
        return true
      }
      precheckReport.value = {
        level: report.level,
        blockedBy: report.blockedBy ?? [],
        warns: report.warns ?? [],
        roomId: String(roomId),
        vaultUnlocked: Boolean(report.vaultUnlocked),
        screenshotGuardSupported: Boolean(report.screenshotGuardSupported),
        clipboardClearSeconds: Number(report.clipboardClearSeconds ?? clipboardPolicy.value.clearAfterSeconds),
        checkedAt: Number(report.checkedAt ?? Date.now())
      }
      precheckVisible.value = true
      return canEnterSession(precheckReport.value)
    } catch {
      // 预检失败按最严格处理：允许进入但记录（不阻塞正常会话）
      precheckReport.value = null
      return true
    }
  }

  const closePrecheck = () => {
    precheckVisible.value = false
    precheckPendingRoomId.value = null
  }

  /** 高敏会话复制内容：允许复制但 N 秒后自动清空。 */
  const armClipboardClear = async (seconds?: number) => {
    await invokeSilently(TauriCommand.SECURITY_CLIPBOARD_ARM_CLEAR, {
      seconds: seconds ?? clipboardPolicy.value.clearAfterSeconds
    })
  }

  const clearClipboardNow = async () => {
    await invokeSilently(TauriCommand.SECURITY_CLIPBOARD_CLEAR_NOW, {})
  }

  const startRecorderWatch = async () => {
    await invokeSilently(TauriCommand.SECURITY_RECORDER_WATCH_START, {
      policy: {
        blockDebugger: envPolicy.value.blockDebugger,
        blockProcesses: envPolicy.value.blockProcesses,
        warnProcesses: envPolicy.value.warnProcesses
      }
    })
  }

  const stopRecorderWatch = async () => {
    await invokeSilently(TauriCommand.SECURITY_RECORDER_WATCH_STOP, {})
    recorderHits.value = []
  }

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
    policyJson,
    envPolicy,
    clipboardPolicy,
    recorderHits,
    precheckVisible,
    precheckReport,
    precheckPendingRoomId,
    isPrivateRoom,
    refreshPolicy,
    requestPrecheck,
    closePrecheck,
    armClipboardClear,
    clearClipboardNow,
    startRecorderWatch,
    stopRecorderWatch,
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
