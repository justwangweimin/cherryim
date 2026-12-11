import { BaseDirectory, create, exists, mkdir, readFile } from '@tauri-apps/plugin-fs'
import { startRecording, stopRecording } from 'tauri-plugin-mic-recorder-api'
import { useUserStore } from '@/stores/user'
import { calculateCompressionRatio, compressAudioToMp3, getAudioInfo } from '@/utils/AudioCompression'
import { getImageCache } from '@/utils/PathUtil.ts'
import { isMobile } from '@/utils/PlatformConstants'
import { UploadSceneEnum } from '../enums'
import { useUpload } from './useUpload'
import { removeTempFile } from '@/utils/TempFileManager'
import { parseWavInfo } from '@/utils/WavUtils'

// 导入worker计时器
let timerWorker: Worker | null = null

/** 录音失败的原因分类 */
export type VoiceRecordErrorReason = 'start' | 'stop' | 'empty'

type VoiceRecordRustOptions = {
  onStart?: () => void
  onStop?: (audioBlob: Blob, duration: number, localPath: string) => void
  onError?: (error: string, reason: VoiceRecordErrorReason) => void
}

export const useVoiceRecordRust = (options: VoiceRecordRustOptions = {}) => {
  // 用户store
  const userStore = useUserStore()
  const isRecording = ref(false)
  const recordingTime = ref(0)
  const audioLevel = ref(0)
  const startTime = ref(0)
  const audioMonitor = ref<NodeJS.Timeout | null>(null)
  const timerMsgId = 'voiceRecordTimer' // worker计时器的消息ID
  const { generateHashKey } = useUpload()

  /** 复位所有录音相关状态（计时器、录音标记、计时） */
  const resetRecordingState = () => {
    isRecording.value = false
    recordingTime.value = 0
    startTime.value = 0

    if (timerWorker) {
      timerWorker.postMessage({
        type: 'clearTimer',
        msgId: timerMsgId
      })
    }

    if (audioMonitor.value) {
      clearInterval(audioMonitor.value)
      audioMonitor.value = null
    }
  }

  /** 开始录音 */
  const startRecordingAudio = async () => {
    try {
      // 如果有录音正在进行，先停止再开始新录音
      if (isRecording.value) {
        await stopRecordingAudio()
      }

      // 调用Rust后端开始录音
      await startRecording()

      isRecording.value = true
      startTime.value = Date.now()
      recordingTime.value = 0

      // 初始化worker计时器
      if (!timerWorker) {
        timerWorker = new Worker(new URL('../workers/timer.worker.ts', import.meta.url))

        // 监听worker消息
        timerWorker.onmessage = (e) => {
          const { type, msgId } = e.data

          if (type === 'timeout' && msgId === timerMsgId) {
            // 每秒更新录音时间
            if (isRecording.value) {
              const currentTime = Math.floor((Date.now() - startTime.value) / 1000)
              recordingTime.value = currentTime

              // 检查是否达到60秒限制
              if (currentTime === 59) {
                // 达到60秒，自动停止录音
                stopRecordingAudio()
                return
              }

              // 重新启动1秒定时器
              timerWorker?.postMessage({
                type: 'startTimer',
                msgId: timerMsgId,
                duration: 1000
              })
            }
          }
        }

        timerWorker.onerror = (error) => {
          console.error('[VoiceRecord Worker Error]', error)
        }
      }

      // 开始worker计时
      timerWorker.postMessage({
        type: 'startTimer',
        msgId: timerMsgId,
        duration: 1000
      })

      options.onStart?.()
    } catch (error) {
      console.error('开始录音失败:', error)
      // 录音启动失败时必须彻底复位：否则计时器仍在跑、UI 仍显示"正在录音"
      resetRecordingState()
      options.onError?.('录音失败', 'start')
    }
  }

  /** 停止录音 */
  const stopRecordingAudio = async () => {
    try {
      if (!isRecording.value) return

      // 调用Rust后端停止录音
      const audioPath = await stopRecording()

      const elapsed = (Date.now() - startTime.value) / 1000

      // 停止后立即复位：结束计时、清掉 worker 定时器
      resetRecordingState()

      // 如果有音频文件路径，立即处理并显示录音结果
      if (audioPath) {
        // 读取录音文件
        const audioData = await readFile(audioPath)

        // 校验是否真的录到了声音。
        // 麦克风不可用时（模拟器无输入设备 / 权限被拒），
        // 底层只会写出一个文件头而没有任何采样数据，
        // 若放任通过，就会变成一条"时长 60 秒"的静音语音消息。
        const wav = parseWavInfo(audioData.buffer as ArrayBuffer)
        if (!wav.valid || wav.dataBytes <= 0) {
          console.error('未捕获到音频数据:', wav)
          await removeTempFile(audioPath, { reason: '删除空录音文件失败' })
          options.onError?.('未捕获到声音', 'empty')
          return
        }

        // 实际时长以采样数据推算为准，避免界面显示的时长与音频对不上
        const duration = wav.duration > 0 ? wav.duration : elapsed

        // 获取原始音频信息
        const originalInfo = await getAudioInfo(audioData.buffer as any)
        console.log('原始音频信息:', {
          duration: `${originalInfo.duration.toFixed(2)}秒`,
          sampleRate: `${originalInfo.sampleRate}Hz`,
          channels: originalInfo.channels,
          size: `${(originalInfo.size / 1024 / 1024).toFixed(2)}MB`
        })

        // 压缩音频为MP3格式
        const compressedBlob = await compressAudioToMp3(audioData.buffer as any, {
          channels: 1, // 单声道
          sampleRate: 22050, // 降低采样率
          bitRate: 64 // 较低比特率
        })

        // 计算压缩比
        const compressionRatio = calculateCompressionRatio(originalInfo.size, compressedBlob.size)
        console.log('音频压缩完成:', {
          originalSize: `${(originalInfo.size / 1024 / 1024).toFixed(2)}MB`,
          compressedSize: `${(compressedBlob.size / 1024 / 1024).toFixed(2)}MB`,
          compressionRatio: `${compressionRatio}%`
        })

        // 立即回调显示录音结果，传递压缩后的音频
        options.onStop?.(compressedBlob, duration, audioPath)

        // 异步处理缓存，不阻塞UI更新；缓存完成后用稳定路径再次回调
        saveAudioToCache(compressedBlob, duration)
          .catch((error) => {
            console.error('缓存音频文件失败:', error)
          })
          .finally(() => {
            // 删除原始的wav文件，释放磁盘空间
            removeTempFile(audioPath, { reason: '删除原始录音文件失败' })
          })
      }
    } catch (error) {
      console.error('停止录音或压缩失败:', error)

      // 确保录音状态被正确重置（计时、worker 定时器都要清）
      resetRecordingState()

      options.onError?.('停止录音失败', 'stop')
    }
  }

  /** 取消录音 */
  const cancelRecordingAudio = async () => {
    try {
      if (!isRecording.value) return

      // 调用Rust后端停止录音，但不处理返回的音频文件
      await stopRecording()
      console.log('取消录音')

      isRecording.value = false

      // 清理worker定时器
      if (timerWorker) {
        timerWorker.postMessage({
          type: 'clearTimer',
          msgId: timerMsgId
        })
      }

      if (audioMonitor.value) {
        clearInterval(audioMonitor.value)
        audioMonitor.value = null
      }
    } catch (error) {
      console.error('取消录音失败:', error)
      // 确保状态被重置
      resetRecordingState()
      options.onError?.('取消录音失败', 'stop')
    }
  }

  /** 保存音频到本地缓存 */
  const saveAudioToCache = async (audioBlob: Blob, duration: number) => {
    const getFileHashName = async (tempFileName: string) => {
      const audioFile = new File([audioBlob], tempFileName)
      // 计算文件真正的资源哈希文件名
      const resourceFileName = await generateHashKey(
        { scene: UploadSceneEnum.CHAT, enableDeduplication: true }, // 这里的UploadSceneEnum随便选，反正只需要哈希值文件名
        audioFile,
        tempFileName
      )

      return resourceFileName.split('/').pop() as string
    }

    try {
      const userUid = userStore.userInfo!.uid
      if (!userUid) {
        throw new Error('用户未登录')
      }

      // 生成文件名
      const timestamp = Date.now()
      const fileName = `voice_${timestamp}.mp3`

      // 获取缓存路径
      const audioFolder = 'audio'
      const cachePath = getImageCache(audioFolder, userUid.toString())

      const fileHashName = await getFileHashName(fileName)
      const fullPath = cachePath + fileHashName

      // 确保目录存在
      const baseDir = isMobile() ? BaseDirectory.AppData : BaseDirectory.AppCache
      const dirExists = await exists(cachePath, { baseDir })
      if (!dirExists) {
        await mkdir(cachePath, { baseDir, recursive: true })
      }

      // 将Blob转换为ArrayBuffer
      const arrayBuffer = await audioBlob.arrayBuffer()

      // 保存到本地文件
      const file = await create(fullPath, { baseDir })
      await file.write(new Uint8Array(arrayBuffer))
      await file.close()

      console.log('音频文件已保存到:', fullPath)

      // 调用回调，传递本地路径
      options.onStop?.(audioBlob, duration, fullPath)
    } catch (error) {
      console.error('保存音频文件失败:', error)
      // 这里不回调 onError：录音数据本身是有效的，
      // 只是缓存路径不可用，交给发送前的存在性校验兜底。
      window.$message?.error('音频保存失败')
      throw error
    }
  }

  // 格式化录音时间
  const formatTime = (seconds: number) => {
    const roundedSeconds = Math.round(seconds)
    const mins = Math.floor(roundedSeconds / 60)
    const secs = roundedSeconds % 60
    return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`
  }

  // 清理资源
  onUnmounted(() => {
    cancelRecordingAudio()
    // 清理worker
    if (timerWorker) {
      timerWorker.postMessage({
        type: 'clearTimer',
        msgId: timerMsgId
      })
      timerWorker.terminate()
      timerWorker = null
    }
  })

  return {
    isRecording: readonly(isRecording),
    recordingTime: readonly(recordingTime),
    audioLevel: readonly(audioLevel),
    startRecording: startRecordingAudio,
    stopRecording: stopRecordingAudio,
    cancelRecording: cancelRecordingAudio,
    formatTime
  }
}
