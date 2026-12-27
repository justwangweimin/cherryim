<template>
  <div class="flex flex-col gap-4 pb-4 border-b border-gray-100">
    <!-- 头像数据 -->
    <div class="grid grid-cols-[38px_1fr] items-start gap-1">
      <!-- 头像：单独居中 -->
      <div class="self-center h-38px">
        <n-avatar :size="40" :src="avatarUrl" fallback-src="/logo.png" round />
      </div>

      <!-- 中间：两行内容 -->
      <div class="truncate pl-4 flex gap-10px flex-col">
        <n-text class="text-14px leading-tight font-bold flex-1 truncate flex items-center gap-2">
          <span>{{ userName }}</span>
        </n-text>
        <div class="text-12px text-#666 truncate">{{ formatTime(feedItem.createTime) }}</div>
      </div>
    </div>

    <!-- 动态内容 -->
    <div class="grid grid-cols-[38px_1fr] items-start gap-1">
      <!-- 留空 -->
      <div></div>
      <div class="flex flex-col gap-2 text-14px">
        <!-- 文本内容：点击进入详情 -->
        <n-text
          v-if="feedItem.content"
          depth="3"
          class="leading-relaxed whitespace-pre-wrap break-words cursor-pointer active:opacity-60"
          @click="handleOpenDetail">
          {{ feedItem.content }}
        </n-text>

        <!-- 图片 + 视频统一网格：格子尺寸完全一致，列数按媒体总数决定 -->
        <div v-if="mediaList.length > 0" :class="getImageGridClass(mediaList.length)">
          <div
            v-for="(media, mi) in mediaList"
            :key="`media-${mi}`"
            class="relative w-full aspect-square rounded-10px mask-rounded overflow-hidden"
            @click="handleMediaClick(media)">
            <img
              v-if="media.type === 'image'"
              :src="media.url"
              class="absolute inset-0 rounded-10px w-full h-full object-cover"
              alt="动态图片" />
            <template v-else>
              <img
                v-if="videoPosters[media.url]"
                :src="videoPosters[media.url]"
                class="absolute inset-0 rounded-10px w-full h-full object-cover"
                alt="动态视频封面" />
              <video
                v-else
                :src="media.url"
                class="absolute inset-0 rounded-10px w-full h-full object-cover"
                preload="metadata"
                muted
                playsinline />
              <!-- 播放按钮 -->
              <div class="absolute inset-0 flex items-center justify-center bg-black bg-opacity-20">
                <svg class="w-48px h-48px color-white opacity-80">
                  <use href="#play"></use>
                </svg>
              </div>
            </template>
          </div>
        </div>

        <!-- 底部操作栏 -->
        <div class="w-full flex justify-end mt-5px gap-5 items-center text-12px text-#666 dark:invert">
          <!-- 分享 -->
          <div class="flex items-center gap-1 cursor-pointer active:opacity-60" @click="handleShare">
            <svg class="iconpark-icon w-20px h-20px"><use href="#fenxiang"></use></svg>
          </div>

          <!-- 评论 -->
          <div class="flex items-center gap-1 cursor-pointer active:opacity-60" @click="handleComment">
            <svg class="iconpark-icon w-20px h-20px"><use href="#huifu"></use></svg>
            <span v-if="feedItem.commentCount && feedItem.commentCount > 0">
              {{ formatCount(feedItem.commentCount) }}
            </span>
          </div>

          <!-- 点赞 -->
          <div class="flex items-center gap-1 cursor-pointer active:opacity-60" @click="handleLike">
            <svg class="iconpark-icon w-20px h-20px">
              <use :href="isLiked ? '#dianzan' : '#weidianzan'"></use>
            </svg>
            <span v-if="likeCount > 0">{{ formatCount(likeCount) }}</span>
          </div>
        </div>
      </div>
    </div>

    <!-- 图片/视频查看 -->
    <FeedMediaViewer ref="mediaViewerRef" />
  </div>
</template>

<script setup lang="ts">
import type { FeedItem } from '@/stores/feed'
import { AvatarUtils } from '@/utils/AvatarUtils'
import { useGroupStore } from '@/stores/group'
import { useFeedStore } from '@/stores/feed'
import FeedMediaViewer from '@/mobile/components/community/FeedMediaViewer.vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { getVideoPoster, resolvePlayableVideoUrl } from '@/utils/VideoPoster'

interface Props {
  feedItem: FeedItem
}

const props = defineProps<Props>()
const groupStore = useGroupStore()
const feedStore = useFeedStore()
const router = useRouter()
const { t } = useI18n()

const mediaViewerRef = ref<InstanceType<typeof FeedMediaViewer> | null>(null)

const isLiked = ref(!!props.feedItem.hasLiked)
const likeCount = ref(props.feedItem.likeCount || 0)

watch(
  () => props.feedItem.hasLiked,
  (val) => {
    isLiked.value = !!val
  }
)

watch(
  () => props.feedItem.likeCount,
  (val) => {
    likeCount.value = val || 0
  }
)

// 计算头像URL - 使用 uid 从 groupStore 获取用户信息
const avatarUrl = computed(() => {
  if (props.feedItem.uid) {
    const userInfo = groupStore.getUserInfo(props.feedItem.uid)
    if (userInfo?.avatar) {
      return AvatarUtils.getAvatarUrl(userInfo.avatar)
    }
  }
  return AvatarUtils.getAvatarUrl('')
})

// 计算用户名称
const userName = computed(() => {
  if (props.feedItem.uid) {
    const userInfo = groupStore.getUserInfo(props.feedItem.uid)
    if (userInfo?.name || userInfo?.myName) {
      return userInfo.name || userInfo.myName
    }
  }
  return '未知用户'
})

