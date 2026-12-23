import {
  createYunoPassClient,
  isPlaceholderEmail,
  isYunoPassError,
  validateCode,
  validateEmail,
  validateLoginIdentifier,
  validateNickname,
  validatePassword,
  validateUsername,
  type LoginResponse,
  type UserProfile,
  type YunoPassClient,
} from '@asakurayunoi/yunopass-sdk'
import type { YunoPassConfig } from '../types'

export {
  isPlaceholderEmail,
  isYunoPassError,
  validateCode,
  validateEmail,
  validateLoginIdentifier,
  validateNickname,
  validatePassword,
  validateUsername,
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

let cachedClientKey = ''
let cachedClient: YunoPassClient | null = null
let unauthorizedListener: (() => void) | null = null

/**
 * 注册全局 401 未授权回调（由 Pinia store 绑定，用于自动清理本地过期 JWT）。
 */
export function setYunoPassUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedListener = handler
}

/**
 * 获取或创建绑定到当前配置的 @asakurayunoi/yunopass-sdk 客户端实例。
 */
export function getYunoPassClient(config: YunoPassConfig): YunoPassClient {
  const normalizedBaseUrl = config.baseUrl.replace(/\/+$/, '')
  const normalizedClientId = config.clientId.trim()
  const key = `${normalizedBaseUrl}::${normalizedClientId}`

  if (cachedClient && cachedClientKey === key) {
    return cachedClient
  }

  cachedClientKey = key
  cachedClient = createYunoPassClient({
    baseUrl: normalizedBaseUrl,
    clientId: normalizedClientId,
    timeoutMs: REQUEST_TIMEOUT_MS,
    onUnauthorized: () => {
      unauthorizedListener?.()
    },
  })

  return cachedClient
}

function mapLoginResponse(res: LoginResponse): YunoPassLoginData {
  return {
    token: res.token,
    token_type: res.token_type,
    expires_in: res.expires_in,
    user: res.user as unknown as YunoPassUser,
  }
}

function mapUserProfile(profile: UserProfile): YunoPassUser {
  return profile as unknown as YunoPassUser
}

function normalizeSdkError(err: unknown): never {
  if (isYunoPassError(err)) {
    throw new Error(err.message)
  }
  throw err
}

function handleTokenUnauthorizedIfNeeded(err: unknown): never {
  if (isYunoPassError(err) && err.isUnauthorized()) {
    unauthorizedListener?.()
  }
  return normalizeSdkError(err)
}

export async function fetchRuntimeConfig(
  config: YunoPassConfig
): Promise<YunoPassRuntimeConfig> {
  try {
    const res = await getYunoPassClient(config).public.getClients()
    return res as unknown as YunoPassRuntimeConfig
  } catch (err) {
    return normalizeSdkError(err)
  }
}

export async function sendEmailCode(
  config: YunoPassConfig,
  email: string,
  turnstileToken?: string
): Promise<void> {
  try {
    await getYunoPassClient(config).auth.sendEmailCode({
      email: email.trim(),
      ...(turnstileToken ? { turnstile_token: turnstileToken } : {}),
    })
  } catch (err) {
    normalizeSdkError(err)
  }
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
  try {
    const res = await getYunoPassClient(config).auth.register(
      {
        email: payload.email.trim(),
        code: payload.code.trim(),
        password: payload.password,
        nickname: payload.nickname.trim(),
        ...(payload.username?.trim() ? { username: payload.username.trim() } : {}),
      },
      { autoStoreToken: false }
    )
    return mapLoginResponse(res)
  } catch (err) {
    return normalizeSdkError(err)
  }
}

export async function passwordLogin(
  config: YunoPassConfig,
  identifier: string,
  password: string
): Promise<YunoPassLoginData> {
  try {
    const res = await getYunoPassClient(config).auth.login(
      {
        identifier: identifier.trim(),
        password,
      },
      { autoStoreToken: false }
    )
    return mapLoginResponse(res)
  } catch (err) {
    return normalizeSdkError(err)
  }
}

export async function resetPasswordWithEmail(
  config: YunoPassConfig,
  payload: {
    email: string
    code: string
    newPassword: string
  }
): Promise<void> {
  try {
    await getYunoPassClient(config).auth.resetPassword({
      email: payload.email.trim(),
      code: payload.code.trim(),
      new_password: payload.newPassword,
    })
  } catch (err) {
    normalizeSdkError(err)
  }
}

export async function getUserProfile(
  config: YunoPassConfig,
  token: string
): Promise<YunoPassUser> {
  try {
    const profile = await getYunoPassClient(config).user.getProfile({ token })
    return mapUserProfile(profile)
  } catch (err) {
    return handleTokenUnauthorizedIfNeeded(err)
  }
}

export async function sendChangeEmailCode(
  config: YunoPassConfig,
  token: string,
  newEmail: string,
  turnstileToken?: string
): Promise<void> {
  try {
    await getYunoPassClient(config).user.sendChangeEmailCode(
      {
        new_email: newEmail.trim(),
        ...(turnstileToken ? { turnstile_token: turnstileToken } : {}),
      },
      { token }
    )
  } catch (err) {
    handleTokenUnauthorizedIfNeeded(err)
  }
}

export async function changeEmail(
  config: YunoPassConfig,
  token: string,
  newEmail: string,
  code: string
): Promise<YunoPassChangeEmailData> {
  try {
    return await getYunoPassClient(config).user.changeEmail(
      {
        new_email: newEmail.trim(),
        code: code.trim(),
      },
      { token }
    )
  } catch (err) {
    return handleTokenUnauthorizedIfNeeded(err)
  }
}

export async function setYunoPassPassword(
  config: YunoPassConfig,
  token: string,
  payload: {
    newPassword: string
    oldPassword?: string
  }
): Promise<void> {
  try {
    await getYunoPassClient(config).user.setPassword(
      {
        new_password: payload.newPassword,
        ...(payload.oldPassword ? { old_password: payload.oldPassword } : {}),
      },
      { token }
    )
  } catch (err) {
    handleTokenUnauthorizedIfNeeded(err)
  }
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
  try {
    await getYunoPassClient(config).user.updateProfile(
      {
        ...(payload.nickname !== undefined ? { nickname: payload.nickname } : {}),
        ...(payload.username !== undefined ? { username: payload.username } : {}),
        ...(payload.avatar_url !== undefined ? { avatar_url: payload.avatar_url } : {}),
        ...(payload.banner_url !== undefined ? { banner_url: payload.banner_url } : {}),
      },
      { token }
    )
  } catch (err) {
    handleTokenUnauthorizedIfNeeded(err)
  }
}
