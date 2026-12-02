import { imRequest } from '@/utils/ImRequestUtils'
import { ImUrlEnum } from '@/enums'
import { wgs84ToGcj02 } from '@/utils/CoordinateTransform'

type TransformedCoordinate = {
  lat: number
  lng: number
}

type AddressComponent = {
  province: string
  city: string
  district: string
  street: string
  street_number: string
}

type ReverseGeocodeResult = {
  address: string
  formatted_addresses: {
    recommend: string
    rough: string
  }
  address_component: AddressComponent
  ad_info: {
    nation_code: string
    adcode: string
    city_code: string
  }
}
// 使用后端代理，不再需要 JSONP

// 坐标系转换（WGS84 -> GCJ-02）
// 后端代理在腾讯 key 失败（如配额耗尽 status=121）时会把 {status, message} 塞进 data，
// 此时 data.lat / data.lng 是 undefined；必须回退到本地转换，否则 NaN 会一路传到
// getStaticMap，最终在 Rust 层被序列化成 null 并触发 builder error。
export const transformCoordinates = async (lat: number, lng: number): Promise<TransformedCoordinate> => {
  if (!Number.isFinite(lat) || !Number.isFinite(lng) || lat < -90 || lat > 90 || lng < -180 || lng > 180) {
    throw new Error('坐标范围无效')
  }
  try {
    const data = await imRequest<{ lat?: number; lng?: number; status?: number; message?: string }>({
      url: ImUrlEnum.MAP_COORD_TRANSLATE,
      params: { lat, lng }
    })
    if (data && Number.isFinite(data.lat) && Number.isFinite(data.lng)) {
      return { lat: data.lat as number, lng: data.lng as number }
    }
    // 后端返回了错误对象（如 status=121 key 配额耗尽），回退到本地算法
    console.warn('[mapApi] 坐标转换代理返回无效结果，回退本地算法:', data)
    return wgs84ToGcj02(lat, lng)
  } catch (_error) {
    return wgs84ToGcj02(lat, lng)
  }
}

// 逆地理编码（获取地址信息）
export const reverseGeocode = async (lat: number, lng: number): Promise<ReverseGeocodeResult | null> => {
  if (!Number.isFinite(lat) || !Number.isFinite(lng) || lat < -90 || lat > 90 || lng < -180 || lng > 180) {
    return null
  }
  try {
    const data = await imRequest<ReverseGeocodeResult>({
      url: ImUrlEnum.MAP_REVERSE_GEOCODE,
      params: { lat, lng }
    })
    return data
  } catch (_error) {
    return null
  }
}

export const getStaticMap = async (lat: number, lng: number, width = 600, height = 400, zoom = 18): Promise<string> => {
  if (!Number.isFinite(lat) || !Number.isFinite(lng)) {
    throw new Error('地图坐标无效')
  }
  const data = await imRequest<{ dataUrl?: string; status?: number; message?: string }>({
    url: ImUrlEnum.MAP_STATIC,
    params: { lat, lng, width, height, zoom }
  })
  // 服务端在腾讯返回错误时会透传 status / message 并把 dataUrl 置空，
  // 此时直接抛出可读错误，避免前端拿空串渲染出一块空白区域。
  if (data?.status !== undefined && data.status !== 0) {
    throw new Error(data.message || `地图服务错误（status ${data.status}）`)
  }
  return data?.dataUrl || ''
}
