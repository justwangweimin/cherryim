import { Channel, invoke } from '@tauri-apps/api/core'
import { MsgEnum, RoomTypeEnum, TauriCommand } from '@/enums'
import { useGlobalStore } from '@/stores/global'

export type SendMessagePayload = {
  id: string
  roomId: string
  msgType: MsgEnum
  body: unknown
  /** 是否单聊（由统一发送桥自动注入，单聊强制 E2EE） */
  isDirect?: boolean
  /** 单聊对端 uid（由统一发送桥自动注入） */
  peerUid?: string
  /** 生命周期模式 0普通 1双向删除 2阅后即焚 3退出即删（由统一发送桥自动注入） */
  lifecycleMode?: number
  /** 阅后即焚 TTL 毫秒 */
  burnTtlMs?: number
}

export type SendMessageOptions = {
  data: SendMessagePayload
  onSuccess?: (payload: any) => void
  onError?: (msgId: string) => void
}

/**
 * 统一封装 SEND_MSG 的 channel 调用，负责创建/释放监听
 */
export const sendMessageWithChannel = async (options: SendMessageOptions) => {
  const { data, onSuccess, onError } = options
  const successChannel = new Channel<any>()
  const errorChannel = new Channel<string>()
  const noop = () => {}

  const sendPromise = new Promise<void>((resolve, reject) => {
    successChannel.onmessage = (payload) => {
      successChannel.onmessage = noop
      errorChannel.onmessage = noop
      onSuccess?.(payload)
      resolve()
    }
    errorChannel.onmessage = (msgId) => {
      successChannel.onmessage = noop
      errorChannel.onmessage = noop
      onError?.(msgId)
      reject(new Error(msgId || 'send_msg_failed'))
    }
  })

  // 所有发送入口统一经过此桥：按当前会话类型注入 E2EE 标记，杜绝遗漏导致明文降级
  const globalStore = useGlobalStore()
  const session = globalStore.currentSession as unknown as { type?: number; uid?: string } | null
  const isDirect = data.isDirect ?? session?.type === RoomTypeEnum.SINGLE
  const peerUid = data.peerUid ?? (isDirect ? String(session?.uid ?? data.roomId) : undefined)

  // 生命周期模式：读本地设置（SingleChatSidebar 写入）
  let lifecycleMode = data.lifecycleMode
  let burnTtlMs = data.burnTtlMs
  if (lifecycleMode === undefined) {
    try {
      const raw = localStorage.getItem('cherryim_lifecycle_setting')
      if (raw) {
        const parsed = JSON.parse(raw)
        lifecycleMode = parsed.mode ?? 0
        burnTtlMs = parsed.ttl ?? 5000
      }
    } catch {
      /* ignore */
    }
  }

  await invoke(TauriCommand.SEND_MSG, {
    data: { ...data, isDirect, peerUid, lifecycleMode: lifecycleMode ?? 0, burnTtlMs },
    successChannel,
    errorChannel
  })

  await sendPromise
}
