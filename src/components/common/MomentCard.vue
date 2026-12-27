<template>
  <div class="moment-card" :class="mode === 'pc' ? 'moment-card-pc' : 'moment-card-mobile'">
    <div class="flex items-start gap-10px">
      <!-- 头像 -->
      <div class="shrink-0 cursor-pointer" @click.stop="emit('avatarClick', feed.uid)">
        <n-avatar :size="mode === 'pc' ? 40 : 42" round :src="userAvatar" />
      </div>

      <div class="flex-1 min-w-0">
        <!-- 昵称 -->
        <div
          class="text-15px font-600 color-#576b95 mb-4px truncate cursor-pointer"
          @click.stop="emit('avatarClick', feed.uid)">
          {{ userName }}
        </div>

        <!-- 正文 -->
        <div
          v-if="feed.content"
          class="text-15px text-[--text-color] leading-relaxed whitespace-pre-wrap break-words mb-8px">
          {{ feed.content }}
        </div>

        <!-- 图片 / 视频统一九宫格：格子尺寸完全一致 -->
        <div v-if="mediaList.length > 0" class="mb-8px">
          <div class="grid gap-4px" :class="gridClass" :style="gridStyle">
            <div
              v-for="(media, midx) in mediaList.slice(0, 9)"
              :key="media.url + midx"
              class="relative w-full aspect-square rounded-4px overflow-hidden cursor-pointer bg-#f2f2f2"
              @click.stop="onMediaClick(media)">
              <img
                v-if="media.type === 'image'"
                :src="media.url"
                alt=""
                class="absolute inset-0 w-full h-full object-cover" />
              <template v-else>
                <img
                  v-if="videoPosters[media.url]"
                  :src="videoPosters[media.url]"
                  alt=""
                  class="absolute inset-0 w-full h-full object-cover" />
                <video
                  v-else
                  :src="media.url"
                  preload="metadata"
                  muted
                  playsinline
                  class="absolute inset-0 w-full h-full object-cover pointer-events-none" />
                <div class="absolute inset-0 flex items-center justify-center pointer-events-none">
                  <div class="w-36px h-36px rounded-full bg-black/45 flex items-center justify-center">
                    <svg class="w-18px h-18px color-white"><use href="#play"></use></svg>
                  </div>
                </div>
              </template>
            </div>
          </div>
        </div>

        <!-- 位置 -->
        <div v-if="feed.location" class="flex items-center gap-4px text-13px color-#576b95 mb-6px">
          <svg class="size-13px"><use href="#local"></use></svg>
          <span class="truncate max-w-70%">{{ feed.location }}</span>
        </div>

        <!-- 时间 + 操作 -->
        <div class="flex items-center justify-between gap-8px">
          <span class="text-12px color-#a3a3a3">{{ timeText }}</span>
          <div class="flex items-center gap-2px">
            <div
              class="moment-action-btn flex items-center justify-center cursor-pointer rounded-4px"
              :class="{ 'is-active': isLiked }"
              :title="t('moments.actions.like')"
              @click.stop="toggleLike">
              <svg class="w-16px h-16px"><use :href="isLiked ? '#dianzan' : '#weidianzan'"></use></svg>
            </div>
            <div
              class="moment-action-btn flex items-center justify-center cursor-pointer rounded-4px"
              :class="{ 'is-active': bubbleVisible }"
              :title="t('moments.actions.comment')"
              @click.stop="toggleBubbleAndComment">
              <svg class="w-16px h-16px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"></path>
              </svg>
            </div>
            <n-dropdown :options="moreOptions" @select="onMoreSelect">
              <div class="moment-action-btn flex items-center justify-center cursor-pointer rounded-4px" @click.stop>
                <svg class="w-16px h-16px"><use href="#more"></use></svg>
              </div>
            </n-dropdown>
          </div>
        </div>

        <!-- 内联气泡：点赞人 + 评论 -->
        <div v-if="bubbleVisible" class="moment-bubble mt-8px rounded-4px bg-#f7f7f7 relative" @click.stop>
          <div class="moment-bubble-arrow absolute bg-#f7f7f7"></div>

          <!-- 点赞行 -->
          <div
            v-if="likeNameList.length > 0"
            class="flex items-start gap-4px px-8px py-6px text-13px leading-relaxed color-#576b95"
            :class="{ 'border-b border-#e8e8e8': displayedComments.length > 0 }">
            <svg class="size-14px mt-2px shrink-0"><use href="#dianzan"></use></svg>
            <span class="break-all">{{ likeNameList.join(t('moments.common.name_separator')) }}</span>
          </div>

          <!-- 评论行 -->
          <div v-if="displayedComments.length > 0" class="py-4px">
            <div
              v-for="comment in displayedComments"
              :key="String(comment.id)"
              class="px-8px py-2px text-13px leading-relaxed break-all">
              <span class="color-#576b95 cursor-pointer" @click.stop="openCommentInput(comment)">
                {{ comment.userName }}
              </span>
              <template v-if="comment.replyUserName">
                <span class="color-#8c8c8c">{{ t('moments.actions.reply') }}</span>
                <span class="color-#576b95">{{ comment.replyUserName }}</span>
              </template>
              <span class="color-#333">：{{ comment.content }}</span>
            </div>
            <div
              v-if="commentList.length > displayedComments.length"
              class="px-8px py-2px text-13px color-#576b95 cursor-pointer"
              @click.stop="expandComments">
              {{ t('moments.comments.view_all', { count: commentList.length }) }}
            </div>
          </div>
        </div>

        <!-- 内联评论输入 -->
        <div v-if="commentInputVisible" class="mt-8px flex items-center gap-6px" @click.stop>
          <n-input
            v-model:value="commentText"
            size="small"
            :placeholder="commentPlaceholder"
            :maxlength="200"
            show-count
            @keyup.enter="submitComment" />
          <n-button size="small" type="primary" :loading="commentSubmitting" @click="submitComment">
            {{ t('moments.actions.send') }}
          </n-button>
          <n-button size="small" text @click="closeCommentInput">{{ t('moments.actions.cancel') }}</n-button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useUserStore } from '@/stores/user'
