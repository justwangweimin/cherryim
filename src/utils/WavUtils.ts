/**
 * WAV 文件头解析工具
 *
 * 录音链路（cpal → hound → wav）产出的文件，如果底层麦克风不可用，
 * 往往只写得出 44 字节的文件头而没有任何采样数据。
 * 这种"空录音"如果照常提交，会变成一条时长 60 秒的静音语音消息。
 * 因此在发送前必须用真实采样数据判断录音是否有效。
 */

export interface WavInfo {
  /** 采样率 (Hz) */
  sampleRate: number
  /** 声道数 */
  channels: number
  /** 每个采样点的位数 */
  bitsPerSample: number
  /** 音频数据段字节数（不含文件头） */
  dataBytes: number
  /** 实际音频时长（秒），由采样数据推算；无数据时为 0 */
  duration: number
  /** 是否解析成功 */
  valid: boolean
}

const EMPTY_INFO: WavInfo = {
  sampleRate: 0,
  channels: 0,
  bitsPerSample: 0,
  dataBytes: 0,
  duration: 0,
  valid: false
}

/**
 * 解析 WAV 文件头，读取采样率、声道数与音频数据长度
 */
export function parseWavInfo(buffer: ArrayBuffer): WavInfo {
  try {
    const view = new DataView(buffer)
    const total = view.byteLength

    // 最小 RIFF/WAVE 头为 12 字节
    if (total < 12) return { ...EMPTY_INFO }

    const readTag = (offset: number): string =>
      String.fromCharCode(
        view.getUint8(offset),
        view.getUint8(offset + 1),
        view.getUint8(offset + 2),
        view.getUint8(offset + 3)
      )

    if (readTag(0) !== 'RIFF' || readTag(8) !== 'WAVE') {
      return { ...EMPTY_INFO }
    }

    let sampleRate = 0
    let channels = 0
    let bitsPerSample = 0
    let dataBytes = 0
    let fmtFound = false
    let dataFound = false

    // 从 12 字节开始遍历 chunk
    let offset = 12
    while (offset + 8 <= total) {
      const chunkId = readTag(offset)
      const chunkSize = view.getUint32(offset + 4, true)
      const body = offset + 8

      if (chunkId === 'fmt ' && body + 16 <= total) {
        channels = view.getUint16(body + 2, true)
        sampleRate = view.getUint32(body + 4, true)
        bitsPerSample = view.getUint16(body + 14, true)
        fmtFound = true
      } else if (chunkId === 'data') {
        // data chunk 长度可能被截断，取实际可用字节数
        const available = Math.max(0, total - body)
        dataBytes = Math.min(chunkSize, available)
        dataFound = true
      }

      // chunk 按偶数字节对齐
      offset = body + chunkSize + (chunkSize % 2)
    }

    if (!fmtFound || !dataFound) {
      return { ...EMPTY_INFO }
    }

    const bytesPerSecond = sampleRate * channels * (bitsPerSample / 8)
    const duration = bytesPerSecond > 0 ? dataBytes / bytesPerSecond : 0

    return {
      sampleRate,
      channels,
      bitsPerSample,
      dataBytes,
      duration,
      valid: true
    }
  } catch {
    return { ...EMPTY_INFO }
  }
}
