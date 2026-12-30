import { useEffect, useState } from 'react'
import { View, Text } from '@tarojs/components'
import Taro from '@tarojs/taro'
import type { Rose } from '@roselet/core'
import { getRose, reportRose } from '@/api'
import { getRequestErrorMessage } from '@/utils/request'
import { getToken } from '@/utils/storage'
import { NavBar, TOTAL_HEADER_HEIGHT } from '@/components/NavBar'
import { colorEmoji } from '@/utils/wasm'
import styles from './index.module.css'

const REPORT_REASONS = ['广告或垃圾信息', '色情低俗', '辱骂或骚扰', '违法或危险内容', '其他']

export default function RoseDetail() {
  const { id } = Taro.getCurrentInstance().router?.params ?? {}
  const [rose, setRose] = useState<Rose | null>(null)
  const [error, setError] = useState('')
  const [reporting, setReporting] = useState(false)

  useEffect(() => { if (!id) return; getRose(id).then(setRose).catch(() => setError('加载失败')) }, [id])

  const handleReport = async () => {
    if (!rose || reporting) return
    if (!getToken()) {
      Taro.showToast({ title: '请先登录', icon: 'none' })
      Taro.navigateTo({ url: '/pages/login/index' })
      return
    }
    let index = -1
    try {
      const res = await Taro.showActionSheet({ itemList: REPORT_REASONS })
      index = res.tapIndex
    } catch (err) {
      const errMsg = err && typeof err === 'object' ? String((err as { errMsg?: unknown }).errMsg ?? '') : ''
      if (!errMsg.includes('cancel')) Taro.showToast({ title: '无法打开举报菜单', icon: 'none' })
      return
    }
    const reason = REPORT_REASONS[index]
    if (!reason) return
    setReporting(true)
    try {
      await reportRose(rose.id, reason)
      Taro.showToast({ title: '举报已提交', icon: 'none' })
    } catch (err) {
      Taro.showToast({ title: getRequestErrorMessage(err, '举报失败，请重试'), icon: 'none' })
    } finally {
      setReporting(false)
    }
  }

  if (error) return <View className={styles.page}><NavBar title="玫瑰" /><Text className={styles.hint}>{error}</Text></View>
  if (!rose)  return <View className={styles.page}><NavBar title="玫瑰" /><Text className={styles.hint}>加载中...</Text></View>

  return (
    <View className={styles.page}>
      <NavBar title="玫瑰详情" />
      <View className={styles.container} style={{ paddingTop: `${TOTAL_HEADER_HEIGHT + 16}px` }}>
        <Text className={styles.emoji}>{colorEmoji(rose.color)}</Text>
        {rose.nickname && <Text className={styles.nick}>@{rose.nickname}</Text>}
        {rose.gratitude && <View className={styles.section}><Text className={styles.sectionTitle}>🌹 感恩</Text><Text className={styles.content}>{rose.gratitude}</Text></View>}
        {rose.anxiety   && <View className={styles.section}><Text className={styles.sectionTitle}>🌵 焦虑</Text><Text className={styles.content}>{rose.anxiety}</Text></View>}
        {rose.hope      && <View className={styles.section}><Text className={styles.sectionTitle}>🌱 期待</Text><Text className={styles.content}>{rose.hope}</Text></View>}
        {rose.ai_reply  && (
          <View className={styles.aiSection}>
            <Text className={styles.aiTitle}>✨ AI生成回应</Text>
            <Text className={styles.aiContent}>{rose.ai_reply}</Text>
          </View>
        )}
        {!rose.is_private && (
          <View className={styles.reportBtn} onClick={handleReport}>
            <Text className={styles.reportText}>{reporting ? '提交中...' : '举报这朵玫瑰'}</Text>
          </View>
        )}
      </View>
    </View>
  )
}
