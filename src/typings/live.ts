/**
 * 直播间类型定义
 *
 * 说明：CherryIM 后端已有成熟的 WebRTC 房间信令能力
 * （cherryim-ws 模块：joinRoom / leaveRoom / forwardSignal / forwardControlSignal /
 * getRoomMembers / setAllMuted / setScreenSharing 等），
 * 前端 hooks/useWebRtc.ts 也已有完整的 PeerConnection 管理。
 * 直播间在此之上构建，不引入额外推流 SDK。
 */

/** 直播间角色 */
export enum LiveRoleEnum {
  /** 主播 */
  ANCHOR = 1,
  /** 观众 */
  AUDIENCE = 2
}

/** 直播间状态 */
export enum LiveStatusEnum {
  /** 未开播 */
  IDLE = 0,
  /** 直播中 */
  LIVING = 1,
  /** 已结束 */
  ENDED = 2
}

/** 直播间消息类型 */
export enum LiveMsgTypeEnum {
  /** 弹幕聊天 */
  CHAT = 'chat',
  /** 进入直播间 */
  JOIN = 'join',
  /** 离开直播间 */
  LEAVE = 'leave',
  /** 点赞 */
  LIKE = 'like',
  /** 礼物 */
  GIFT = 'gift',
  /** 系统提示 */
  SYSTEM = 'system',
  /** 连麦申请 */
  MIC_APPLY = 'micApply',
  /** 连麦接受 */
  MIC_ACCEPT = 'micAccept',
  /** 连麦拒绝 */
  MIC_REJECT = 'micReject',
  /** 下麦 */
  MIC_OFF = 'micOff'
}

/** 直播间观众 */
export interface LiveAudience {
  uid: string
  name: string
  avatar: string
  /** 是否在麦上 */
  onMic?: boolean
  /** 是否被禁言 */
  muted?: boolean
  /** 进入时间 */
  joinTime: number
}

/** 直播间信息 */
export interface LiveRoomInfo {
  /** 房间 ID，复用 IM 的 roomId */
  roomId: string
  /** 直播标题 */
  title: string
  /** 主播 uid */
  anchorUid: string
  /** 主播昵称 */
  anchorName: string
  /** 主播头像 */
  anchorAvatar: string
  /** 封面地址 */
  cover?: string
  /** 直播状态 */
  status: LiveStatusEnum
  /** 开播时间 */
  startTime: number
  /** 结束时间 */
  endTime?: number
  /** 在线人数 */
  onlineCount: number
  /** 累计观看人数 */
  totalViewers: number
  /** 点赞数 */
  likeCount: number
  /** 直播分类 */
  category?: string
}

/** 直播间聊天消息 */
export interface LiveMessage {
  id: string
  type: LiveMsgTypeEnum
  /** 发送者 uid */
  uid: string
  /** 发送者昵称 */
  name: string
  /** 发送者头像 */
  avatar?: string
  /** 文本内容 */
  content: string
  /** 礼物 ID */
  giftId?: string
  /** 礼物数量 */
  giftCount?: number
  /** 时间戳 */
  time: number
  /** 是否是自己发的 */
  self?: boolean
}

/** 礼物定义 */
export interface LiveGift {
  id: string
  name: string
  /** emoji 图标 */
  icon: string
  /** 价格（积分） */
  price: number
  /** 动效等级 1-3 */
  level: 1 | 2 | 3
}

/** 直播间配置（媒体层可切换） */
export interface LiveMediaConfig {
  /**
   * 传输模式：
   * - p2p：复用现有 WebRTC 直连，无需部署，适合 ≤6 人
   * - sfu：接入 LiveKit 等 SFU，需服务器部署，支持 20-50+ 人
   */
  mode: 'p2p' | 'sfu'
  /** SFU 服务地址（mode=sfu 时生效） */
  sfuUrl?: string
  /** 视频分辨率 */
  resolution: '480p' | '720p' | '1080p'
  /** 帧率 */
  frameRate: 15 | 24 | 30
}

/** 直播弹幕颜色池 */
export const LIVE_DANMAKU_COLORS = ['#ffffff', '#ffd666', '#8ec5ff', '#a0f0b0', '#ffb3c8', '#d3b8ff'] as const
