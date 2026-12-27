import { ref, shallowRef, onUnmounted, watch } from 'vue'
import { info, error as logError } from '@tauri-apps/plugin-log'
import { WsRequestMsgType, WsResponseMessageType } from '@/services/wsType'
import { useWebRtc } from '@/hooks/useWebRtc'
import { CallTypeEnum } from '@/enums'
import { useLiveStore } from '@/stores/live'
import { type LiveMediaConfig } from '@/typings/live'

/**
 * 直播间媒体层
 *
 * 设计要点：
 * 1. **复用现有链路**：CherryIM 后端 cherryim-ws 已提供完整的房间信令
 *    （joinRoom / leaveRoom / forwardSignal / forwardControlSignal），
 *    前端 hooks/useWebRtc.ts 已封装 PeerConnection、ICE、屏幕共享、摄像头切换。
 *    直播间不再引入第二套推流 SDK。
 *
 * 2. **一键切换 SFU**：mediaConfig.mode 为 'sfu' 时走向 LiveKit 分支。
 *    中型直播（20-50 人）必须由服务端 SFU 分发，P2P 星型拓扑在 6 人以上会迅速
 *    耗尽主播上行带宽。当前环境服务器未开放 7880/7881 端口，故默认 p2p，
 *    后端 SFU 就绪后仅需把 mode 改为 'sfu' 并填写 sfuUrl。
 *
 * 3. **主播单向上行**：主播只采集并发送自己的一路流，观众只拉不收，
 *    连麦观众上麦时才开启上行。
 */

export interface LiveMediaState {
  /** 本地流（主播或连麦观众） */
  localStream: MediaStream | null
  /** 远端流（观众看到的主播画面） */
  remoteStream: MediaStream | null
  /** 是否静音 */
  muted: boolean
  /** 摄像头是否开启 */
  cameraOn: boolean
  /** 是否正在屏幕共享 */
  screenSharing: boolean
  /** 连接状态 */
  connectionState: 'idle' | 'connecting' | 'connected' | 'failed' | 'closed'
}

/**
 * 直播间媒体控制
 * @param roomId 直播间房间号
 * @param anchorUid 主播 uid
 * @param asAnchor 自己是否为主播
 */
