<template>
  <div class="dynamic-list-container">
    <!-- 加载状态 -->
    <div v-if="feedOptions.isLoading && feedList.length === 0" class="flex justify-center items-center py-60px">
      <n-spin size="large" />
    </div>

    <!-- 空状态 -->
    <div v-else-if="feedList.length === 0" class="flex flex-col justify-center items-center py-80px text-gray-400">
      <svg class="w-80px h-80px mb-16px color-#ddd">
        <use href="#empty"></use>
      </svg>
      <p class="text-14px">{{ computedEmptyText }}</p>
    </div>

    <!-- 动态列表 -->
    <div v-else class="flex flex-col gap-12px">
      <div
        v-for="item in feedList"
        :key="item.id"
        :class="[itemClass, 'feed-item']"
        class="p-16px"
        @click="handleItemClick($event, item)">
        <!-- 用户信息 -->
        <div class="flex items-center gap-12px mb-12px">
          <div class="flex items-center gap-12px min-w-0 cursor-pointer" @click.stop="openUserFeedModal(item.uid)">
            <n-avatar :size="avatarSize" round :src="getUserAvatar(item)" />
            <div class="flex-1 min-w-0">
              <div class="flex items-center gap-6px">
                <span class="text-15px font-bold text-[--text-color] truncate">
                  {{ getUserName(item) }}
                </span>
              </div>
            </div>
          </div>
        </div>

        <!-- 动态内容 -->
        <div class="text-15px text-[--text-color] leading-relaxed mb-12px whitespace-pre-wrap break-words">
          {{ item.content }}
        </div>

        <!-- 图片 + 视频统一区域：两者使用完全相同的格子结构与尺寸 -->
        <div v-if="mediaList(item).length > 0" class="mb-12px media-item">
          <div class="grid gap-4px" :class="mediaGridClass(mediaList(item).length)" :style="gridMaxWidth">
            <div
              v-for="(media, midx) in mediaList(item).slice(0, 9)"
              :key="media.url + midx"
              class="relative w-full aspect-square rounded-8px overflow-hidden cursor-pointer bg-#f5f5f5"
              @click.stop="
                media.type === 'image'
                  ? handlePreviewImage(feedImages(item), feedImages(item).indexOf(media.url))
                  : handleVideoPlay(media.url)
              ">
              <img
                v-if="media.type === 'image'"
                :src="media.url"
                :alt="t('dynamic.common.image_alt')"
                class="absolute inset-0 w-full h-full object-cover rounded-8px" />
              <template v-else>
                <img
                  v-if="videoPosters[media.url]"
                  :src="videoPosters[media.url]"
                  alt=""
                  class="absolute inset-0 w-full h-full object-cover rounded-8px" />
                <video
                  v-else
                  :src="media.url"
                  preload="metadata"
                  muted
                  playsinline
                  class="absolute inset-0 w-full h-full object-cover rounded-8px pointer-events-none" />
                <div class="absolute inset-0 flex items-center justify-center pointer-events-none">
                  <div :class="playIconSize" class="rounded-full bg-black/50 flex items-center justify-center">
                    <svg :class="playIconInnerSize" class="color-white">
                      <use href="#play"></use>
                    </svg>
                  </div>
                </div>
              </template>
            </div>
          </div>
        </div>

        <!-- 底部操作栏 -->
        <div class="mt-12px pt-8px border-t border-#f0f0f0">
          <!-- 操作按钮 - 固定高度防止闪烁 -->
          <div class="flex items-center justify-between gap-8px mb-8px h-28px">
            <span class="text-12px text-#999 whitespace-nowrap flex items-center gap-4px">
              <span>{{ formatTimestamp(item.createTime!) }}</span>
              <template v-if="item.location">
                <svg class="size-12px"><use href="#local"></use></svg>
                <span class="truncate max-w-160px">{{ item.location }}</span>
              </template>
            </span>
            <div class="flex items-center justify-end gap-8px">
              <!-- 点赞按钮 -->
              <div
                class="flex items-center justify-center gap-4px py-6px px-12px rounded-6px cursor-pointer transition-colors"
                :class="item.hasLiked ? 'text-#d5304f' : ' text-#999'"
                @click.stop="handleToggleLike(item)">
                <svg class="size-16px">
                  <use :href="item.hasLiked ? '#dianzan' : '#weidianzan'"></use>
                </svg>
                <span class="text-13px">
                  {{ item.hasLiked ? t('dynamic.detail.stats.liked') : t('dynamic.detail.stats.like') }}
                </span>
              </div>
              <!-- 评论按钮 -->
              <div
                class="flex items-center justify-center gap-4px py-6px px-12px rounded-6px cursor-pointer text-#999"
                @click.stop="handleShowCommentInput(item)">
                <svg class="w-16px h-16px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"></path>
                </svg>
                <span class="text-13px whitespace-nowrap">
                  {{
                    item.commentCount
                      ? t('dynamic.list.actions.comment_with_count', { count: item.commentCount })
                      : t('dynamic.list.actions.comment')
                  }}
                </span>
              </div>
              <!-- 更多操作 -->
              <n-dropdown :options="getMoreOptions(item)" @select="handleMoreAction(item, $event)">
                <div
                  class="flex items-center justify-center py-6px px-12px rounded-6px cursor-pointer text-#999"
                  @click.stop>
                  <svg class="w-16px h-16px">
                    <use href="#more"></use>
                  </svg>
                </div>
              </n-dropdown>
            </div>
          </div>
          <!-- 点赞人名称显示 - 仅有点赞时渲染 -->
          <div
            v-if="(item.likeList || []).length > 0"
            class="mb-8px flex items-start gap-6px leading-relaxed text-(12px #13987f)">
            <svg class="size-16px color-##13987f"><use href="#thumbs-up"></use></svg>
            <span>{{ (item.likeList || []).map((like) => like.userName).join('、') }}</span>
          </div>

          <!-- 评论列表显示 - 仅有评论时渲染 -->
          <div v-if="item.commentList && item.commentList.length > 0" class="rounded-8px p-12px pb-6px pl-0">
            <div v-for="comment in item.commentList.slice(0, 3)" :key="comment.id" class="mb-12px last:mb-0">
              <div class="text-14px text-#13987f">
                <span class="font-bold">{{ comment.userName }}</span>
                <!-- 如果是回复评论，显示被回复人信息 -->
                <span v-if="comment.replyUserName" class="text-#13987f">
                  {{ t('dynamic.detail.actions.reply') }}
                  <span class="font-bold">{{ comment.replyUserName }}</span>
                </span>
                <span>：</span>
                <span class="pl-2px text-[--chat-text-color] leading-relaxed">{{ comment.content }}</span>
              </div>
            </div>
            <div v-if="item.commentList.length > 3" class="text-12px text-#999 mt-8px pt-8px border-t border-#e5e5e5">
              {{ t('dynamic.list.comments.more', { count: item.commentList.length - 3 }) }}
            </div>
          </div>
        </div>
      </div>

      <!-- 加载更多 -->
      <div v-if="!feedOptions.isLast" class="flex justify-center py-20px">
        <n-button :loading="feedOptions.isLoading" @click="handleLoadMore" type="primary" text>
          {{ feedOptions.isLoading ? t('dynamic.list.loading') : t('dynamic.list.load_more') }}
        </n-button>
      </div>

      <!-- 已加载全部 -->
      <div v-else-if="showLoadedAll" class="flex justify-center py-20px text-13px text-gray-400">
        {{ t('dynamic.list.loaded_all') }}
      </div>
    </div>

    <!-- 评论输入框 Modal -->
    <n-modal
      v-model:show="showCommentInput"
      :show-icon="false"
      preset="dialog"
      class="comment-modal"
      style="
        width: 100%;
        max-width: 100%;
        height: auto;
        position: fixed;
        bottom: 0;
        left: 0;
        right: 0;
        border-radius: 12px 12px 0 0;
      "
      :mask-closable="true"
      :segmented="false">
      <template #header>
        <div class="text-16px font-bold">{{ t('dynamic.detail.modal.title') }}</div>
      </template>
      <div class="flex flex-col gap-12px">
        <n-input
          v-model:value="commentContent"
          type="textarea"
          :placeholder="t('dynamic.detail.modal.placeholder')"
          :rows="3"
          :maxlength="500"
          show-count />
        <div class="flex gap-8px justify-end">
          <n-button @click="showCommentInput = false">{{ t('dynamic.detail.modal.cancel') }}</n-button>
          <n-button type="primary" :loading="commentLoading" @click="handleSubmitComment">
            {{ t('dynamic.detail.modal.send') }}
          </n-button>
        </div>
      </div>
    </n-modal>

    <!-- 编辑动态 Modal -->
    <n-modal
      v-model:show="showEditModal"
      preset="card"
      :title="t('dynamic.list.modal.edit_title')"
      style="width: 480px; max-width: 92vw"
      :bordered="false">
      <div class="flex flex-col gap-12px">
        <n-input
          v-model:value="editForm.content"
          type="textarea"
          :placeholder="t('dynamic.list.modal.content_placeholder')"
          :rows="4"
          :maxlength="2000"
          show-count />
        <div class="flex items-center gap-8px">
          <svg class="size-16px color-#999"><use href="#local"></use></svg>
          <n-input
            v-model:value="editForm.location"
            :placeholder="t('dynamic.list.modal.location_placeholder')"
            :maxlength="100"
            clearable />
        </div>
        <div class="flex items-center gap-8px">
          <span class="text-13px text-#666 whitespace-nowrap">{{ t('dynamic.list.modal.visibility_label') }}</span>
          <n-select
            v-model:value="editForm.permission"
            :options="permissionOptions"
            size="small"
            style="width: 180px" />
        </div>
        <div class="flex items-center gap-8px">
          <span class="text-13px text-#666 whitespace-nowrap">{{ t('dynamic.list.modal.scope_label') }}</span>
          <n-radio-group v-model:value="editForm.visibleScope" size="small">
            <n-radio-button value="all">{{ t('dynamic.list.scope.all') }}</n-radio-button>
            <n-radio-button value="halfYear">{{ t('dynamic.list.scope.half_year') }}</n-radio-button>
            <n-radio-button value="threeDays">{{ t('dynamic.list.scope.three_days') }}</n-radio-button>
          </n-radio-group>
        </div>
        <div class="flex gap-8px justify-end">
          <n-button @click="showEditModal = false">{{ t('dynamic.detail.modal.cancel') }}</n-button>
          <n-button type="primary" :loading="editLoading" @click="handleSubmitEdit">
            {{ t('dynamic.list.buttons.confirm') }}
          </n-button>
        </div>
      </div>
    </n-modal>

    <!-- 某人的朋友圈 Modal -->
    <n-modal
      v-model:show="showUserFeedModal"
      preset="card"
      :title="userFeedTitle"
      style="width: 620px; max-width: 94vw; max-height: 80vh"
      :bordered="false">
      <n-spin :show="userFeedLoading">
        <div class="max-h-60vh overflow-y-auto flex flex-col gap-12px">
          <div v-if="userFeedList.length === 0 && !userFeedLoading" class="py-40px text-center text-13px text-#999">
            {{ t('dynamic.list.empty') }}
          </div>
          <div v-for="uf in userFeedList" :key="uf.id" class="pb-12px border-b border-#f0f0f0 last:border-b-0">
            <div class="text-14px text-[--text-color] leading-relaxed whitespace-pre-wrap break-words mb-8px">
              {{ uf.content }}
            </div>
            <div v-if="feedImages(uf).length > 0" class="grid grid-cols-3 gap-4px mb-8px max-w-300px">
              <n-image
                v-for="(img, idx) in feedImages(uf).slice(0, 9)"
                :key="idx"
                :src="img"
                class="w-full aspect-square rounded-6px object-cover cursor-pointer"
                @click.stop="handlePreviewImage(feedImages(uf), idx)" />
            </div>
            <div v-if="feedVideos(uf).length > 0" class="grid grid-cols-3 gap-4px mb-8px max-w-300px">
              <div
                v-for="(video, vidx) in feedVideos(uf).slice(0, 9)"
                :key="video + vidx"
                class="relative rounded-6px overflow-hidden w-90px h-90px bg-#1f1f1f cursor-pointer"
                @click.stop="handleVideoPlay(video)">
                <video
                  :src="video"
                  preload="metadata"
                  muted
                  playsinline
                  class="w-full h-full object-cover pointer-events-none" />
                <div class="absolute inset-0 flex items-center justify-center">
                  <svg class="size-28px color-white"><use href="#play"></use></svg>
                </div>
              </div>
            </div>
            <div class="flex items-center gap-6px text-12px text-#999">
              <span>{{ formatTimestamp(uf.createTime!) }}</span>
              <template v-if="uf.location">
                <svg class="size-12px"><use href="#local"></use></svg>
                <span class="truncate max-w-140px">{{ uf.location }}</span>
              </template>
            </div>
          </div>
          <div v-if="userFeedList.length > 0 && !userFeedIsLast" class="flex justify-center py-12px">
            <n-button size="small" text type="primary" :loading="userFeedLoading" @click="loadMoreUserFeed">
              {{ t('dynamic.list.load_more') }}
            </n-button>
          </div>
        </div>
      </n-spin>
    </n-modal>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { storeToRefs } from 'pinia'
