import { apiRequest } from './api'

export type UploadKind =
  | 'posts'
  | 'avatars'
  | 'avatar'
  | 'banner'
  | 'carousel'
  | 'storage-cards'
  | 'originals'

export interface UploadOptions {
  kind?: UploadKind
  originalUrl?: string | null
}

export interface MediaVariant {
  label: string
  url: string
  mime: string
  height: number
  size: number
}

export interface MediaInfoResponse {
  url: string
  originalUrl: string | null
  transcodeStatus?: 'none' | 'pending' | 'processing' | 'ready' | 'failed'
  transcodeError?: string | null
  variants?: MediaVariant[]
}

interface PresignResponse {
  fallback: boolean
  uploadUrl?: string
  key?: string
  mediaUrl?: string
  contentType?: string
  filename?: string
}

export function readFileAsDataURL(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(file)
  })
}

function loadImage(source: string) {
  return new Promise<HTMLImageElement>((resolve, reject) => {
    const image = new Image()
    image.onload = () => resolve(image)
    image.onerror = reject
    image.src = source
  })
}

async function canvasToOptimizedBlob(
  canvas: HTMLCanvasElement,
  quality: number
): Promise<{ blob: Blob; mime: string; ext: string } | null> {
  const webpBlob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, 'image/webp', quality)
  )
  if (webpBlob && webpBlob.type === 'image/webp') {
    return { blob: webpBlob, mime: 'image/webp', ext: 'webp' }
  }
  const jpegBlob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, 'image/jpeg', quality)
  )
  if (jpegBlob) {
    return { blob: jpegBlob, mime: 'image/jpeg', ext: 'jpg' }
  }
  return null
}

export async function compressImageFile(file: File, maxWidth = 1600, quality = 0.84) {
  const dataUrl = await readFileAsDataURL(file)
  const image = await loadImage(dataUrl)
  const scale = Math.min(1, maxWidth / image.width)
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.round(image.width * scale))
  canvas.height = Math.max(1, Math.round(image.height * scale))
  const context = canvas.getContext('2d')
  if (!context) return file
  context.drawImage(image, 0, 0, canvas.width, canvas.height)
  const result = await canvasToOptimizedBlob(canvas, quality)
  if (!result) return file
  const baseName = file.name.replace(/\.[^.]+$/, '') || 'image'
  return new File([result.blob], `${baseName}.${result.ext}`, {
    type: result.mime
  })
}

export async function readVideoDuration(file: File): Promise<number> {
  const url = URL.createObjectURL(file)
  const video = document.createElement('video')
  video.preload = 'metadata'
  video.muted = true
  video.playsInline = true
  video.src = url
  try {
    const duration = await new Promise<number>((resolve) => {
      video.onloadedmetadata = () => resolve(Number.isFinite(video.duration) ? video.duration : 0)
      video.onerror = () => resolve(0)
      window.setTimeout(() => resolve(0), 2500)
    })
    return duration
  } finally {
    URL.revokeObjectURL(url)
  }
}

export async function createVideoPosterFile(file: File, firstFrame = false) {
  const url = URL.createObjectURL(file)
  const video = document.createElement('video')
  video.preload = 'auto'
  video.muted = true
  video.playsInline = true
  video.src = url
  try {
    await new Promise<void>((resolve, reject) => {
      video.onloadeddata = () => resolve()
      video.onerror = () => reject(new Error('无法读取视频画面。'))
    })
    const targetTime = firstFrame
      ? Math.min(0.04, video.duration > 0 ? video.duration / 10 : 0.04)
      : Math.min(0.2, video.duration / 3 || 0.2)
    if (targetTime > 0 && Math.abs(video.currentTime - targetTime) > 0.01) {
      video.currentTime = targetTime
      await new Promise<void>((resolve) => {
        video.onseeked = () => resolve()
        window.setTimeout(resolve, 1200)
      })
    }
    const canvas = document.createElement('canvas')
    canvas.width = video.videoWidth || 1280
    canvas.height = video.videoHeight || 720
    const context = canvas.getContext('2d')
    if (!context) throw new Error('无法生成视频封面。')
    context.drawImage(video, 0, 0, canvas.width, canvas.height)
    const result = await canvasToOptimizedBlob(canvas, 0.86)
    if (!result) throw new Error('无法生成视频封面。')
    return new File([result.blob], `poster.${result.ext}`, { type: result.mime })
  } finally {
    URL.revokeObjectURL(url)
  }
}

async function uploadFileViaBackend(
  file: File,
  csrfToken: string | null,
  kind: UploadKind,
  originalUrl?: string | null
) {
  const formData = new FormData()
  formData.append('kind', kind)
  if (originalUrl) {
    formData.append('originalUrl', originalUrl)
  }
  formData.append('file', file)
  const result = await apiRequest<{ url: string }>('/api/uploads', {
    method: 'POST',
    formData,
    csrfToken
  })
  return result.url
}

export async function uploadFile(
  file: File,
  csrfToken: string | null,
  kindOrOptions: UploadKind | UploadOptions = 'posts'
) {
  const kind: UploadKind =
    typeof kindOrOptions === 'string' ? kindOrOptions : (kindOrOptions.kind ?? 'posts')
  const originalUrl =
    typeof kindOrOptions === 'string' ? null : (kindOrOptions.originalUrl ?? null)

  const contentType = (file.type || '').split(';')[0].trim().toLowerCase()
  // 浏览器不支持 WebP 编码回退为 JPEG/PNG 时，走服务端上传接口以触发服务端转码 WebP
  const shouldTranscodeImageOnServer =
    kind !== 'originals' && (contentType === 'image/jpeg' || contentType === 'image/png')

  if (!shouldTranscodeImageOnServer) {
    try {
      const presign = await apiRequest<PresignResponse>('/api/uploads/presign', {
        method: 'POST',
        body: {
          filename: file.name,
          contentType,
          size: file.size,
          kind
        },
        csrfToken
      })
      if (!presign.fallback && presign.uploadUrl && presign.key) {
        const putRes = await fetch(presign.uploadUrl, {
          method: 'PUT',
          headers: {
            'Content-Type': presign.contentType || contentType
          },
          body: file
        })
        if (!putRes.ok) {
          throw new Error(`R2 直传失败 (${putRes.status})`)
        }
        const confirmed = await apiRequest<{ url: string }>('/api/uploads/confirm', {
          method: 'POST',
          body: {
            key: presign.key,
            filename: file.name,
            contentType: presign.contentType || contentType,
            size: file.size,
            ...(originalUrl ? { originalUrl } : {})
          },
          csrfToken
        })
        return confirmed.url
      }
    } catch {
      // R2 预签名未启用或浏览器直传受 CORS 限制时，自动回退后端中转写入
    }
  }

  return uploadFileViaBackend(file, csrfToken, kind, originalUrl)
}

export async function uploadImageWithOptionalOriginal(
  originalFile: File,
  compressedFile: File,
  csrfToken: string | null,
  keepOriginal: boolean,
  kind: UploadKind = 'posts'
) {
  let originalUrl: string | null = null
  if (keepOriginal) {
    originalUrl = await uploadFile(originalFile, csrfToken, { kind: 'originals' })
  }
  return uploadFile(compressedFile, csrfToken, { kind, originalUrl })
}

export function formatFileSize(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}
