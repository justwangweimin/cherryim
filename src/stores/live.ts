import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { StoresEnum } from '@/enums'
import {
  LiveMsgTypeEnum,
  LiveRoleEnum,
  LiveStatusEnum,
  type LiveAudience,
  type LiveGift,
  type LiveMediaConfig,
  type LiveMessage,
  type LiveRoomInfo
} from '@/typings/live'
import { useUserStore } from '@/stores/user'

/**
 * 直播间状态管理
 *
 * 职责：
 * 1. 直播间列表与当前直播间信息
 * 2. 观众进出、在线人数
 * 3. 弹幕消息流（含节流与上限）
 * 4. 点赞、礼物动效队列
 * 5. 主播管理：禁言、踢人、全体静音、连麦审批
 *
 * 媒体流本身由 hooks/useLiveMedia.ts 管理，本 store 不做音视频处理。
 */

/** 弹幕最大保留条数 */
const MAX_MESSAGES = 200
/** 点赞动效队列上限 */
const MAX_FLOATING = 40

/** 礼物清单 */
export const LIVE_GIFTS: LiveGift[] = [
  { id: 'rose', name: '玫瑰', icon: '🌹', price: 1, level: 1 },
  { id: 'beer', name: '啤酒', icon: '🍺', price: 2, level: 1 },
  { id: 'lollipop', name: '棒棒糖', icon: '🍭', price: 3, level: 1 },
  { id: 'cake', name: '蛋糕', icon: '🎂', price: 9, level: 2 },
  { id: 'rocket', name: '火箭', icon: '🚀', price: 66, level: 3 },
  { id: 'crown', name: '皇冠', icon: '👑', price: 188, level: 3 }
]

let msgSeq = 0
const nextMsgId = () => `live_msg_${Date.now()}_${msgSeq++}`

