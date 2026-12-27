<script setup lang="ts">
/**
 * 移动端直播间页面
 *
 * 复用 PC 端的 LiveStage / LiveSquare / LivePrepare 组件，
 * 通过 compact 属性切换为竖屏紧凑布局。
 * 移动端补充：全屏横屏切换、返回手势拦截。
 */
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import LiveSquare from '@/components/live/LiveSquare.vue'
import LivePrepare from '@/components/live/LivePrepare.vue'
import LiveStage from '@/components/live/LiveStage.vue'
import { useLiveStore } from '@/stores/live'
import { LiveStatusEnum, type LiveRoomInfo } from '@/typings/live'

type PageState = 'square' | 'prepare' | 'living'

const { t } = useI18n()
const router = useRouter()
const liveStore = useLiveStore()

const state = ref<PageState>('square')
const currentRoom = ref<LiveRoomInfo | null>(null)
const asAnchor = ref(false)
const roomId = ref('')

/** 是否横屏全屏观看 */
const landscape = ref(false)

const genRoomId = () => {
  const uid = liveStore.myUid || 'u'
  return `live_${uid}_${Date.now().toString(36)}`
}

const onEnterRoom = (room: LiveRoomInfo) => {
  currentRoom.value = room
  roomId.value = room.roomId
  asAnchor.value = false
  liveStore.enterRoom(room, false)
  state.value = 'living'
}

const onCreate = () => {
  state.value = 'prepare'
}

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
  if (!liveStore.roomList.some((r) => r.roomId === rid)) {
    liveStore.roomList.unshift(room)
  }
  state.value = 'living'
}

const onPrepareCancel = () => {
  state.value = 'square'
}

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
  landscape.value = false
  state.value = 'square'
}

const onEnded = () => {
  onExit()
}

/** 横屏切换：优先使用系统方向锁，降级为旋转布局 */
const toggleLandscape = async () => {
  landscape.value = !landscape.value
  try {
    const orientation = window.screen?.orientation as unknown as { lock?: (o: string) => Promise<void> } | undefined
    if (landscape.value && orientation?.lock) {
      await orientation.lock('landscape')
    } else if (!landscape.value) {
      const anyOrientation = window.screen?.orientation as unknown as { unlock?: () => void } | undefined
      anyOrientation?.unlock?.()
    }
  } catch {
    // 部分 WebView 不支持方向锁，仅依赖 CSS 旋转
  }
}

/** 返回处理：直播中就退出直播，否则回上一页 */
const onBack = () => {
  if (state.value === 'living') {
    onExit()
    return
  }
  if (state.value === 'prepare') {
    state.value = 'square'
    return
  }
  router.back()
}

const stageClass = computed(() =>
  landscape.value ? 'live-mobile-page__stage is-landscape' : 'live-mobile-page__stage'
)

onMounted(() => {
  // 拦截安卓物理返回键（capacitor/tauri webview 会派发 popstate）
  window.addEventListener('popstate', onBack)
})

onUnmounted(() => {
  window.removeEventListener('popstate', onBack)
})
</script>

<template>
  <div class="live-mobile-page">
    <!-- 顶部栏 -->
    <div class="live-mobile-page__nav">
      <button class="live-mobile-page__back" @click="onBack">‹</button>
      <div class="live-mobile-page__nav-title">
        {{ state === 'living' ? currentRoom?.title || t('live.title') : t('live.title') }}
      </div>
      <button v-if="state === 'living'" class="live-mobile-page__land" @click="toggleLandscape">
        {{ landscape ? '⤡' : '⤢' }}
      </button>
      <div v-else class="live-mobile-page__nav-ph" />
    </div>

    <!-- 内容区 -->
    <div :class="stageClass">
      <LiveSquare v-if="state === 'square'" @enter="onEnterRoom" @create="onCreate" />
      <LivePrepare v-else-if="state === 'prepare'" @submit="onPrepareSubmit" @cancel="onPrepareCancel" />
      <LiveStage v-else :room-id="roomId" :as-anchor="asAnchor" compact @exit="onExit" @ended="onEnded" />
    </div>
  </div>
</template>

<style scoped lang="scss">
.live-mobile-page {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100vh;
  height: 100dvh;
  background: #0d0f14;
  color: #fff;
  overflow: hidden;

  &__nav {
    display: flex;
    align-items: center;
    flex: 0 0 auto;
    height: 46px;
    padding: 0 10px;
    gap: 8px;
    background: #0d0f14;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }

  &__back {
    width: 32px;
    height: 32px;
    border: none;
    background: transparent;
    color: #fff;
    font-size: 22px;
    line-height: 1;
    cursor: pointer;
  }

  &__nav-title {
    flex: 1 1 auto;
    text-align: center;
    font-size: 14px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__land {
    width: 32px;
    height: 32px;
    border: none;
    background: transparent;
    color: #fff;
    font-size: 17px;
    cursor: pointer;
  }

  &__nav-ph {
    width: 32px;
    flex: 0 0 auto;
  }

  &__stage {
    flex: 1 1 auto;
    min-height: 0;
    position: relative;

    /* 横屏全屏：旋转 90 度铺满屏幕 */
    &.is-landscape {
      position: fixed;
      inset: 0;
      z-index: 999;
      width: 100vh;
      height: 100vw;
      transform: rotate(90deg) translateY(-100%);
      transform-origin: top left;
    }
  }
}
</style>