import { useFeedStore, type FeedItem } from '@/stores/feed'
import { useUserStore } from '@/stores/user'
import { useGroupStore } from '@/stores/group'
import { AvatarUtils } from '@/utils/AvatarUtils'
import { formatTimestamp } from '@/utils/ComputedTime'
import { getFeedPermission } from '@/utils/ImRequestUtils'
import { getVideoPoster, resolvePlayableVideoUrl } from '@/utils/VideoPoster'

interface Props {
  mode?: 'pc' | 'mobile'
  avatarSize?: number
  itemClass?: string
  emptyText?: string
  showLoadedAll?: boolean
  singleImageSize?: { width?: string; height?: string }
  gridImageSize?: { width?: string; height?: string }
  videoSize?: { width?: string; height?: string }
  gridMaxWidth?: string
  singleImageClass?: string
  gridImageClass?: string
  videoClass?: string
  playIconSize?: string
  playIconInnerSize?: string
}

const props = withDefaults(defineProps<Props>(), {
  mode: 'mobile',
  avatarSize: 42,
  itemClass: '',
  emptyText: '',
  showLoadedAll: true,
  singleImageSize: () => ({ width: undefined, height: undefined }),
  gridImageSize: () => ({ width: undefined, height: undefined }),
  videoSize: () => ({ width: undefined, height: undefined }),
  gridMaxWidth: '',
  singleImageClass: 'max-w-full max-h-400px',
  gridImageClass: 'w-full aspect-square',
  videoClass: 'w-full aspect-video',
  playIconSize: 'w-56px h-56px',
  playIconInnerSize: 'w-28px h-28px'
})