import { useGroupStore } from '@/stores/group'
import { useFeedStore, type FeedItem, type CommentItem, type LikeUser } from '@/stores/feed'
import { AvatarUtils } from '@/utils/AvatarUtils'
import { formatTimestamp } from '@/utils/ComputedTime'
import { getVideoPoster, resolvePlayableVideoUrl } from '@/utils/VideoPoster'

interface Props {
  feed: FeedItem
  mode?: 'pc' | 'mobile'
}

const props = withDefaults(defineProps<Props>(), {
  mode: 'mobile'
})

const emit = defineEmits<{
  previewImage: [images: string[], index: number]
  videoPlay: [url: string]
  avatarClick: [uid: string]
  openDetail: [feedId: string]
}>()

const { t } = useI18n()
const feedStore = useFeedStore()
const userStore = useUserStore()
const groupStore = useGroupStore()

const feed = computed(() => props.feed)

// ==================== 用户信息 ====================
const userAvatar = computed(() => {
  const uid = props.feed.uid
  if (uid) {
    const info = groupStore.getUserInfo(uid)
    if (info?.avatar) return AvatarUtils.getAvatarUrl(info.avatar)
  }
  return AvatarUtils.getAvatarUrl('')
})

const userName = computed(() => {
  const uid = props.feed.uid
  if (uid) {
    const info = groupStore.getUserInfo(uid)
    if (info?.name || info?.myName) return info.name || info.myName || ''
  }
  return props.feed.userName || t('moments.common.unknown_user')
})

const isMine = computed(() => String(props.feed.uid) === String(userStore.userInfo?.uid ?? ''))

