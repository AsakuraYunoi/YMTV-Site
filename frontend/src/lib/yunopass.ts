import type { YunoPassConfig } from '../types'

interface YunoPassEnvelope<T> {
  code: number
  message: string
  data: T | null
}

export interface ValidationResult {
  ok: boolean
  value?: string
  error?: string
}

export interface YunoPassUser {
  id: string
  uid: number
  username?: string | null
  email?: string | null
  email_verified: boolean
  nickname?: string | null
  avatar_url?: string | null
  banner_url?: string | null
  user_pool_id?: string | null
  user_pool_name?: string | null
  has_password?: boolean
  created_at?: string | null
}

export interface YunoPassLoginData {
  token: string
  token_type: string
  expires_in: number
  user: YunoPassUser
}

export interface YunoPassChangeEmailData {
  email: string
  token: string
  expires_in: number
}

export interface YunoPassRuntimeConfig {
  email_cooldown_seconds?: number
  turnstile?: {
    enabled: boolean
    site_key?: string | null
  }
  oauth_providers?: Record<string, unknown> | unknown[]
}

export class YunoPassError extends Error {
  readonly status: number
  readonly code?: number

  constructor(message: string, status = 0, code?: number) {
    super(message)
    this.name = 'YunoPassError'
    this.status = status
    this.code = code
  }

  isUnauthorized(): boolean {
    return this.status === 401 || this.code === 401
  }
}

export function isYunoPassError(err: unknown): err is YunoPassError {
  return err instanceof YunoPassError
}

export function isPlaceholderEmail(email?: string | null): boolean {
  if (!email) return true
  return /^null\+\d+@test\.com$/i.test(email.trim())
}

export function validateEmail(input: string): ValidationResult {
  const value = String(input ?? '').trim()
  if (!value) {
    return { ok: false, error: '请输入邮箱地址。' }
  }
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value)) {
    return { ok: false, error: '请输入有效的邮箱地址。' }
  }
  return { ok: true, value }
}

export function validateCode(input: string): ValidationResult {
  const value = String(input ?? '').trim()
  if (!value) {
    return { ok: false, error: '请输入验证码。' }
  }
  if (!/^\d{4,8}$/.test(value)) {
    return { ok: false, error: '请输入有效的数字验证码。' }
  }
  return { ok: true, value }
}

export function validateUsername(input: string): ValidationResult {
  const value = String(input ?? '').trim().toLowerCase()
  if (!value) {
    return { ok: false, error: '请输入用户名。' }
  }
  if (!/^[a-z0-9_-]{3,32}$/.test(value)) {
    return { ok: false, error: '用户名需为 3-32 位小写字母、数字、下划线或短横线。' }
  }
  return { ok: true, value }
}

export function validatePassword(input: string): ValidationResult {
  const value = String(input ?? '')
  const charLen = Array.from(value).length
  if (charLen < 6) {
    return { ok: false, error: '密码长度至少为 6 位。' }
  }
  const byteLen = new TextEncoder().encode(value).length
  if (byteLen > 72) {
    return { ok: false, error: '密码长度不能超过 72 字节。' }
  }
  return { ok: true, value }
}

export function validateNickname(input: string): ValidationResult {
  const value = String(input ?? '').trim()
  if (!value) {
    return { ok: false, error: '请输入昵称。' }
  }
  if (Array.from(value).length > 64) {
    return { ok: false, error: '昵称长度不能超过 64 个字符。' }
  }
  return { ok: true, value }
}

export function validateLoginIdentifier(input: string): ValidationResult {
  const value = String(input ?? '').trim()
  if (!value) {
    return { ok: false, error: '请输入邮箱、用户名或学籍号。' }
  }
  return { ok: true, value }
}

const REQUEST_TIMEOUT_MS = 15_000
let unauthorizedListener: (() => void) | null = null

/**
 * 注册全局 401 未授权回调（由 Pinia store 绑定，用于自动清理本地过期 JWT）。
 */
export function setYunoPassUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedListener = handler
}

function baseUrl(config: YunoPassConfig): string {
  return config.baseUrl.replace(/\/+$/, '')
}

async function yunopassRequest<T>(
  config: YunoPassConfig,
  path: string,
  options: { method?: string; body?: unknown; token?: string | null } = {}
): Promise<T> {
  const headers: Record<string, string> = {}
  if (options.body !== undefined) {
    headers['Content-Type'] = 'application/json'
  }
  if (options.token) {
    headers.Authorization = `Bearer ${options.token}`
  }

  const controller = new AbortController()
  const timeoutId = window.setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS)

  let response: Response
  try {
    response = await fetch(`${baseUrl(config)}${path}`, {
      method: options.method ?? 'GET',
      headers,
      body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
      mode: 'cors',
      signal: controller.signal
    })
  } catch (err) {
    if (err instanceof DOMException && err.name === 'AbortError') {
      throw new YunoPassError('YunoPass 请求超时，请检查网络后重试。', 408)
    }
    throw new YunoPassError('无法连接 YunoPass 认证服务，请稍后重试。', 0)
  } finally {
    window.clearTimeout(timeoutId)
  }

  let payload: YunoPassEnvelope<T> | null = null
  try {
    payload = (await response.json()) as YunoPassEnvelope<T>
  } catch {
    payload = null
  }

  if (response.status === 401 || payload?.code === 401) {
    if (options.token) {
      unauthorizedListener?.()
    }
    const message = payload?.message || 'YunoPass 登录态已过期，请重新登录。'
    throw new YunoPassError(message, 401, payload?.code)
  }

  if (!response.ok || !payload || (payload.code !== 0 && payload.code !== 200)) {
    const message = payload?.message || `YunoPass 请求失败（${response.status}）`
    throw new YunoPassError(message, response.status, payload?.code)
  }

  return payload.data as T
}