const emit = defineEmits<{
  previewImage: [images: string[], index: number]
  videoPlay: [url: string]
  loadMore: []
  itemClick: [feedId: string]
}>()

const { t } = useI18n()
const feedStore = useFeedStore()
const userStore = useUserStore()
const groupStore = useGroupStore()

const { feedList, feedOptions } = storeToRefs(feedStore)

const computedEmptyText = computed(() => props.emptyText || t('dynamic.list.empty'))

const showCommentInput = ref(false)
const commentContent = ref('')
const commentLoading = ref(false)
const currentCommentFeed = ref<FeedItem | null>(null)

// ==================== 编辑动态 ====================
const showEditModal = ref(false)
const editLoading = ref(false)
const editingFeed = ref<FeedItem | null>(null)
const editForm = reactive<{
  content: string
  location: string
  permission: NonNullable<FeedItem['permission']>
  visibleScope: NonNullable<FeedItem['visibleScope']>
  uidList: number[]
}>({
  content: '',
  location: '',
  permission: 'open',
  visibleScope: 'all',
  uidList: []
})

// 编辑时是否已取到原有限制名单（取不到就不允许提交，避免静默清空受众）
const editPermLoaded = ref(true)

const permissionOptions = computed(() => [
  { label: t('dynamic.list.permission.open'), value: 'open' },
  { label: t('dynamic.list.permission.part_visible'), value: 'partVisible' },
  { label: t('dynamic.list.permission.not_anyone'), value: 'notAnyone' },
  { label: t('dynamic.list.permission.privacy'), value: 'privacy' }
])

