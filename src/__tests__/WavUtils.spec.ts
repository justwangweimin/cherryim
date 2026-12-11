import { describe, expect, it } from 'vitest'
import { parseWavInfo } from '../utils/WavUtils'

/** 构造一个标准 44 字节头 + 采样数据的 WAV */
function makeWav(dataBytes: number, sampleRate = 44100, channels = 1, bits = 16): ArrayBuffer {
  const buffer = new ArrayBuffer(44 + dataBytes)
  const v = new DataView(buffer)
  const write = (off: number, s: string) => {
    for (let i = 0; i < s.length; i++) v.setUint8(off + i, s.charCodeAt(i))
  }
  write(0, 'RIFF')
  v.setUint32(4, 36 + dataBytes, true)
  write(8, 'WAVE')
  write(12, 'fmt ')
  v.setUint32(16, 16, true)
  v.setUint16(20, 1, true)
  v.setUint16(22, channels, true)
  v.setUint32(24, sampleRate, true)
  v.setUint32(28, (sampleRate * channels * bits) / 8, true)
  v.setUint16(32, (channels * bits) / 8, true)
  v.setUint16(34, bits, true)
  write(36, 'data')
  v.setUint32(40, dataBytes, true)
  return buffer
}

describe('parseWavInfo', () => {
  it('识别空录音（只有文件头，没有任何采样数据）', () => {
    const info = parseWavInfo(makeWav(0))
    expect(info.valid).toBe(true)
    expect(info.dataBytes).toBe(0)
    expect(info.duration).toBe(0)
  })

  it('按采样数据推算真实时长', () => {
    // 44100Hz 单声道 16bit = 88200 字节/秒，88200 字节 = 1 秒
    const info = parseWavInfo(makeWav(88200))
    expect(info.valid).toBe(true)
    expect(info.sampleRate).toBe(44100)
    expect(info.channels).toBe(1)
    expect(info.bitsPerSample).toBe(16)
    expect(info.dataBytes).toBe(88200)
    expect(info.duration).toBeCloseTo(1, 3)
  })

  it('非 WAV 数据返回 invalid', () => {
    const junk = new Uint8Array(64).buffer
    const info = parseWavInfo(junk)
    expect(info.valid).toBe(false)
    expect(info.dataBytes).toBe(0)
  })

  it('过短数据返回 invalid', () => {
    expect(parseWavInfo(new ArrayBuffer(4)).valid).toBe(false)
  })
})
