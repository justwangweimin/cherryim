<script setup lang="ts">
/**
 * 直播间（PC 端与三端共用的核心舞台）
 *
 * 结构：
 * 左：视频舞台（主播画面 / 本地预览）+ 顶部直播间信息 + 底部操作栏
 * 右：弹幕消息流 + 观众列表 + 连麦申请 + 礼物面板
 *
 * 媒体由 useLiveMedia 驱动，业务状态由 useLiveStore 驱动。
 */
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { useLiveStore, LIVE_GIFTS } from '@/stores/live'
import { useLiveMedia } from '@/hooks/useLiveMedia'
import { LiveMsgTypeEnum, LiveRoleEnum, type LiveAudience, type LiveGift } from '@/typings/live'

const props = withDefaults(
  defineProps<{
    /** 房间 id */
    roomId?: string
    /** 是否主播视角 */
    asAnchor?: boolean
    /** 移动端紧凑布局 */
    compact?: boolean
  }>(),
  { roomId: '', asAnchor: false, compact: false }
)

const emit = defineEmits<{
  (e: 'exit'): void
  (e: 'ended'): void
}>()

const { t } = useI18n()
const router = useRouter()
const liveStore = useLiveStore()

/** 当前房间（store 为空时用占位信息，便于独立路由直接进入） */
const room = computed(() => liveStore.room)
const isAnchor = computed(() => liveStore.role === LiveRoleEnum.ANCHOR)
const messages = computed(() => liveStore.messages)
const audiences = computed(() => liveStore.audiences)
const floatingLikes = computed(() => liveStore.floatingLikes)
const giftBanners = computed(() => liveStore.giftBanners)
const micApplicants = computed(() => liveStore.micApplicants)

/** 弹幕输入 */
const danmaku = ref('')
const msgListRef = ref<HTMLElement | null>(null)
/** 礼物面板显隐 */
const showGiftPanel = ref(false)
/** 观众列表显隐 */
const showAudience = ref(false)
/** 连麦申请面板 */
const showMicPanel = ref(false)
/** 直播时长 */
const duration = ref(0)
let durationTimer: number | null = null

/** 媒体层 */
const media = useLiveMedia(props.roomId || room.value?.roomId || '', room.value?.anchorUid || '', isAnchor.value)

const localVideoRef = ref<HTMLVideoElement | null>(null)
const remoteVideoRef = ref<HTMLVideoElement | null>(null)

/** 绑定视频流到 video 标签 */
const bindStream = (el: HTMLVideoElement | null, stream: MediaStream | null) => {
  if (!el) return
  if (el.srcObject !== stream) {
    el.srcObject = stream
  }
}

watch(
  () => media.localStream.value,
  (s) => bindStream(localVideoRef.value, s),
  { immediate: true }
)
watch(
  () => media.remoteStream.value,
  (s) => bindStream(remoteVideoRef.value, s),
  { immediate: true }
)

/** 消息自动滚到底 */
const scrollToBottom = async () => {
  await nextTick()
  const el = msgListRef.value
  if (el) el.scrollTop = el.scrollHeight
}
watch(() => messages.value.length, scrollToBottom)

/** 发送弹幕 */
const onSend = () => {
  const text = danmaku.value.trim()
  if (!text) return
  liveStore.sendDanmaku(text)
  danmaku.value = ''
  scrollToBottom()
}

/** 点赞 */
let likeTimer: number | null = null
let likeCount = 0
const onLike = () => {
  likeCount++
  if (likeTimer) return
  likeTimer = window.setInterval(() => {
    if (likeCount <= 0) {
      window.clearInterval(likeTimer!)
      likeTimer = null
      return
    }
    liveStore.sendLike(1)
    likeCount--
  }, 180)
}

/** 送礼 */
const onSendGift = (gift: LiveGift) => {
  liveStore.sendGift(gift, 1)
  showGiftPanel.value = false
}

/** 主播端操作 */
const onToggleMuteAudience = (aud: LiveAudience) => liveStore.toggleMuteAudience(aud.uid)
const onKick = (aud: LiveAudience) => {
  if (window.confirm(t('live.kickConfirm'))) liveStore.kickAudience(aud.uid)
}
const onAcceptMic = (aud: LiveAudience) => {
  liveStore.acceptMic(aud.uid)
  showMicPanel.value = false
}
const onRejectMic = (aud: LiveAudience) => liveStore.rejectMic(aud.uid)