const openEditModal = (feed: FeedItem) => {
  editingFeed.value = feed
  editForm.content = feed.content || ''
  editForm.location = feed.location || ''
  editForm.permission = feed.permission || 'open'
  editForm.visibleScope = feed.visibleScope || 'all'
  editForm.uidList = []
  // 部分可见 / 不给谁看 依赖受限名单；必须先取回原名单，否则提交会把受众清空
  const needList = editForm.permission === 'partVisible' || editForm.permission === 'notAnyone'
  editPermLoaded.value = !needList
  showEditModal.value = true
  if (needList) {
    getFeedPermission({ feedId: String(feed.id) })
      .then((res: any) => {
        const data = res?.data || res || {}
        editForm.uidList = (data.uidList || []).map((v: any) => Number(v))
        editPermLoaded.value = true
      })
      .catch(() => {
        editPermLoaded.value = false
        window.$message.warning(t('dynamic.list.permission.load_fail'))
      })
  }
}

const handleSubmitEdit = async () => {
  if (!editingFeed.value) return
  if (!editForm.content.trim()) {
    window.$message.warning(t('dynamic.messages.publish_empty'))
    return
  }
  const needList = editForm.permission === 'partVisible' || editForm.permission === 'notAnyone'
  if (needList && !editPermLoaded.value) {
    window.$message.warning(t('dynamic.list.permission.load_fail'))
    return
  }
  editLoading.value = true
  try {
    const urls = editingFeed.value.urls || undefined
    await feedStore.updateFeed({
      id: Number(editingFeed.value.id),
      content: editForm.content.trim(),
      mediaType: editingFeed.value.mediaType ?? 0,
      urls,
      videoUrl: editingFeed.value.videoUrl,
      thumbUrl: editingFeed.value.thumbUrl,
      permission: editForm.permission,
      uidList: needList ? editForm.uidList : undefined,
      location: editForm.location,
      visibleScope: editForm.visibleScope,
      mentionUids: (editingFeed.value.mentionList || []).map((m) => Number(m.uid))
    })
    showEditModal.value = false
    window.$message.success(t('dynamic.list.edit_success'))
  } catch (error) {
    console.error('编辑动态失败:', error)
    window.$message.error(t('dynamic.list.edit_fail'))
  } finally {
    editLoading.value = false
  }
}