// 格式化时间
const formatTime = (timestamp?: number) => {
  if (!timestamp) return ''

  const now = Date.now()
  const diff = now - timestamp

  const minute = 60 * 1000
  const hour = 60 * minute
  const day = 24 * hour
  const month = 30 * day

  if (diff < minute) {
    return '刚刚'
  } else if (diff < hour) {
    return `${Math.floor(diff / minute)}分钟前`
  } else if (diff < day) {
    return `${Math.floor(diff / hour)}小时前`
  } else if (diff < month) {
    return `${Math.floor(diff / day)}天前`
  } else {
    const date = new Date(timestamp)
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
  }
}

// 格式化数字
const formatCount = (count: number) => {
  if (count < 1000) return count.toString()
  if (count < 10000) return `${(count / 1000).toFixed(1)}K`
  return `${(count / 10000).toFixed(1)}W`
}

// 根据图片数量获取网格类名
const getImageGridClass = (count: number) => {
  if (count === 1) return 'grid grid-cols-1 gap-2'
  if (count === 2) return 'grid grid-cols-2 gap-2'
  if (count === 4) return 'grid grid-cols-2 gap-2'
  return 'grid grid-cols-3 gap-2'
}

const VIDEO_EXT_REG = /\.(mp4|mov|m4v|webm|avi|wmv|mpg|mpeg|flv|mkv|3gp|ts)(\?|#|$)/i

const isVideoUrl = (url: string) => VIDEO_EXT_REG.test(url || '')

// 图片地址列表（剔除视频）
const feedImages = computed(() => (props.feedItem.urls || []).filter((u) => !isVideoUrl(u)))

// 视频地址列表：以 urls 中的视频为准，urls 无视频时才回退到单值 videoUrl
const feedVideos = computed(() => {
  const list: string[] = []
  ;(props.feedItem.urls || []).forEach((u) => {
    if (isVideoUrl(u) && !list.includes(u)) list.push(u)
  })
  if (list.length === 0 && props.feedItem.videoUrl) list.push(props.feedItem.videoUrl)
  return list
})

// 图片 + 视频合并的媒体列表（按 urls 原顺序），保证两者用同一套网格尺寸
const mediaList = computed(() => {
  const list: { type: 'image' | 'video'; url: string }[] = []
  const seen = new Set<string>()
  ;(props.feedItem.urls || []).forEach((u) => {
    if (!u || seen.has(u)) return
    seen.add(u)
    list.push({ type: isVideoUrl(u) ? 'video' : 'image', url: u })
  })
  // urls 中没有视频时，回退到单值 videoUrl
  if (!list.some((m) => m.type === 'video') && props.feedItem.videoUrl) {
    if (!seen.has(props.feedItem.videoUrl)) {
      list.push({ type: 'video', url: props.feedItem.videoUrl })
    }
  }
  return list
})

// 统一媒体点击：图片走图片浏览，视频走视频播放
const handleMediaClick = (media: { type: 'image' | 'video'; url: string }) => {
  if (media.type === 'video') {
    handleVideoClick(media.url)
    return
  }
  const idx = feedImages.value.indexOf(media.url)
  mediaViewerRef.value?.openImage(feedImages.value, idx >= 0 ? idx : 0)
}

// 视频首帧封面：远程 mp4 直接放进 <video> 在部分设备上不显示首帧，统一抓帧后以图片展示
const videoPosters = reactive<Record<string, string>>({})
const posterRequested = new Set<string>()

watch(
  mediaList,
  (list) => {
    list
      .filter((m) => m.type === 'video')
      .slice(0, 9)
      .forEach((m) => {
        if (!m.url || videoPosters[m.url] || posterRequested.has(m.url)) return
        posterRequested.add(m.url)
        getVideoPoster(m.url)
          .then((dataUrl) => {
            if (dataUrl) videoPosters[m.url] = dataUrl
          })
          .catch(() => {
            // 取帧失败保留原生 video 兜底
          })
      })
  },
  { immediate: true }
)

// 处理视频点击
const handleVideoClick = async (video?: string) => {
  const target = video || feedVideos.value[0]
  if (!target) return
  // 播放统一走本地文件，避免部分设备直接播放远程 mp4 失败
  const playable = await resolvePlayableVideoUrl(target)
  mediaViewerRef.value?.openVideo(playable || target)
}

// 处理分享
const handleShare = () => {
  window.$message?.info(t('dynamic.messages.report_todo'))
}

// 处理评论
const handleComment = () => {
  handleOpenDetail()
}

// 进入动态详情页
const handleOpenDetail = () => {
  if (!props.feedItem?.id) return
  router.push({ name: 'mobileDynamicDetail', params: { id: props.feedItem.id } })
}

// 处理点赞
const handleLike = async () => {
  const wasLiked = isLiked.value
  const actType = wasLiked ? 2 : 1

  // 先本地乐观更新
  isLiked.value = !wasLiked
  likeCount.value = actType === 1 ? likeCount.value + 1 : Math.max(0, likeCount.value - 1)

  try {
    await feedStore.toggleLike(props.feedItem.id, actType)
  } catch (error) {
    console.error('点赞失败:', error)
    // 失败回滚
    isLiked.value = wasLiked
    likeCount.value = actType === 1 ? Math.max(0, likeCount.value - 1) : likeCount.value + 1
  }
}
</script>

<style scoped>
.mask-rounded {
  -webkit-mask-image: radial-gradient(circle, white 100%, transparent 100%);
  mask-image: radial-gradient(circle, white 100%, transparent 100%);
  -webkit-mask-size: 100% 100%;
  mask-size: 100% 100%;
}
</style>
