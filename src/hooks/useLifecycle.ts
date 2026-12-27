import { TauriCommand } from '@/enums'
import { WsResponseMessageType } from '@/services/wsType'
import { useChatStore } from '@/stores/chat'
import { useGlobalStore } from '@/stores/global'
import { useUserStore } from '@/stores/user'
import { useMitt } from '@/hooks/useMitt'
import { invokeSilently } from '@/utils/TauriInvokeHandler'
import { storeToRefs } from 'pinia'
import { watch } from 'vue'

const LIFECYCLE_STORE_KEY = 'cherryim_lifecycle_setting'

export type LifecycleSetting = { mode: number; ttl: number }

/** 读取当前消息生命周期设置（SingleChatSidebar 写入，统一发送桥读取） */
export const getLifecycleSetting = (): LifecycleSetting => {
  try {
    const raw = localStorage.getItem(LIFECYCLE_STORE_KEY)
    if (raw) {
      const parsed = JSON.parse(raw)
      return { mode: parsed.mode ?? 0, ttl: parsed.ttl ?? 5000 }
    }
  } catch {
    /* ignore */
  }
  return { mode: 0, ttl: 5000 }
}

/** 生命周期模式：0 普通 / 1 双向删除 / 2 阅后即焚 / 3 退出即删 */
export const LIFECYCLE_MODE = {
  NORMAL: 0,
  BIDIRECTIONAL_DELETE: 1,
  BURN_AFTER_READ: 2,
  DELETE_ON_EXIT: 3
} as const

/**
 * 消息生命周期运行时：
 * 1. WS 删除指令到达 → 本地消息列表同步移除；
 * 2. 阅后即焚：当前会话中对方消息可见渲染 ≥300ms 后上报已读，TTL 到期本地清扫；
 * 3. 退出即删：离开 mode=3 的会话时（双向默认）确认后双向删除。
 */
export const useLifecycle = () => {
  const chatStore = useChatStore()
  const globalStore = useGlobalStore()
  const userStore = useUserStore()
  const { currentSessionRoomId } = storeToRefs(globalStore)
  const { currentMessageMap } = storeToRefs(chatStore)

  /* ---------- 1. WS 删除指令 ---------- */
  useMitt.on(WsResponseMessageType.MSG_DELETE_CMD, (data: any) => {
    if (data?.msgId) {
      chatStore.deleteMsg(String(data.msgId))
    } else if (data?.roomId) {
      chatStore.clearRoomMessages(String(data.roomId))
    }
  })

  /* ---------- 2. 阅后即焚 ---------- */
  let burnCheckTimer: ReturnType<typeof setTimeout> | null = null
  const burningTimers = new Set<ReturnType<typeof setTimeout>>()

  const reportVisibleBurn = (roomId: string | null) => {
    if (!roomId) return
    const myUid = userStore.userInfo?.uid
    const setting = getLifecycleSetting()
    const messages = Object.values(currentMessageMap.value ?? {})
    for (const wrapper of messages) {
      const msg = (wrapper as any)?.message
      const senderUid = String((wrapper as any)?.fromUser?.uid ?? '')
      if (!msg || !senderUid || senderUid === String(myUid ?? '')) continue
      if (Number(msg?.lifecycleMode ?? 0) !== LIFECYCLE_MODE.BURN_AFTER_READ) continue
      if (msg?.burnAt && Number(msg.burnAt) > 0) continue // 已读已计时
      const msgId = String(msg.id)
      const ttl = Number(msg?.burnTtlMs ?? setting.ttl ?? 5000)
      invokeSilently(TauriCommand.LIFECYCLE_REPORT_READ, { msgId, burnTtlMs: ttl })
      // 本地到即焚兜底（TTL 后从列表移除；服务端/对端删除指令也会兜底）
      const timer = setTimeout(() => {
        burningTimers.delete(timer)
        chatStore.deleteMsg(msgId)
      }, ttl)
      burningTimers.add(timer)
    }
  }

  watch(
    currentSessionRoomId,
    (roomId) => {
      // 渲染 ≥300ms 才视为"已读可见"
      if (burnCheckTimer) clearTimeout(burnCheckTimer)
      burnCheckTimer = setTimeout(() => reportVisibleBurn(roomId), 300)
    },
    { immediate: true }
  )

  /* ---------- 3. 退出即删 ---------- */
  watch(currentSessionRoomId, (toRoomId, fromRoomId) => {
    if (!fromRoomId || fromRoomId === toRoomId) return
    if (getLifecycleSetting().mode !== LIFECYCLE_MODE.DELETE_ON_EXIT) return
    window.$dialog?.warning({
      title: '退出聊天框即删除',
      content: '该会话已开启"退出聊天框即删除"，离开后将双向删除双方聊天记录，且不可恢复。确定离开？',
      positiveText: '离开并双向删除',
      negativeText: '留在会话',
      onPositiveClick: async () => {
        chatStore.clearRoomMessages(fromRoomId)
        await invokeSilently(TauriCommand.LIFECYCLE_DELETE_ROOM, {
          roomId: String(fromRoomId),
          deleteScope: 1
        })
      },
      onNegativeClick: () => {
        // 留在会话：恢复会话选中
        globalStore.updateCurrentSessionRoomId?.(fromRoomId)
      }
    })
  })

  return {}
}