const getUserAvatar = (item: FeedItem) => {
  if (item.uid) {
    const userInfo = groupStore.getUserInfo(item.uid)
    if (userInfo?.avatar) {
      return AvatarUtils.getAvatarUrl(userInfo.avatar)
    }
  }
  return AvatarUtils.getAvatarUrl('')
}

const getUserName = (item: FeedItem) => {
  if (item.uid) {
    const userInfo = groupStore.getUserInfo(item.uid)
    if (userInfo?.name || userInfo?.myName) {
      return userInfo.name || userInfo.myName
    }
  }
  return t('dynamic.common.unknown_user')
}

const getMoreOptions = (feed: FeedItem) => {
  const options = [
    {
      label: t('dynamic.detail.dropdown.report'),
      key: 'report'
    }
  ]

  if (feed.uid === userStore.userInfo?.uid) {
    options.unshift({
      label: t('dynamic.detail.dropdown.edit'),
      key: 'edit'
    })
    options.unshift({
      label: t('dynamic.detail.dropdown.delete'),
      key: 'delete'
    })
  }

  return options
}

// ==================== 某人的朋友圈 ====================
const showUserFeedModal = ref(false)
const userFeedLoading = ref(false)
const userFeedList = ref<FeedItem[]>([])
const userFeedIsLast = ref(false)
const userFeedCursor = ref('')
const userFeedUid = ref<string>('')

const userFeedTitle = computed(() => t('dynamic.list.user_feed_title', { name: userFeedName.value }))

