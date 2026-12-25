import type {
  AuthResponse, Rose, CreateRose,
  PaginatedResponse, UserProfile, LikeResponse, HealthResponse,
  DeactivateAccountResponse,
} from '@roselet/core';
import { request } from '@/utils/request';
import { getUser } from '@/utils/storage';
import { buildPlantBody } from '@/utils/wasm';
import {
  cacheGardenPage,
  confirmOptimisticGardenRose,
  createOptimisticGardenRose,
  rejectOptimisticGardenRose,
} from '@/utils/garden-cache';

/**
 * 微信小程序登录。`code` 来自 `wx.login()`，由服务端换 openid；
 * 首次登录必须带昵称，已有账号可省略。
 */
export function wechatLogin(code: string, nickname?: string): Promise<AuthResponse> {
  const data = nickname ? { code, nickname } : { code };
  return request<AuthResponse>('/api/auth/wechat-login', { method: 'POST', data });
}

/** 注销账号（软删除；30 天内用同一微信可恢复） */
export function deactivateAccount(reason = 'user_requested'): Promise<DeactivateAccountResponse> {
  return request<DeactivateAccountResponse>('/api/auth/deactivate', {
    method: 'POST',
    auth: true,
    data: { reason },
  });
}

/** 举报公开玫瑰（需登录） */
export function reportRose(id: string, reason: string): Promise<void> {
  return request<{ id: number }>(`/api/rose/${id}/report`, {
    method: 'POST',
    auth: true,
    data: { reason },
  }).then(() => undefined);
}

/** 获取花圃玫瑰列表，支持分页和颜色筛选 */
export async function getGarden(page = 1, perPage = 20, color?: string): Promise<PaginatedResponse<Rose>> {
  let path = `/api/garden?page=${page}&per_page=${perPage}`;
  if (color) path += `&color=${color}`;
  const response = await request<PaginatedResponse<Rose>>(path);
  if (page === 1 && !color) await cacheGardenPage(response);
  return response;
}

/** 获取单朵玫瑰详情 */
export function getRose(id: string): Promise<Rose> {
  return request<Rose>(`/api/rose/${id}`, { auth: true });
}

/** 种一朵玫瑰（需 JWT 认证） */
export async function createRose(data: CreateRose): Promise<Rose> {
  const body = await buildPlantBody(data);
  const tempId = await createOptimisticGardenRose(body, getUser()?.nickname ?? '');

  try {
    const rose = await request<Rose>('/api/rose', { method: 'POST', data: body, auth: true });
    await confirmOptimisticGardenRose(tempId, rose);
    return rose;
  } catch (error) {
    await rejectOptimisticGardenRose(tempId);
    throw error;
  }
}

/** 编辑玫瑰（需 JWT，仅 owner） */
export function updateRose(id: string, data: Partial<CreateRose>): Promise<Rose> {
  return request<Rose>(`/api/rose/${id}`, { method: 'PUT', data, auth: true });
}

/** 获取当前用户的花圃（需 JWT，分页） */
export function getMyRoses(page = 1, perPage = 20): Promise<PaginatedResponse<Rose>> {
  return request<PaginatedResponse<Rose>>(`/api/my/roses?page=${page}&per_page=${perPage}`, { auth: true });
}

/** 获取当前用户资料和种花统计（需 JWT 认证） */
export function getUserProfile(): Promise<UserProfile> {
  return request<UserProfile>('/api/user/profile', { auth: true });
}

/** 点赞/取消点赞（需 JWT 认证），返回当前点赞状态和计数 */
export function toggleLike(roseId: string): Promise<LikeResponse> {
  return request<LikeResponse>(`/api/rose/${roseId}/like`, { method: 'POST', auth: true });
}

/** 后端健康状态 */
export function getHealth(): Promise<HealthResponse> {
  return request<HealthResponse>('/health');
}

/** 提交反馈（可选 JWT） */
export function submitFeedback(content: string): Promise<boolean> {
  return request<{ id: number }>('/api/feedback', { method: 'POST', auth: false, data: { content } })
    .then(() => true)
    .catch(() => false);
}
