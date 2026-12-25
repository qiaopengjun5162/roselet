import { useState } from 'react'
import { View, Text, Input, Button } from '@tarojs/components'
import Taro from '@tarojs/taro'
import { wechatLogin } from '@/api'
import { getRequestErrorMessage } from '@/utils/request'
import { setToken, setRefreshToken, setUser } from '@/utils/storage'
import { NavBar, TOTAL_HEADER_HEIGHT } from '@/components/NavBar'
import styles from './index.module.css'

export default function Login() {
  const [nickname, setNickname] = useState('')
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')

  async function handleWechatLogin() {
    const trimmed = nickname.trim()
    if (trimmed.length > 20) { setError('昵称 1-20 字'); return }
    setLoading(true); setError('')
    try {
      const { code } = await Taro.login()
      if (!code) throw new Error('empty wx login code')
      const res = await wechatLogin(code, trimmed || undefined)
      setToken(res.access_token); setRefreshToken(res.refresh_token); setUser(res.user)
      Taro.navigateBack()
    } catch (err: unknown) {
      setError(getRequestErrorMessage(err, '微信登录失败，请重试'))
    } finally {
      setLoading(false)
    }
  }

  return (
    <View className={styles.page}>
      <NavBar title="登录" />
      <View className={styles.container} style={{ paddingTop: `${TOTAL_HEADER_HEIGHT + 16}px` }}>
        <View className={styles.card}>
          <Text className={styles.title}>🌹 微信登录</Text>
          <Text className={styles.sub}>首次登录请先取个昵称，已有账号可留空</Text>
          <Input
            className={styles.input}
            placeholder="首次登录取个昵称（1-20 字）"
            maxlength={20}
            value={nickname}
            onInput={e => setNickname(e.detail.value)}
          />
          {error ? <Text className={styles.error}>{error}</Text> : null}
          <Button className={styles.btn} loading={loading} disabled={loading} onClick={handleWechatLogin}>
            {loading ? '登录中...' : '微信一键登录'}
          </Button>
          <Text
            className={styles.legalLink}
            onClick={() => Taro.navigateTo({ url: '/pages/privacy/index' })}
          >
            登录即表示同意《用户协议》与《隐私政策》
          </Text>
        </View>
      </View>
    </View>
  )
}