const userFeedName = computed(() => {
  if (!userFeedUid.value) return t('dynamic.common.unknown_user')
  const info = groupStore.getUserInfo(userFeedUid.value)
  return info?.name || info?.myName || t('dynamic.common.unknown_user')
})

const fetchUserFeed = async (isFresh: boolean) => {
  if (!userFeedUid.value) return
  if (!isFresh && (userFeedIsLast.value || userFeedLoading.value)) return
  userFeedLoading.value = true
  try {
    const resp: any = await feedStore.getUserFeedList(
      userFeedUid.value,
      isFresh,
      isFresh ? '' : userFeedCursor.value,
      20
    )
    const list: FeedItem[] = resp?.list || []
    if (isFresh) userFeedList.value = list
    else userFeedList.value.push(...list)
    userFeedCursor.value = resp?.cursor || ''
    userFeedIsLast.value = !!resp?.isLast
  } catch (error) {
    console.error('获取用户朋友圈失败:', error)
    window.$message.error(t('dynamic.messages.refresh_fail'))
  } finally {
    userFeedLoading.value = false
  }
}

const openUserFeedModal = (uid: string) => {
  if (!uid) return
  userFeedUid.value = uid
  userFeedList.value = []
  userFeedCursor.value = ''
  userFeedIsLast.value = false
  showUserFeedModal.value = true
  fetchUserFeed(true)
}

const loadMoreUserFeed = () => {
  fetchUserFeed(false)
}

const handleMoreAction = async (feed: FeedItem, action: string) => {
  switch (action) {
    case 'delete':
      try {
        await feedStore.deleteFeed(feed.id)
        window.$message.success(t('dynamic.messages.delete_success'))
      } catch (error) {
        console.error('删除动态失败:', error)
        window.$message.error(t('dynamic.messages.delete_fail'))
      }
      break
    case 'edit':
      openEditModal(feed)
      break
    case 'report':
      window.$message.info(t('dynamic.messages.report_todo'))
      break
  }
}