export const useLiveStore = defineStore(
  StoresEnum.LIVE,
  () => {
    const userStore = useUserStore()

    /** 我的 uid */
    const myUid = computed(() => String(userStore.userInfo?.uid ?? ''))
    const myName = computed(() => userStore.userInfo?.name || '我')
    const myAvatar = computed(() => userStore.userInfo?.avatar || '')

    /** 直播列表 */
    const roomList = ref<LiveRoomInfo[]>([])
    /** 当前直播间 */
    const room = ref<LiveRoomInfo | null>(null)
    /** 我的角色 */
    const role = ref<LiveRoleEnum>(LiveRoleEnum.AUDIENCE)
    /** 观众列表（含主播） */
    const audiences = ref<LiveAudience[]>([])
    /** 弹幕与系统消息 */
    const messages = ref<LiveMessage[]>([])
    /** 点赞漂浮动效队列 */
    const floatingLikes = ref<{ id: string; x: number; color: string }[]>([])
    /** 礼物飘屏队列 */
    const giftBanners = ref<{ id: string; gift: LiveGift; count: number; name: string }[]>([])
    /** 被禁言的用户 uid 集合 */
    const mutedUids = ref<Set<string>>(new Set())
    /** 申请连麦的观众 */
    const micApplicants = ref<LiveAudience[]>([])
    /** 媒体配置 */
    const mediaConfig = ref<LiveMediaConfig>({
      mode: 'p2p',
      resolution: '720p',
      frameRate: 24
    })
    /** 是否在直播中（本地状态，服务端为准） */
    const isLiving = computed(() => room.value?.status === LiveStatusEnum.LIVING)
    /** 我是否为主播 */
    const isAnchor = computed(() => role.value === LiveRoleEnum.ANCHOR)

    /** 重置当前直播间状态 */
    const resetRoom = () => {
      room.value = null
      role.value = LiveRoleEnum.AUDIENCE
      audiences.value = []
      messages.value = []
      floatingLikes.value = []
      giftBanners.value = []
      mutedUids.value = new Set()
      micApplicants.value = []
    }

    /** 进入直播间 */
    const enterRoom = (info: LiveRoomInfo, isAnchorRole = false) => {
      room.value = { ...info, status: LiveStatusEnum.LIVING }
      role.value = isAnchorRole ? LiveRoleEnum.ANCHOR : LiveRoleEnum.AUDIENCE
      audiences.value = [
        {
          uid: info.anchorUid,
          name: info.anchorName,
          avatar: info.anchorAvatar,
          joinTime: info.startTime
        }
      ]
      messages.value = []
      pushSystemMessage(isAnchorRole ? '直播已开始' : `欢迎来到 ${info.anchorName} 的直播间`)
    }

    /** 离开直播间 */
    const leaveRoom = () => {
      resetRoom()
    }

    /** 追加消息（自动裁剪） */
    const appendMessage = (msg: Omit<LiveMessage, 'id' | 'time'> & { time?: number }) => {
      const item: LiveMessage = {
        ...msg,
        id: nextMsgId(),
        time: msg.time ?? Date.now(),
        self: msg.uid === myUid.value
      }
      messages.value.push(item)
      if (messages.value.length > MAX_MESSAGES) {
        messages.value.splice(0, messages.value.length - MAX_MESSAGES)
      }
      return item
    }

    /** 系统提示 */
    const pushSystemMessage = (content: string) => {
      return appendMessage({
        type: LiveMsgTypeEnum.SYSTEM,
        uid: 'system',
        name: '系统',
        content
      })
    }

    /** 发送弹幕（本地回显，实际发送由组件调用 WS） */
    const sendDanmaku = (content: string) => {
      const text = content.trim()
      if (!text) return null
      return appendMessage({
        type: LiveMsgTypeEnum.CHAT,
        uid: myUid.value,
        name: myName.value,
        avatar: myAvatar.value,
        content: text
      })
    }

    /** 收到他人弹幕 */
    const receiveDanmaku = (uid: string, name: string, avatar: string, content: string) => {
      return appendMessage({
        type: LiveMsgTypeEnum.CHAT,
        uid,
        name,
        avatar,
        content
      })
    }

    /** 观众进入 */
    const onAudienceJoin = (aud: LiveAudience) => {
      if (audiences.value.some((a) => a.uid === aud.uid)) return
      audiences.value.push(aud)
      if (room.value) room.value.onlineCount = audiences.value.length
      appendMessage({
        type: LiveMsgTypeEnum.JOIN,
        uid: aud.uid,
        name: aud.name,
        avatar: aud.avatar,
        content: `${aud.name} 进入直播间`
      })
    }

    /** 观众离开 */
    const onAudienceLeave = (uid: string) => {
      const idx = audiences.value.findIndex((a) => a.uid === uid)
      if (idx === -1) return
      const [left] = audiences.value.splice(idx, 1)
      if (room.value) room.value.onlineCount = Math.max(1, audiences.value.length)
      appendMessage({
        type: LiveMsgTypeEnum.LEAVE,
        uid,
        name: left.name,
        content: `${left.name} 离开直播间`
      })
    }

    /** 点赞（带漂浮动效） */
    const sendLike = (count = 1) => {
      if (room.value) room.value.likeCount += count
      for (let i = 0; i < Math.min(count, 5); i++) {
        const item = {
          id: `like_${Date.now()}_${i}_${Math.random().toString(36).slice(2, 7)}`,
          x: 10 + Math.random() * 70,
          color: ['#ff5a7a', '#ff8fab', '#ffd166', '#8ec5ff'][Math.floor(Math.random() * 4)]
        }
        floatingLikes.value.push(item)
        if (floatingLikes.value.length > MAX_FLOATING) {
          floatingLikes.value.splice(0, floatingLikes.value.length - MAX_FLOATING)
        }
        window.setTimeout(() => {
          const idx = floatingLikes.value.findIndex((f) => f.id === item.id)
          if (idx > -1) floatingLikes.value.splice(idx, 1)
        }, 2600)
      }
    }

    /** 送礼 */
    const sendGift = (gift: LiveGift, count = 1) => {
      const banner = {
        id: `gift_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
        gift,
        count,
        name: myName.value
      }
      giftBanners.value.push(banner)
      appendMessage({
        type: LiveMsgTypeEnum.GIFT,
        uid: myUid.value,
        name: myName.value,
        avatar: myAvatar.value,
        content: `送出 ${gift.name} ×${count}`,
        giftId: gift.id,
        giftCount: count
      })
      window.setTimeout(() => {
        const idx = giftBanners.value.findIndex((b) => b.id === banner.id)
        if (idx > -1) giftBanners.value.splice(idx, 1)
      }, 3600)
    }

    /** 主播：禁言/解禁 */
    const toggleMuteAudience = (uid: string) => {
      const next = new Set(mutedUids.value)
      if (next.has(uid)) {
        next.delete(uid)
        pushSystemMessage(`已解除对该用户的禁言`)
      } else {
        next.add(uid)
        pushSystemMessage(`已禁言该用户`)
      }
      mutedUids.value = next
      const aud = audiences.value.find((a) => a.uid === uid)
      if (aud) aud.muted = next.has(uid)
    }

    /** 主播：踢出观众 */
    const kickAudience = (uid: string) => {
      const aud = audiences.value.find((a) => a.uid === uid)
      onAudienceLeave(uid)
      if (aud) pushSystemMessage(`${aud.name} 已被主播移出直播间`)
    }

    /** 观众：申请连麦 */
    const applyMic = () => {
      appendMessage({
        type: LiveMsgTypeEnum.MIC_APPLY,
        uid: myUid.value,
        name: myName.value,
        avatar: myAvatar.value,
        content: `${myName.value} 申请连麦`
      })
    }

    /** 主播收到连麦申请 */
    const onMicApply = (aud: LiveAudience) => {
      if (micApplicants.value.some((a) => a.uid === aud.uid)) return
      micApplicants.value.push(aud)
      appendMessage({
        type: LiveMsgTypeEnum.MIC_APPLY,
        uid: aud.uid,
        name: aud.name,
        avatar: aud.avatar,
        content: `${aud.name} 申请连麦`
      })
    }

    /** 主播：同意连麦 */
    const acceptMic = (uid: string) => {
      const idx = micApplicants.value.findIndex((a) => a.uid === uid)
      if (idx > -1) micApplicants.value.splice(idx, 1)
      const aud = audiences.value.find((a) => a.uid === uid)
      if (aud) aud.onMic = true
      pushSystemMessage(`${aud?.name || '观众'} 已上麦`)
    }

    /** 主播：拒绝连麦 */
    const rejectMic = (uid: string) => {
      const idx = micApplicants.value.findIndex((a) => a.uid === uid)
      if (idx > -1) micApplicants.value.splice(idx, 1)
      const aud = audiences.value.find((a) => a.uid === uid)
      pushSystemMessage(`已拒绝 ${aud?.name || '观众'} 的连麦申请`)
    }

    /** 下麦 */
    const offMic = (uid: string) => {
      const aud = audiences.value.find((a) => a.uid === uid)
      if (aud) aud.onMic = false
      pushSystemMessage(`${aud?.name || '观众'} 已下麦`)
    }

    /** 同步房间在广场列表中的状态（列表会被持久化，不同步会残留「直播中」卡片） */
    const syncRoomStatus = (roomId: string, status: LiveStatusEnum) => {
      const item = roomList.value.find((r) => r.roomId === roomId)
      if (item) item.status = status
    }

    /** 清理广场列表中已结束或已过期的房间（本地无服务端列表接口，持久化会残留脏数据） */
    const pruneRoomList = (maxAgeMs = 6 * 60 * 60 * 1000) => {
      const now = Date.now()
      roomList.value = roomList.value.filter(
        (r) => r.status === LiveStatusEnum.LIVING && now - (r.startTime || 0) < maxAgeMs
      )
    }

    /** 结束直播 */
    const endLive = () => {
      if (room.value) {
        room.value.status = LiveStatusEnum.ENDED
        room.value.endTime = Date.now()
        syncRoomStatus(room.value.roomId, LiveStatusEnum.ENDED)
      }
      pushSystemMessage('直播已结束')
    }

    return {
      // state
      roomList,
      room,
      role,
      audiences,
      messages,
      floatingLikes,
      giftBanners,
      mutedUids,
      micApplicants,
      mediaConfig,
      // computed
      myUid,
      myName,
      myAvatar,
      isLiving,
      isAnchor,
      // actions
      resetRoom,
      enterRoom,
      leaveRoom,
      syncRoomStatus,
      pruneRoomList,
      appendMessage,
      pushSystemMessage,
      sendDanmaku,
      receiveDanmaku,
      onAudienceJoin,
      onAudienceLeave,
      sendLike,
      sendGift,
      toggleMuteAudience,
      kickAudience,
      applyMic,
      onMicApply,
      acceptMic,
      rejectMic,
      offMic,
      endLive
    }
  },
  {
    /**
     * 直播状态全部是会话内临时数据（房间、观众、弹幕、送礼队列），
     * 且没有服务端房间列表可校验，持久化会让已结束的直播间在下次启动时
     * 继续以「直播中」出现在广场，故本 store 不持久化。
     */
    persist: false
  }
)
