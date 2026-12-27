<script setup lang="ts">
/**
 * PC 端直播间主页面
 *
 * 三种状态：
 * - square：直播广场（列表 + 开播入口）
 * - prepare：开播准备（标题/封面/分类 + 摄像头预览）
 * - living：直播进行中（LiveStage）
 */
import { ref, onMounted } from 'vue'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
import LiveSquare from '@/components/live/LiveSquare.vue'
import LivePrepare from '@/components/live/LivePrepare.vue'
import LiveStage from '@/components/live/LiveStage.vue'
import { useLiveStore } from '@/stores/live'
import { LiveStatusEnum, type LiveRoomInfo } from '@/typings/live'

type PageState = 'square' | 'prepare' | 'living'

const liveStore = useLiveStore()

const state = ref<PageState>('square')
/** 当前房间（观看时来自列表，开播时为自建） */
const currentRoom = ref<LiveRoomInfo | null>(null)
/** 是否主播视角 */
const asAnchor = ref(false)
/** 房间号（本地生成，用于承载 WS 信令房间） */
const roomId = ref('')

/** 生成直播间房号 */
const genRoomId = () => {
  const uid = liveStore.myUid || 'u'
  return `live_${uid}_${Date.now().toString(36)}`
}

/** 进入已有直播间（观众） */
const onEnterRoom = (room: LiveRoomInfo) => {
  currentRoom.value = room
  roomId.value = room.roomId
  asAnchor.value = false
  liveStore.enterRoom(room, false)
  state.value = 'living'
}

/** 打开开播准备 */
const onCreate = () => {
  state.value = 'prepare'
}

/** 提交开播准备，进入直播 */
const onPrepareSubmit = (payload: { title: string; cover: string; category: string }) => {
  const rid = genRoomId()
  const room: LiveRoomInfo = {
    roomId: rid,
    title: payload.title,
    anchorUid: liveStore.myUid,
    anchorName: liveStore.myName,
    anchorAvatar: liveStore.myAvatar,
    cover: payload.cover,
    status: LiveStatusEnum.LIVING,
    startTime: Date.now(),
    onlineCount: 1,
    totalViewers: 1,
    likeCount: 0,
    category: payload.category
  }
  currentRoom.value = room
  roomId.value = rid
  asAnchor.value = true
  liveStore.enterRoom(room, true)
  // 把新房间加入本地列表，供广场展示
  if (!liveStore.roomList.some((r) => r.roomId === rid)) {
    liveStore.roomList.unshift(room)
  }
  state.value = 'living'
}

/** 取消开播 */
const onPrepareCancel = () => {
  state.value = 'square'
}

/** 退出直播间 */
const onExit = () => {
  if (currentRoom.value) {
    if (asAnchor.value) {
      // 主播结束/退出：自己创建的房间标记为已结束
      const r = liveStore.roomList.find((x) => x.roomId === currentRoom.value!.roomId)
      if (r) r.status = LiveStatusEnum.ENDED
    } else {
      // 观众退出：只离开，不能改动他人的直播间状态
      liveStore.syncRoomStatus(currentRoom.value.roomId, LiveStatusEnum.LIVING)
    }
  }
  liveStore.leaveRoom()
  currentRoom.value = null
  asAnchor.value = false
  state.value = 'square'
}

/** 直播结束 */
const onEnded = () => {
  onExit()
}

onMounted(async () => {
  // 本窗口由侧栏以 visible:false 创建，需在页面渲染后主动显示
  try {
    const currentWindow = WebviewWindow.getCurrent()
    if (currentWindow) await currentWindow.show()
  } catch {
    // 非 Tauri 环境（如浏览器调试）忽略
  }
})
</script>

<template>
  <div class="live-page">
    <LiveSquare v-if="state === 'square'" @enter="onEnterRoom" @create="onCreate" />
    <LivePrepare v-else-if="state === 'prepare'" @submit="onPrepareSubmit" @cancel="onPrepareCancel" />
    <LiveStage v-else :room-id="roomId" :as-anchor="asAnchor" @exit="onExit" @ended="onEnded" />
  </div>
</template>

<style scoped lang="scss">
.live-page {
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: #0d0f14;
}
</style>