export async function fetchRuntimeConfig(
  config: YunoPassConfig
): Promise<YunoPassRuntimeConfig> {
  return yunopassRequest<YunoPassRuntimeConfig>(config, '/api/clients', {
    method: 'GET'
  })
}

export async function sendEmailCode(
  config: YunoPassConfig,
  email: string,
  turnstileToken?: string
): Promise<void> {
  const body: Record<string, unknown> = {
    email: email.trim(),
    client_id: config.clientId.trim()
  }
  if (turnstileToken) {
    body.turnstile_token = turnstileToken
  }
  await yunopassRequest(config, '/api/auth/email/send-code', {
    method: 'POST',
    body
  })
}

export async function registerWithEmail(
  config: YunoPassConfig,
  payload: {
    email: string
    code: string
    password: string
    nickname: string
    username?: string
  }
): Promise<YunoPassLoginData> {
  const body: Record<string, unknown> = {
    email: payload.email.trim(),
    code: payload.code.trim(),
    password: payload.password,
    nickname: payload.nickname.trim(),
    client_id: config.clientId.trim()
  }
  if (payload.username?.trim()) {
    body.username = payload.username.trim()
  }
  return yunopassRequest<YunoPassLoginData>(config, '/api/auth/register', {
    method: 'POST',
    body
  })
}

export async function passwordLogin(
  config: YunoPassConfig,
  identifier: string,
  password: string
): Promise<YunoPassLoginData> {
  const trimmed = identifier.trim()
  const isEmail = trimmed.includes('@') && !trimmed.startsWith('@')
  return yunopassRequest<YunoPassLoginData>(config, '/api/auth/email/password-login', {
    method: 'POST',
    body: {
      ...(isEmail ? { email: trimmed } : {}),
      identifier: trimmed,
      password,
      client_id: config.clientId.trim()
    }
  })
}

export async function resetPasswordWithEmail(
  config: YunoPassConfig,
  payload: {
    email: string
    code: string
    newPassword: string
  }
): Promise<void> {
  await yunopassRequest(config, '/api/auth/email/reset-password', {
    method: 'POST',
    body: {
      client_id: config.clientId.trim(),
      email: payload.email.trim(),
      code: payload.code.trim(),
      new_password: payload.newPassword
    }
  })
}

export async function getUserProfile(
  config: YunoPassConfig,
  token: string
): Promise<YunoPassUser> {
  return yunopassRequest<YunoPassUser>(config, '/api/user/profile', {
    method: 'GET',
    token
  })
}

export async function sendChangeEmailCode(
  config: YunoPassConfig,
  token: string,
  newEmail: string,
  turnstileToken?: string
): Promise<void> {
  const body: Record<string, unknown> = {
    new_email: newEmail.trim()
  }
  if (turnstileToken) {
    body.turnstile_token = turnstileToken
  }
  await yunopassRequest(config, '/api/user/email/send-code', {
    method: 'POST',
    token,
    body
  })
}

export async function changeEmail(
  config: YunoPassConfig,
  token: string,
  newEmail: string,
  code: string
): Promise<YunoPassChangeEmailData> {
  return yunopassRequest<YunoPassChangeEmailData>(config, '/api/user/email/change', {
    method: 'POST',
    token,
    body: {
      new_email: newEmail.trim(),
      code: code.trim()
    }
  })
}

export async function setYunoPassPassword(
  config: YunoPassConfig,
  token: string,
  payload: {
    newPassword: string
    oldPassword?: string
  }
): Promise<void> {
  const body: Record<string, unknown> = {
    new_password: payload.newPassword
  }
  if (payload.oldPassword) {
    body.old_password = payload.oldPassword
  }
  await yunopassRequest(config, '/api/user/password', {
    method: 'POST',
    token,
    body
  })
}

export async function updateUserProfile(
  config: YunoPassConfig,
  token: string,
  payload: {
    nickname?: string
    username?: string
    avatar_url?: string
    banner_url?: string
  }
): Promise<void> {
  const body: Record<string, unknown> = {}
  if (payload.nickname !== undefined) body.nickname = payload.nickname.trim()
  if (payload.username !== undefined) body.username = payload.username.trim()
  if (payload.avatar_url !== undefined) body.avatar_url = payload.avatar_url.trim()
  if (payload.banner_url !== undefined) body.banner_url = payload.banner_url.trim()
  await yunopassRequest(config, '/api/user/profile', {
    method: 'POST',
    token,
    body
  })
}