const VIDEO_EXT_REG = /\.(mp4|mov|m4v|webm|avi|wmv|mpg|mpeg|flv|mkv|3gp|ts)(\?|#|$)/i

const isVideoUrl = (url: string) => VIDEO_EXT_REG.test(url || '')

// 图片 + 视频合并列表（保持 urls 原顺序），保证两者使用同一套网格尺寸
const mediaList = (feed: FeedItem) => {
  const list: { type: 'image' | 'video'; url: string }[] = []
  const seen = new Set<string>()
  ;(feed.urls || []).forEach((u) => {
    if (!u || seen.has(u)) return
    seen.add(u)
    list.push({ type: isVideoUrl(u) ? 'video' : 'image', url: u })
  })
  if (!list.some((m) => m.type === 'video') && feed.videoUrl && !seen.has(feed.videoUrl)) {
    list.push({ type: 'video', url: feed.videoUrl })
  }
  return list
}

// 多媒体网格列数：1 个占满一行，2/4 个两列，其余三列（图片与视频共用同一规则）
const mediaGridClass = (count: number) => {
  if (count === 1) return 'grid-cols-1'
  if (count === 2 || count === 4) return 'grid-cols-2'
  return 'grid-cols-3'
}

// 动态中的图片地址列表（剔除视频）
const feedImages = (feed: FeedItem) => (feed.urls || []).filter((u) => !isVideoUrl(u))

// 动态中的视频地址列表：以 urls 中的视频为准，urls 无视频时才回退到单值 videoUrl
const feedVideos = (feed: FeedItem) => {
  const list: string[] = []
  ;(feed.urls || []).forEach((u) => {
    if (isVideoUrl(u) && !list.includes(u)) list.push(u)
  })
  if (list.length === 0 && feed.videoUrl) list.push(feed.videoUrl)
  return list
}

const handlePreviewImage = (images: string[], index: number) => {
  emit('previewImage', images, index)
}

// 视频首帧封面：远程 mp4 直接放进 <video> 时部分设备不渲染首帧，统一抓帧后以图片展示
const videoPosters = reactive<Record<string, string>>({})
const posterRequested = new Set<string>()

const requestPosters = () => {
  const urls = new Set<string>()
  ;(feedList.value || []).forEach((feed) => {
    feedVideos(feed)
      .slice(0, 9)
      .forEach((url) => {
        if (url) urls.add(url)
      })
  })
  urls.forEach((url) => {
    if (videoPosters[url] || posterRequested.has(url)) return
    posterRequested.add(url)
    getVideoPoster(url)
      .then((dataUrl) => {
        if (dataUrl) videoPosters[url] = dataUrl
      })
      .catch(() => {
        // 取帧失败时保留原生 video 兜底
      })
  })
}

watch(
  () => (feedList.value || []).map((feed) => feedVideos(feed).join('|')).join(','),
  () => requestPosters(),
  { immediate: true }
)

const handleVideoPlay = async (url: string) => {
  // 播放统一走本地文件，避免部分设备直接播放远程 mp4 失败
  const playable = await resolvePlayableVideoUrl(url)
  emit('videoPlay', playable || url)
}

const handleLoadMore = () => {
  emit('loadMore')
}

const handleItemClick = (event: MouseEvent, feed: FeedItem) => {
  const target = event.target as HTMLElement
  // 操作按钮、图片/视频、头像等各自有独立交互，不触发进入详情
  const isActionButton =
    target.closest('.action-button') ||
    target.closest('[class*="flex items-center justify-end"]') ||
    target.closest('.media-item') ||
    target.closest('.n-image') ||
    target.closest('video') ||
    target.closest('.n-avatar')

  if (!isActionButton) {
    emit('itemClick', feed.id)
  }
}

const handleToggleLike = async (feed: FeedItem) => {
  try {
    const wasLiked = feed.hasLiked
    const actType = wasLiked ? 2 : 1

    feed.hasLiked = !wasLiked
    if (actType === 1) {
      feed.likeCount = (feed.likeCount || 0) + 1
    } else {
      feed.likeCount = Math.max(0, (feed.likeCount || 1) - 1)
    }

    await feedStore.toggleLike(feed.id, actType)

    try {
      const likeListResult = await feedStore.getLikeList(feed.id)
      if (likeListResult && Array.isArray(likeListResult)) {
        const feedIndex = feedList.value.findIndex((f) => f.id === feed.id)
        if (feedIndex !== -1) {
          feedList.value[feedIndex].likeList = likeListResult
        }
      }
    } catch (error) {
      console.error('获取点赞列表失败:', error)
    }
  } catch (error) {
    console.error('点赞失败:', error)
    feed.hasLiked = !feed.hasLiked
    feed.likeCount = (feed.likeCount || 0) + (feed.hasLiked ? 1 : -1)
    window.$message.error(t('dynamic.messages.like_fail'))
  }
}

const handleShowCommentInput = (feed: FeedItem) => {
  currentCommentFeed.value = feed
  showCommentInput.value = true
}

const handleSubmitComment = async () => {
  if (!currentCommentFeed.value || !commentContent.value.trim()) {
    window.$message.warning(t('dynamic.messages.comment_empty'))
    return
  }

  commentLoading.value = true
  try {
    const feed = currentCommentFeed.value
    const content = commentContent.value.trim()

    await feedStore.addComment(feed.id, content)

    try {
      const commentListResult = await feedStore.getCommentList(feed.id)
      if (Array.isArray(commentListResult)) {
        feed.commentList = commentListResult
        feed.commentCount = commentListResult.length
      }
    } catch (error) {
      console.error('获取评论列表失败:', error)
    }

    commentContent.value = ''
    showCommentInput.value = false
    currentCommentFeed.value = null
  } catch (error) {
    console.error('发表评论失败:', error)
    window.$message.error(t('dynamic.messages.comment_fail'))
  } finally {
    commentLoading.value = false
  }
}
</script>

<style scoped lang="scss">
.dynamic-list-container {
  width: 100%;
  /* 隐藏滚动条 */
  &::-webkit-scrollbar {
    display: none;
  }
  -ms-overflow-style: none;
  scrollbar-width: none;
}

/* 每项底部分隔线，最后一项不显示 */
.feed-item:not(:last-child) {
  border-bottom: 1px solid var(--line-color);
}
</style>
