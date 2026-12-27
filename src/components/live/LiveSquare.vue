<script setup lang="ts">
/**
 * 直播广场
 * 展示正在直播的房间列表，提供「开播」入口
 */
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useLiveStore } from '@/stores/live'
import { LiveStatusEnum, type LiveRoomInfo } from '@/typings/live'

const emit = defineEmits<{
  (e: 'enter', room: LiveRoomInfo): void
  (e: 'create'): void
}>()

const { t } = useI18n()
const liveStore = useLiveStore()

/** 本地演示房间（服务端暂无直播房列表接口时兜底展示能力） */
const rooms = ref<LiveRoomInfo[]>([])
const loading = ref(false)

const livingRooms = computed(() => rooms.value.filter((r) => r.status === LiveStatusEnum.LIVING))

/** 加载房间列表 */
const load = async () => {
  loading.value = true
  try {
    // 列表随 store 持久化，先剔除历史残留（已结束 / 超时）房间
    liveStore.pruneRoomList()
    rooms.value = liveStore.roomList.length ? [...liveStore.roomList] : []
  } finally {
    loading.value = false
  }
}

const onEnter = (room: LiveRoomInfo) => {
  emit('enter', room)
}

onMounted(load)
</script>

<template>
  <div class="live-square">
    <div class="live-square__head">
      <div class="live-square__title">{{ t('live.roomList') }}</div>
      <button class="live-square__create" @click="emit('create')">+ {{ t('live.createRoom') }}</button>
    </div>

    <div v-if="livingRooms.length" class="live-square__grid">
      <button v-for="r in livingRooms" :key="r.roomId" class="live-card" @click="onEnter(r)">
        <div class="live-card__cover">
          <img v-if="r.cover" :src="r.cover" alt="" />
          <div v-else class="live-card__cover-ph">{{ r.anchorName.slice(0, 1) }}</div>
          <span class="live-card__badge">{{ t('live.living') }}</span>
          <span class="live-card__online">👥 {{ r.onlineCount }}</span>
        </div>
        <div class="live-card__body">
          <div class="live-card__title">{{ r.title }}</div>
          <div class="live-card__anchor">
            <span class="live-card__anchor-dot" />
            {{ r.anchorName }}
          </div>
        </div>
      </button>
    </div>

    <div v-else class="live-square__empty">
      <div class="live-square__empty-icon">📺</div>
      <div class="live-square__empty-text">{{ t('live.noRoom') }}</div>
      <button class="live-square__empty-btn" @click="emit('create')">
        {{ t('live.createRoom') }}
      </button>
    </div>
  </div>
</template>

<style scoped lang="scss">
.live-square {
  /* 项目未全局重置 box-sizing，宽度 100% + padding 会溢出视口 */
  box-sizing: border-box;
  width: 100%;
  height: 100%;
  overflow-y: auto;
  background: #0d0f14;
  color: #fff;
  padding: 18px 20px 24px;

  &__head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 16px;
  }

  &__title {
    font-size: 16px;
    font-weight: 600;
    flex: 1 1 auto;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  &__create {
    flex: 0 0 auto;
    white-space: nowrap;
    height: 32px;
    padding: 0 16px;
    border-radius: 16px;
    border: none;
    cursor: pointer;
    font-size: 12.5px;
    color: #fff;
    background: linear-gradient(135deg, #4d6485, #738dab);

    &:hover {
      filter: brightness(1.1);
    }
  }

  &__grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 14px;
  }

  &__empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 80px 0;
  }

  &__empty-icon {
    font-size: 40px;
    opacity: 0.4;
  }

  &__empty-text {
    font-size: 13px;
    color: #ffffff59;
  }

  &__empty-btn {
    height: 34px;
    padding: 0 20px;
    border-radius: 17px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: transparent;
    color: #ffffffcc;
    font-size: 12.5px;
    cursor: pointer;

    &:hover {
      background: rgba(255, 255, 255, 0.08);
    }
  }
}

.live-card {
  display: flex;
  flex-direction: column;
  padding: 0;
  border: none;
  border-radius: 11px;
  overflow: hidden;
  background: #171b24;
  cursor: pointer;
  text-align: left;
  transition:
    transform 0.18s,
    box-shadow 0.18s;

  &:hover {
    transform: translateY(-2px);
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.42);
  }

  &__cover {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 10;
    background: linear-gradient(135deg, #2b3546, #43546b);
    overflow: hidden;

    img {
      width: 100%;
      height: 100%;
      object-fit: cover;
    }
  }

  &__cover-ph {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 28px;
    color: #ffffff8c;
  }

  &__badge {
    position: absolute;
    left: 8px;
    top: 8px;
    padding: 2px 7px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.4px;
    background: linear-gradient(135deg, #ff4d6d, #ff8a5c);
    color: #fff;
  }

  &__online {
    position: absolute;
    right: 8px;
    bottom: 8px;
    padding: 2px 7px;
    border-radius: 10px;
    font-size: 10.5px;
    background: rgba(0, 0, 0, 0.55);
    color: #fff;
  }

  &__body {
    padding: 9px 10px 11px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  &__title {
    font-size: 12.5px;
    color: #ffffffe6;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  &__anchor {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: #ffffff8c;
  }

  &__anchor-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: #4ade80;
  }
}
</style>
