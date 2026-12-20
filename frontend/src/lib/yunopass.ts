import type { YunoPassConfig } from '../types'

interface YunoPassEnvelope<T> {
  code: number
  message: string
  data: T | null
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

const REQUEST_TIMEOUT_MS = 15_000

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
      throw new Error('YunoPass 请求超时，请检查网络后重试。')
    }
    throw new Error('无法连接 YunoPass 认证服务，请稍后重试。')
  } finally {
    window.clearTimeout(timeoutId)
  }

  let payload: YunoPassEnvelope<T> | null = null
  try {
    payload = (await response.json()) as YunoPassEnvelope<T>
  } catch {
    payload = null
  }

  if (!response.ok || !payload || (payload.code !== 0 && payload.code !== 200)) {
    const message = payload?.message || `YunoPass 请求失败（${response.status}）`
    throw new Error(message)
  }

  return payload.data as T
}

export function isPlaceholderEmail(email?: string | null): boolean {
  if (!email) return true
  return /^null\+\d+@test\.com$/i.test(email.trim())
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
    client_id: config.clientId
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
  }
): Promise<YunoPassLoginData> {
  return yunopassRequest<YunoPassLoginData>(config, '/api/auth/register', {
    method: 'POST',
    body: {
      email: payload.email.trim(),
      code: payload.code.trim(),
      password: payload.password,
      nickname: payload.nickname.trim(),
      client_id: config.clientId
    }
  })
}

export async function passwordLogin(
  config: YunoPassConfig,
  identifier: string,
  password: string
): Promise<YunoPassLoginData> {
  const trimmed = identifier.trim()
  const isEmail = trimmed.includes('@')
  return yunopassRequest<YunoPassLoginData>(config, '/api/auth/email/password-login', {
    method: 'POST',
    body: {
      ...(isEmail ? { email: trimmed } : {}),
      identifier: trimmed,
      password,
      client_id: config.clientId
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
      client_id: config.clientId,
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
