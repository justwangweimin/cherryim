import { convertFileSrc } from '@tauri-apps/api/core'
import { useFileDownloadStore } from '@/stores/fileDownload'

/**
 * 动态视频封面与播放地址处理
 *
 * 背景：动态里的视频是对象存储的 http 直链，移动端 WebView 直接渲染远程 <video>
 * 时首帧往往不显示（表现为灰黑方块/破图），且部分设备直接播放远程 mp4 会失败。
 * 这里统一做两件事：
 * 1. 取真实首帧转成 dataURL 作为封面图（允许跨域，已在服务端确认 access-control-allow-origin: *）
 * 2. 播放前把视频下载到本地，再用本地文件地址播放（与聊天里的视频播放链路一致）
 */

const firstFrameCache = new Map<string, string>()
const pendingFrame = new Map<string, Promise<string>>()

const MAX_CACHE = 60

// Android WebView 同时能加载的媒体元素很有限，并发抓帧会让大部分 video 卡在 readyState=0，
// 这里统一排队串行执行，保证每个封面都能真正加载出来。
let queue: Promise<void> = Promise.resolve()

const enqueue = <T>(task: () => Promise<T>): Promise<T> => {
  const run = queue.then(task, task)
  queue = run.then(
    () => undefined,
    () => undefined
  )
  return run
}

const rememberFrame = (url: string, dataUrl: string) => {
  if (firstFrameCache.size >= MAX_CACHE) {
    const firstKey = firstFrameCache.keys().next().value
    if (firstKey) firstFrameCache.delete(firstKey)
  }
  firstFrameCache.set(url, dataUrl)
}

const captureFromVideo = (video: HTMLVideoElement): string => {
  const width = video.videoWidth || 0
  const height = video.videoHeight || 0
  if (!width || !height) return ''
  // 控制封面体积：最长边不超过 480px
  const scale = Math.min(1, 480 / Math.max(width, height))
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(width * scale))
  canvas.height = Math.max(1, Math.round(height * scale))
  const ctx = canvas.getContext('2d')
  if (!ctx) return ''
  try {
    ctx.drawImage(video, 0, 0, canvas.width, canvas.height)
    return canvas.toDataURL('image/jpeg', 0.72)
  } catch (_error) {
    // 跨域未放行时会抛安全错误，交给调用方降级
    return ''
  }
}

/** 取视频首帧封面，成功返回 dataURL，失败返回空串 */
export const getVideoPoster = (url: string): Promise<string> => {
  if (!url) return Promise.resolve('')
  const cached = firstFrameCache.get(url)
  if (cached) return Promise.resolve(cached)
  const pending = pendingFrame.get(url)
  if (pending) return pending

  const task = enqueue(
    () =>
      new Promise<string>((resolve) => {
        const video = document.createElement('video')
        let settled = false

        const finish = (dataUrl: string) => {
          if (settled) return
          settled = true
          video.removeAttribute('src')
          try {
            video.load()
          } catch (_error) {
            /* 忽略释放异常 */
          }
          if (video.parentNode) video.parentNode.removeChild(video)
          if (dataUrl) rememberFrame(url, dataUrl)
          pendingFrame.delete(url)
          resolve(dataUrl)
        }

        const timer = window.setTimeout(() => finish(''), 8000)

        video.crossOrigin = 'anonymous'
        video.preload = 'auto'
        video.muted = true
        ;(video as HTMLVideoElement & { playsInline?: boolean }).playsInline = true
        video.style.position = 'fixed'
        video.style.left = '-9999px'
        video.style.top = '0'
        video.style.width = '2px'
        video.style.height = '2px'
        video.style.opacity = '0'
        video.style.pointerEvents = 'none'

        const tryCapture = () => {
          // 稍微等到解码出画面，避免抓到空白帧
          window.setTimeout(() => {
            window.clearTimeout(timer)
            finish(captureFromVideo(video))
          }, 120)
        }

        video.addEventListener('loadeddata', () => {
          // 个别格式在 currentTime=0 时首帧为黑，轻微前移一点点
          try {
            video.currentTime = Math.min(0.05, (video.duration || 1) / 10)
          } catch (_error) {
            /* 忽略 */
          }
          if (video.readyState >= 2) tryCapture()
        })
        video.addEventListener('seeked', tryCapture, { once: true })
        video.addEventListener('error', () => {
          window.clearTimeout(timer)
          finish('')
        })

        document.body.appendChild(video)
        video.src = url
        video.load()

        // 兜底：若 loadeddata 早于监听（缓存命中）也尝试一次
        if (video.readyState >= 2) tryCapture()
      })
  )

  pendingFrame.set(url, task)
  return task
}

/**
 * 获取可播放的本地地址：先下载到应用目录，再用本地文件协议播放。
 * 下载失败时回退到原始网络地址，保证“能播就播”，不因下载失败变成完全不可播。
 */
export const resolvePlayableVideoUrl = async (url: string): Promise<string> => {
  if (!url) return ''
  if (url.startsWith('data:') || url.startsWith('blob:')) return url
  try {
    const fileName = url.split('/').pop()?.split('?')[0] || `video-${Date.now()}.mp4`
    const fileDownloadStore = useFileDownloadStore()
    const localPath = await fileDownloadStore.downloadFile(url, fileName)
    if (localPath) {
      return convertFileSrc(localPath)
    }
  } catch (_error) {
    // 忽略，回退远程地址
  }
  return url
}