/** 观众端申请连麦 */
const onApplyMic = () => {
  liveStore.applyMic()
}

/** 结束直播 */
const onEndLive = () => {
  liveStore.endLive()
  media.stop()
  emit('ended')
}

/** 退出直播间 */
const onExit = () => {
  media.stop()
  liveStore.leaveRoom()
  emit('exit')
  if (router.currentRoute.value.path.includes('/live')) {
    router.back()
  }
}

/** 弹幕消息渲染样式 */
const msgClass = (type: LiveMsgTypeEnum) => {
  if (type === LiveMsgTypeEnum.SYSTEM) return 'text-[#ffd666]'
  if (type === LiveMsgTypeEnum.JOIN) return 'text-[#8ec5ff]'
  if (type === LiveMsgTypeEnum.LEAVE) return 'text-white/40'
  if (type === LiveMsgTypeEnum.GIFT) return 'text-[#ff9ec4]'
  if (type === LiveMsgTypeEnum.MIC_APPLY) return 'text-[#a0f0b0]'
  return 'text-white/90'
}

const formatDuration = (sec: number) => {
  const h = Math.floor(sec / 3600)
  const m = Math.floor((sec % 3600) / 60)
  const s = sec % 60
  const pad = (n: number) => String(n).padStart(2, '0')
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`
}

onMounted(async () => {
  if (isAnchor.value) {
    try {
      await media.start()
    } catch {
      liveStore.pushSystemMessage(t('live.deviceDenied'))
    }
  }
  durationTimer = window.setInterval(() => {
    if (liveStore.isLiving) duration.value++
  }, 1000)
})

onUnmounted(() => {
  if (durationTimer) window.clearInterval(durationTimer)
  if (likeTimer) window.clearInterval(likeTimer)
  media.stop()
})

defineExpose({ media, onExit })
</script>

<template>
  <div class="live-root" :class="compact ? 'live-root--compact' : ''">
    <!-- 视频舞台 -->
    <div class="live-stage">
      <!-- 本地预览（主播/连麦） -->
      <video
        v-show="isAnchor || media.localStream.value"
        ref="localVideoRef"
        class="live-video"
        :class="{ 'live-video--mirror': isAnchor && !media.screenSharing.value }"
        autoplay
        playsinline
        muted />
      <!-- 远端主播画面（观众） -->
      <video v-show="!isAnchor" ref="remoteVideoRef" class="live-video" autoplay playsinline />

      <!-- 无画面占位 -->
      <div v-if="!media.localStream.value && !media.remoteStream.value" class="live-placeholder">
        <div class="live-placeholder__avatar">
          {{ (room?.anchorName || '主播').slice(0, 1) }}
        </div>
        <div class="live-placeholder__text">{{ t('live.waiting') }}</div>
      </div>

      <!-- 顶部信息条 -->
      <div class="live-topbar">
        <div class="live-topbar__left">
          <div class="live-avatar">
            <img v-if="room?.anchorAvatar" :src="room.anchorAvatar" alt="" />
            <span v-else>{{ (room?.anchorName || '主').slice(0, 1) }}</span>
          </div>
          <div class="live-meta">
            <div class="live-meta__name">
              {{ room?.anchorName || t('live.anchor') }}
              <span v-if="liveStore.isLiving" class="live-badge">{{ t('live.living') }}</span>
            </div>
            <div class="live-meta__sub">
              {{ room?.onlineCount || 1 }} {{ t('live.onlineCount') }} · {{ formatDuration(duration) }}
            </div>
          </div>
        </div>
        <div class="live-topbar__right">
          <button class="live-icon-btn" :title="t('live.audienceList')" @click="showAudience = !showAudience">
            👥 {{ room?.onlineCount || 1 }}
          </button>
          <button class="live-icon-btn" :title="t('live.likeCount')" @click="onLike">
            ❤️ {{ room?.likeCount || 0 }}
          </button>
          <button
            v-if="isAnchor && micApplicants.length"
            class="live-icon-btn live-icon-btn--alert"
            @click="showMicPanel = !showMicPanel">
            🎤 {{ micApplicants.length }}
          </button>
          <button class="live-icon-btn live-icon-btn--close" @click="onExit">✕</button>
        </div>
      </div>

      <!-- 点赞漂浮动效 -->
      <div class="live-like-layer">
        <span
          v-for="f in floatingLikes"
          :key="f.id"
          class="live-like-float"
          :style="{ left: f.x + '%', color: f.color }">
          ❤
        </span>
      </div>

      <!-- 礼物飘屏 -->
      <div class="live-gift-layer">
        <div v-for="b in giftBanners" :key="b.id" class="live-gift-banner">
          <span class="live-gift-banner__icon">{{ b.gift.icon }}</span>
          <span class="live-gift-banner__text">
            {{ b.name }} {{ t('live.giftSent', { name: b.gift.name, count: b.count }) }}
          </span>
        </div>
      </div>

      <!-- 底部操作栏 -->
      <div class="live-bottombar">
        <div class="live-input-wrap">
          <input
            v-model="danmaku"
            class="live-input"
            :placeholder="t('live.sendDanmaku')"
            maxlength="80"
            @keyup.enter="onSend" />
          <button class="live-send-btn" @click="onSend">{{ t('live.send') }}</button>
        </div>
        <div class="live-actions">
          <button class="live-action-btn" @click="onLike">❤️</button>
          <button class="live-action-btn" @click="showGiftPanel = !showGiftPanel">🎁</button>
          <template v-if="!isAnchor">
            <button class="live-action-btn" @click="onApplyMic">🎤</button>
          </template>
          <template v-else>
            <button class="live-action-btn" :class="{ 'is-off': media.muted.value }" @click="media.toggleMute()">
              {{ media.muted.value ? '🔇' : '🔊' }}
            </button>
            <button class="live-action-btn" @click="media.toggleCamera()">📷</button>
            <button class="live-action-btn" @click="media.toggleScreenShare()">🖥️</button>
            <button class="live-action-btn live-action-btn--danger" @click="onEndLive">{{ t('live.endLive') }}</button>
          </template>
        </div>
      </div>
    </div>

    <!-- 右侧弹幕与列表 -->
    <div class="live-side" :class="{ 'live-side--show': compact }">
      <div ref="msgListRef" class="live-msg-list">
        <div v-for="m in messages" :key="m.id" class="live-msg" :class="msgClass(m.type)">
          <template v-if="m.type === LiveMsgTypeEnum.CHAT">
            <span class="live-msg__name">{{ m.name }}：</span>
            <span class="live-msg__text">{{ m.content }}</span>
          </template>
          <template v-else-if="m.type === LiveMsgTypeEnum.GIFT">
            <span class="live-msg__name">{{ m.name }}</span>
            <span class="live-msg__text">{{ m.content }}</span>
          </template>
          <template v-else>
            <span class="live-msg__text">{{ m.content }}</span>
          </template>
        </div>
        <div v-if="!messages.length" class="live-msg-empty">{{ t('live.sendDanmaku') }}</div>
      </div>

      <!-- 礼物面板 -->
      <div v-if="showGiftPanel" class="live-gift-panel">
        <div class="live-gift-panel__title">{{ t('live.gifts') }}</div>
        <div class="live-gift-grid">
          <button v-for="g in LIVE_GIFTS" :key="g.id" class="live-gift-item" @click="onSendGift(g)">
            <span class="live-gift-item__icon">{{ g.icon }}</span>
            <span class="live-gift-item__name">{{ g.name }}</span>
            <span class="live-gift-item__price">{{ g.price }}</span>
          </button>
        </div>
      </div>

      <!-- 观众列表 -->
      <div v-if="showAudience" class="live-audience-panel">
        <div class="live-panel-title">{{ t('live.audienceList') }} ({{ audiences.length }})</div>
        <div class="live-audience-list">
          <div v-for="a in audiences" :key="a.uid" class="live-audience-item">
            <div class="live-audience-avatar">
              <img v-if="a.avatar" :src="a.avatar" alt="" />
              <span v-else>{{ a.name.slice(0, 1) }}</span>
            </div>
            <span class="live-audience-name">{{ a.name }}</span>
            <span v-if="a.onMic" class="live-audience-tag">{{ t('live.onMic') }}</span>
            <div v-if="isAnchor && a.uid !== liveStore.myUid" class="live-audience-ops">
              <button @click="onToggleMuteAudience(a)">{{ a.muted ? t('live.unmute') : t('live.mute') }}</button>
              <button class="danger" @click="onKick(a)">{{ t('live.kicked') }}</button>
            </div>
          </div>
        </div>
      </div>

      <!-- 连麦申请（主播） -->
      <div v-if="isAnchor && showMicPanel" class="live-mic-panel">
        <div class="live-panel-title">{{ t('live.micApplicants') }}</div>
        <div v-for="a in micApplicants" :key="a.uid" class="live-mic-item">
          <span>{{ a.name }}</span>
          <div class="live-mic-ops">
            <button class="ok" @click="onAcceptMic(a)">{{ t('live.accept') }}</button>
            <button class="no" @click="onRejectMic(a)">{{ t('live.reject') }}</button>
          </div>
        </div>
        <div v-if="!micApplicants.length" class="live-mic-empty">—</div>
      </div>
    </div>
  </div>
</template>

<style scoped lang="scss">
.live-root {
  display: flex;
  width: 100%;
  height: 100%;
  background: #0d0f14;
  color: #fff;
  overflow: hidden;
}

.live-root--compact {
  flex-direction: column;
}

/* ============ 舞台 ============ */
.live-stage {
  position: relative;
  flex: 1 1 auto;
  min-width: 0;
  background: #05070a;
  overflow: hidden;
}

.live-video {
  width: 100%;
  height: 100%;
  object-fit: contain;
  background: #05070a;
}

.live-video--mirror {
  transform: scaleX(-1);
}

.live-placeholder {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  background: radial-gradient(circle at 50% 40%, #1c2430 0%, #0a0d12 70%);
}

.live-placeholder__avatar {
  width: 76px;
  height: 76px;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 30px;
  background: linear-gradient(135deg, #4d6485, #738dab);
}

.live-placeholder__text {
  font-size: 13px;
  color: #ffffff8c;
}

/* ============ 顶部信息 ============ */
.live-topbar {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  background: linear-gradient(180deg, rgba(0, 0, 0, 0.62) 0%, rgba(0, 0, 0, 0) 100%);
  pointer-events: none;

  &__left {
    display: flex;
    align-items: center;
    gap: 10px;
    pointer-events: auto;
  }

  &__right {
    display: flex;
    align-items: center;
    gap: 8px;
    pointer-events: auto;
  }
}

.live-avatar {
  width: 36px;
  height: 36px;
  border-radius: 50%;
  overflow: hidden;
  flex: 0 0 auto;
  background: linear-gradient(135deg, #4d6485, #738dab);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 15px;

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
}

.live-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;

  &__name {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 600;
    color: #fff;
  }

  &__sub {
    font-size: 11px;
    color: #ffffff9e;
  }
}

.live-badge {
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.4px;
  background: linear-gradient(135deg, #ff4d6d, #ff8a5c);
  color: #fff;
}

.live-icon-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: 14px;
  border: none;
  cursor: pointer;
  font-size: 12px;
  color: #fff;
  background: rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(6px);
  transition: background 0.18s;

  &:hover {
    background: rgba(0, 0, 0, 0.66);
  }

  &--alert {
    background: rgba(255, 77, 109, 0.62);
  }

  &--close {
    width: 28px;
    padding: 0;
  }
}

/* ============ 点赞动效 ============ */
.live-like-layer {
  position: absolute;
  inset: 0;
  pointer-events: none;
  overflow: hidden;
}

.live-like-float {
  position: absolute;
  bottom: 90px;
  font-size: 20px;
  animation: likeUp 2.6s ease-out forwards;
  opacity: 0;
}

@keyframes likeUp {
  0% {
    transform: translateY(0) scale(0.7);
    opacity: 0;
  }
  16% {
    opacity: 1;
  }
  100% {
    transform: translateY(-260px) scale(1.25);
    opacity: 0;
  }
}

/* ============ 礼物飘屏 ============ */
.live-gift-layer {
  position: absolute;
  left: 14px;
  bottom: 92px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  pointer-events: none;
}

.live-gift-banner {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  border-radius: 18px;
  background: linear-gradient(90deg, rgba(255, 77, 109, 0.86), rgba(255, 138, 92, 0.7));
  animation: giftIn 0.34s ease-out;
  box-shadow: 0 4px 14px rgba(255, 77, 109, 0.32);

  &__icon {
    font-size: 18px;
  }

  &__text {
    font-size: 12px;
    color: #fff;
    font-weight: 500;
  }
}

@keyframes giftIn {
  from {
    transform: translateX(-24px);
    opacity: 0;
  }
  to {
    transform: translateX(0);
    opacity: 1;
  }
}

/* ============ 底部操作 ============ */
.live-bottombar {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px 16px 14px;
  background: linear-gradient(0deg, rgba(0, 0, 0, 0.78) 0%, rgba(0, 0, 0, 0) 100%);
}

.live-input-wrap {
  flex: 1 1 auto;
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.live-input {
  flex: 1 1 auto;
  min-width: 0;
  height: 34px;
  padding: 0 14px;
  border-radius: 17px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
  font-size: 12.5px;
  outline: none;

  &::placeholder {
    color: #ffffff73;
  }

  &:focus {
    border-color: rgba(255, 255, 255, 0.34);
    background: rgba(255, 255, 255, 0.15);
  }
}

.live-send-btn {
  height: 34px;
  padding: 0 16px;
  border-radius: 17px;
  border: none;
  cursor: pointer;
  font-size: 12.5px;
  color: #fff;
  background: linear-gradient(135deg, #4d6485, #738dab);

  &:hover {
    filter: brightness(1.1);
  }
}

.live-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: 0 0 auto;
}

.live-action-btn {
  height: 34px;
  min-width: 34px;
  padding: 0 9px;
  border-radius: 17px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.16s;

  &:hover {
    background: rgba(255, 255, 255, 0.2);
  }

  &.is-off {
    opacity: 0.5;
  }

  &--danger {
    font-size: 12px;
    background: rgba(255, 77, 109, 0.86);
    border-color: transparent;

    &:hover {
      background: #ff4d6d;
    }
  }
}

/* ============ 右侧栏 ============ */
.live-side {
  position: relative;
  width: 320px;
  flex: 0 0 320px;
  display: flex;
  flex-direction: column;
  background: #12151c;
  border-left: 1px solid rgba(255, 255, 255, 0.06);
}

.live-msg-list {
  flex: 1 1 auto;
  overflow-y: auto;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 7px;

  &::-webkit-scrollbar {
    width: 4px;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.14);
    border-radius: 2px;
  }
}

.live-msg {
  font-size: 12.5px;
  line-height: 1.5;
  word-break: break-word;

  &__name {
    color: #8ec5ff;
    font-weight: 500;
  }

  &__text {
    color: inherit;
  }
}

.live-msg-empty {
  margin-top: auto;
  margin-bottom: auto;
  text-align: center;
  font-size: 12px;
  color: #ffffff40;
}

/* ============ 面板通用 ============ */
.live-panel-title {
  padding: 10px 12px;
  font-size: 12px;
  font-weight: 600;
  color: #ffffffd9;
  border-bottom: 1px solid rgba(255, 255, 255, 0.07);
}

.live-gift-panel {
  border-top: 1px solid rgba(255, 255, 255, 0.07);
  background: #171b24;

  &__title {
    padding: 10px 12px 6px;
    font-size: 12px;
    font-weight: 600;
    color: #ffffffd9;
  }
}

.live-gift-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
  padding: 0 12px 12px;
}

.live-gift-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  padding: 9px 4px;
  border-radius: 9px;
  border: 1px solid rgba(255, 255, 255, 0.08);
  background: rgba(255, 255, 255, 0.04);
  cursor: pointer;
  transition: all 0.16s;

  &:hover {
    background: rgba(255, 255, 255, 0.1);
    border-color: rgba(255, 255, 255, 0.2);
  }

  &__icon {
    font-size: 19px;
  }

  &__name {
    font-size: 11px;
    color: #ffffffcc;
  }

  &__price {
    font-size: 10px;
    color: #ffd666;
  }
}

.live-audience-panel,
.live-mic-panel {
  position: absolute;
  right: 0;
  top: 0;
  bottom: 0;
  width: 100%;
  background: #12151c;
  border-left: 1px solid rgba(255, 255, 255, 0.07);
  overflow-y: auto;
  z-index: 10;
}

.live-audience-list {
  padding: 6px 8px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.live-audience-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 8px;
  border-radius: 7px;

  &:hover {
    background: rgba(255, 255, 255, 0.05);
  }
}

.live-audience-avatar {
  width: 27px;
  height: 27px;
  border-radius: 50%;
  overflow: hidden;
  flex: 0 0 auto;
  background: linear-gradient(135deg, #4d6485, #738dab);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
}

.live-audience-name {
  flex: 1 1 auto;
  font-size: 12px;
  color: #ffffffd9;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.live-audience-tag {
  padding: 1px 5px;
  border-radius: 3px;
  font-size: 10px;
  background: rgba(160, 240, 176, 0.2);
  color: #a0f0b0;
}

.live-audience-ops {
  display: flex;
  gap: 4px;

  button {
    padding: 2px 7px;
    border-radius: 4px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: transparent;
    color: #ffffffb3;
    font-size: 10.5px;
    cursor: pointer;

    &:hover {
      background: rgba(255, 255, 255, 0.1);
    }

    &.danger {
      color: #ff8a9b;
      border-color: rgba(255, 138, 155, 0.34);
    }
  }
}

.live-mic-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 9px 12px;
  font-size: 12px;
  color: #ffffffd9;
  border-bottom: 1px solid rgba(255, 255, 255, 0.05);
}

.live-mic-ops {
  display: flex;
  gap: 6px;

  button {
    padding: 3px 9px;
    border-radius: 5px;
    border: none;
    font-size: 11px;
    cursor: pointer;

    &.ok {
      background: #2fa85f;
      color: #fff;
    }

    &.no {
      background: rgba(255, 255, 255, 0.12);
      color: #ffffffcc;
    }
  }
}

.live-mic-empty {
  padding: 20px;
  text-align: center;
  color: #ffffff40;
  font-size: 12px;
}

/* ============ 移动端紧凑布局 ============ */
.live-root--compact {
  .live-stage {
    flex: 1 1 auto;
    min-height: 0;
  }

  .live-side {
    width: 100%;
    flex: 0 0 auto;
    height: 34vh;
    max-height: 280px;
    border-left: none;
    border-top: 1px solid rgba(255, 255, 255, 0.07);
  }

  .live-audience-panel,
  .live-mic-panel {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    top: auto;
    height: 56vh;
    border-radius: 14px 14px 0 0;
    border-left: none;
  }

  /* 顶栏：小屏收紧，避免昵称与右侧按钮相互挤压 */
  .live-topbar {
    padding: 8px 10px;
  }

  .live-topbar__left {
    min-width: 0;
    flex: 1 1 auto;
    gap: 8px;
  }

  .live-topbar__right {
    flex: 0 0 auto;
    gap: 6px;
  }

  .live-avatar {
    width: 30px;
    height: 30px;
    font-size: 13px;
  }

  .live-meta {
    min-width: 0;
  }

  .live-meta__name {
    font-size: 12px;
    gap: 4px;
    min-width: 0;

    /* 昵称过长时省略，不影响右侧按钮 */
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .live-meta__sub {
    font-size: 10px;
  }

  .live-badge {
    font-size: 9px;
    padding: 1px 4px;
    flex: 0 0 auto;
  }

  .live-icon-btn {
    height: 26px;
    padding: 0 7px;
    font-size: 11px;

    &--close {
      width: 26px;
      padding: 0;
    }
  }

  /* 底栏：改为两行，输入行独占一行，操作按钮均匀分布 */
  .live-bottombar {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    padding: 10px 12px 12px;
  }

  .live-input-wrap {
    width: 100%;
  }

  .live-input {
    height: 34px;
    font-size: 12.5px;
  }

  .live-send-btn {
    height: 34px;
    padding: 0 14px;
    flex: 0 0 auto;
  }

  .live-actions {
    width: 100%;
    justify-content: space-between;
    gap: 4px;
  }

  .live-action-btn {
    flex: 1 1 0;
    min-width: 0;
    height: 32px;
    padding: 0 2px;
    font-size: 15px;

    &--danger {
      flex: 0 0 auto;
      min-width: 74px;
      padding: 0 10px;
      font-size: 11.5px;
      white-space: nowrap;
    }
  }

  /* 飘心与礼物横幅上移，避免被两行底栏遮挡 */
  .live-like-float {
    bottom: 130px;
  }

  .live-gift-layer {
    bottom: 130px;
  }
}
</style>