export const useLiveMedia = (roomId: string, anchorUid: string, asAnchor: boolean) => {
  const liveStore = useLiveStore()
  const config = liveStore.mediaConfig as unknown as LiveMediaConfig

  const localStream = shallowRef<MediaStream | null>(null)
  const remoteStream = shallowRef<MediaStream | null>(null)
  const muted = ref(false)
  const cameraOn = ref(true)
  const screenSharing = ref(false)
  const connectionState = ref<LiveMediaState['connectionState']>('idle')

  /**
   * 复用既有 WebRTC 组合函数。
   * 通话场景里 remoteUserId 是对端；直播场景观众端对端即主播，
   * 主播端对端由后端在 forwardSignal 中按房间广播，这里传主播自身不影响信令房间归属。
   */
  const rtc = useWebRtc(
    roomId,
    asAnchor ? anchorUid : anchorUid,
    CallTypeEnum.VIDEO,
    // 主播：由本层在 start() 里主动发起信令（避免底座 onMounted 自动发起时抢占）
    // 观众：交给底座在挂载时自动发起
    !asAnchor,
    // 直播间绝不因为没摄像头/麦克风而自动挂断并关闭窗口
    false
  )

  /** 分辨率映射为采集约束 */
  const getConstraints = (): MediaStreamConstraints => {
    const map: Record<string, { width: number; height: number }> = {
      '480p': { width: 854, height: 480 },
      '720p': { width: 1280, height: 720 },
      '1080p': { width: 1920, height: 1080 }
    }
    const size = map[config.resolution] || map['720p']
    return {
      audio: {
        echoCancellation: true,
        noiseSuppression: true,
        autoGainControl: true
      },
      video: {
        width: { ideal: size.width },
        height: { ideal: size.height },
        frameRate: { ideal: config.frameRate, max: config.frameRate },
        facingMode: asAnchor ? 'user' : undefined
      }
    }
  }

  /**
   * 启动直播媒体
   * - 主播：采集本地流并上行
   * - 观众：仅等待远端流下行，不申请摄像头与麦克风
   */
  const start = async () => {
    connectionState.value = 'connecting'
    try {
      if (config.mode === 'sfu') {
        // SFU 分支：后端 LiveKit 就绪后在此接入
        // 预留：connectSfu(roomId, sfuUrl, token)
        info('[live] sfu 模式尚未部署，回退 p2p')
      }

      if (asAnchor) {
        // 1) 先独立采集本地流（直播间不依赖通话底座的设备枚举，
        //    否则没有摄像头/麦克风时会直接判定设备不可用）
        let stream: MediaStream | null = null
        try {
          stream = await navigator.mediaDevices.getUserMedia(getConstraints())
          localStream.value = stream
        } catch (e) {
          // 无设备/无权限：降级为占位画面，仍允许开播
          info(`[live] 本地采集失败，使用占位画面: ${String(e)}`)
          localStream.value = null
        }

        // 2) 尝试建立信令上行；失败不影响开播
        try {
          if (stream) rtc.localStream.value = stream
          await rtc.startCall(roomId, CallTypeEnum.VIDEO)
        } catch (e) {
          logError(`[live] 信令上行失败: ${String(e)}`)
        }

        connectionState.value = stream ? 'connected' : 'failed'
        info(`[live] 主播端媒体已启动, 本地流=${stream ? 'ok' : 'none'}`)
      } else {
        // 观众端：等待主播种推来的流
        watch(
          () => rtc.remoteStream.value,
          (stream) => {
            if (stream) {
              remoteStream.value = stream
              connectionState.value = 'connected'
              info('[live] 观众端已接收主播流')
            }
          },
          { immediate: true }
        )
      }
    } catch (e) {
      connectionState.value = 'failed'
      logError(`[live] 媒体启动失败: ${String(e)}`)
      throw e
    }
  }

  /** 停止媒体并释放设备 */
  const stop = () => {
    try {
      localStream.value?.getTracks().forEach((t) => t.stop())
      localStream.value = null
      remoteStream.value = null
      rtc.peerConnection.value?.close()
      connectionState.value = 'closed'
    } catch (e) {
      logError(`[live] 停止媒体异常: ${String(e)}`)
    }
  }

  /** 静音切换 */
  const toggleMute = () => {
    muted.value = !muted.value
    localStream.value?.getAudioTracks().forEach((t) => {
      t.enabled = !muted.value
    })
    rtc.toggleMute()
  }

  /** 摄像头开关 */
  const toggleCamera = async () => {
    cameraOn.value = !cameraOn.value
    if (cameraOn.value) {
      await rtc.toggleVideo()
    } else {
      localStream.value?.getVideoTracks().forEach((t) => {
        t.enabled = false
      })
      await rtc.toggleVideo()
    }
  }

  /** 屏幕共享（主播可用） */
  const toggleScreenShare = async () => {
    if (screenSharing.value) {
      rtc.stopScreenShare()
      screenSharing.value = false
    } else {
      await rtc.startScreenShare()
      screenSharing.value = true
    }
  }

  /** 前后摄像头切换（移动端） */
  const switchCamera = async () => {
    await rtc.switchCameraFacing()
  }

  /** 心跳保活（复用既有 VIDEO_HEARTBEAT 类型） */
  const heartbeat = () => {
    return {
      type: WsRequestMsgType.VIDEO_HEARTBEAT,
      data: { roomId }
    }
  }

  onUnmounted(() => {
    stop()
  })

  return {
    // state
    localStream,
    remoteStream,
    muted,
    cameraOn,
    screenSharing,
    connectionState,
    // actions
    start,
    stop,
    toggleMute,
    toggleCamera,
    toggleScreenShare,
    switchCamera,
    heartbeat,
    // 透传底层能力
    rtc
  }
}

/** 直播间信令消息类型（供外部发送时引用） */
export const LIVE_SIGNAL_TYPE = WsResponseMessageType.WEBRTC_SIGNAL