const timeText = computed(() => {
  const ts = props.feed.createTime
  if (!ts) return ''
  try {
    return formatTimestamp(ts)
  } catch {
    return String(ts)
  }
})

// ==================== 媒体 ====================
const VIDEO_EXT_REG = /\.(mp4|mov|m4v|webm|avi|wmv|mpg|mpeg|flv|mkv|3gp|ts)(\?|#|$)/i

const mediaList = computed(() => {
  const list: { type: 'image' | 'video'; url: string }[] = []
  const seen = new Set<string>()
  const push = (url: string) => {
    if (!url || seen.has(url)) return
    seen.add(url)
    list.push({ type: VIDEO_EXT_REG.test(url) ? 'video' : 'image', url })
  }
  ;(props.feed.urls || []).forEach(push)
  if (props.feed.videoUrl) push(props.feed.videoUrl)
  return list
})

const imageList = computed(() => mediaList.value.filter((m) => m.type === 'image').map((m) => m.url))

const gridClass = computed(() => {
  const count = Math.min(mediaList.value.length, 9)
  if (count === 1) return 'grid-cols-1'
  if (count === 2 || count === 4) return 'grid-cols-2'
  return 'grid-cols-3'
})

const gridStyle = computed(() =>
  props.mode === 'pc' ? 'width: 300px; max-width: 300px' : 'width: 234px; max-width: 100%'
)

// 视频首帧封面
const videoPosters = reactive<Record<string, string>>({})
const posterRequested = new Set<string>()

const requestPosters = () => {
  mediaList.value
    .filter((m) => m.type === 'video')
    .slice(0, 9)
    .forEach((m) => {
      if (videoPosters[m.url] || posterRequested.has(m.url)) return
      posterRequested.add(m.url)
      getVideoPoster(m.url)
        .then((dataUrl: string) => {
          if (dataUrl) videoPosters[m.url] = dataUrl
        })
        .catch(() => {
          /* 抓帧失败保留 video 元素兜底 */
        })
    })
}

watch(() => mediaList.value.map((m) => m.url).join('|'), requestPosters, { immediate: true })

const onMediaClick = async (media: { type: string; url: string }) => {
  if (media.type === 'image') {
    const idx = imageList.value.indexOf(media.url)
    emit('previewImage', imageList.value, idx < 0 ? 0 : idx)
    return
  }
  const playable = await resolvePlayableVideoUrl(media.url)
  emit('videoPlay', playable || media.url)
}

// ==================== 点赞 ====================
const likeList = ref<LikeUser[]>([])
const hasLiked = ref(false)
const likeLoading = ref(false)

const syncFromFeed = () => {
  likeList.value = [...(props.feed.likeList || [])]
  hasLiked.value = !!props.feed.hasLiked
  commentList.value = [...(props.feed.commentList || [])]
}

watch(() => props.feed, syncFromFeed, { immediate: true, deep: false })

const likeNameList = computed(() => likeList.value.map((like) => like.userName).filter((n): n is string => !!n))

const isLiked = hasLiked

const toggleLike = async () => {
  if (likeLoading.value) return
  likeLoading.value = true
  const wasLiked = hasLiked.value
  // 乐观更新
  hasLiked.value = !wasLiked
  try {
    await feedStore.toggleLike(props.feed.id, wasLiked ? 2 : 1)
  } catch {
    hasLiked.value = wasLiked
    window.$message?.error(t('moments.messages.like_fail'))
    likeLoading.value = false
    return
  }
  // 点赞已落库，后续拉取列表失败不回滚，仅静默
  try {
    const res: any = await feedStore.getLikeList(props.feed.id)
    if (Array.isArray(res)) likeList.value = res
  } catch {
    // 忽略：列表刷新失败不影响点赞结果
  } finally {
    likeLoading.value = false
  }
}

// ==================== 评论 ====================
const commentList = ref<CommentItem[]>([])
const bubbleVisible = ref(false)
const commentLimit = ref(3)

const displayedComments = computed(() => commentList.value.slice(0, commentLimit.value))

const expandComments = () => {
  commentLimit.value = commentList.value.length
}

const commentInputVisible = ref(false)
const commentText = ref('')
const commentSubmitting = ref(false)
const replyTarget = ref<CommentItem | null>(null)

const commentPlaceholder = computed(() =>
  replyTarget.value
    ? t('moments.comments.reply_placeholder', { name: replyTarget.value.userName })
    : t('moments.comments.placeholder')
)

const openBubble = async () => {
  bubbleVisible.value = true
  const tasks: Promise<unknown>[] = []
  tasks.push(
    feedStore
      .getLikeList(props.feed.id)
      .then((res: any) => {
        if (Array.isArray(res)) likeList.value = res
      })
      .catch(() => undefined)
  )
  tasks.push(
    feedStore
      .getCommentList(props.feed.id)
      .then((res: any) => {
        if (Array.isArray(res)) commentList.value = res
      })
      .catch(() => undefined)
  )
  await Promise.all(tasks)
}

const openCommentInput = (target?: CommentItem) => {
  replyTarget.value = target || null
  commentInputVisible.value = true
}

const closeCommentInput = () => {
  commentInputVisible.value = false
  commentText.value = ''
  replyTarget.value = null
}

const toggleBubbleAndComment = async () => {
  if (!bubbleVisible.value) await openBubble()
  openCommentInput()
}

const submitComment = async () => {
  const content = commentText.value.trim()
  if (!content || commentSubmitting.value) return
  commentSubmitting.value = true
  try {
    await feedStore.addComment(
      props.feed.id,
      content,
      replyTarget.value ? String(replyTarget.value.id) : undefined,
      replyTarget.value ? String(replyTarget.value.uid) : undefined
    )
    const res: any = await feedStore.getCommentList(props.feed.id)
    if (Array.isArray(res)) {
      commentList.value = res
      commentLimit.value = Math.max(commentLimit.value, 3)
    }
    bubbleVisible.value = true
    closeCommentInput()
    window.$message?.success(t('moments.messages.comment_ok'))
  } catch {
    window.$message?.error(t('moments.messages.comment_fail'))
  } finally {
    commentSubmitting.value = false
  }
}

// ==================== 更多 ====================
const moreOptions = computed(() => {
  const list: { label: string; key: string }[] = []
  if (isMine.value) list.push({ label: t('moments.actions.delete'), key: 'delete' })
  list.push({ label: t('moments.actions.detail'), key: 'detail' })
  return list
})

const onMoreSelect = async (key: string) => {
  if (key === 'delete') {
    try {
      await feedStore.deleteFeed(props.feed.id)
      window.$message?.success(t('moments.messages.delete_ok'))
    } catch {
      window.$message?.error(t('moments.messages.delete_fail'))
    }
    return
  }
  if (key === 'detail') emit('openDetail', props.feed.id)
}

defineExpose({ toggleLike, openBubble, openCommentInput })
</script>

<style scoped lang="scss">
.moment-card {
  position: relative;
}

.moment-card-pc {
  padding: 14px 16px;

  & + .moment-card {
    border-top: 1px solid var(--line-color, #ededed);
  }
}

.moment-card-mobile {
  padding: 12px 14px;

  & + .moment-card {
    border-top: 1px solid var(--line-color, #ededed);
  }
}

.moment-action-btn {
  width: 30px;
  height: 22px;
  color: #7d7d7d;
  transition: background-color 0.15s ease;

  &:hover {
    background-color: #f2f2f2;
  }

  &.is-active {
    background-color: #ebebeb;
    color: #576b95;
  }
}

.moment-bubble {
  position: relative;
}

.moment-bubble-arrow {
  width: 10px;
  height: 10px;
  left: 16px;
  top: -4px;
  transform: rotate(45deg);
  border-radius: 2px;
}
</style>
