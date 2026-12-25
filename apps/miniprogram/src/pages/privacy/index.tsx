import { useState } from 'react'
import { View, Text } from '@tarojs/components'
import Taro from '@tarojs/taro'
import {
  LEGAL_UPDATED_AT,
  PRIVACY_POLICY_SECTIONS,
  PRIVACY_POLICY_TITLE,
  USER_AGREEMENT_SECTIONS,
  USER_AGREEMENT_TITLE,
} from '@roselet/core'
import { NavBar, TOTAL_HEADER_HEIGHT } from '@/components/NavBar'
import styles from './index.module.css'

type LegalTab = 'privacy' | 'agreement'

function initialTab(): LegalTab {
  return Taro.getCurrentInstance().router?.params?.tab === 'agreement' ? 'agreement' : 'privacy'
}

export default function Privacy() {
  const [tab, setTab] = useState<LegalTab>(initialTab)
  const sections = tab === 'privacy' ? PRIVACY_POLICY_SECTIONS : USER_AGREEMENT_SECTIONS

  return (
    <View className={styles.page}>
      <NavBar title="协议与隐私" />
      <View className={styles.container} style={{ paddingTop: `${TOTAL_HEADER_HEIGHT + 16}px` }}>
        <View className={styles.tabs}>
          <View
            className={tab === 'privacy' ? styles.tabActive : styles.tab}
            onClick={() => setTab('privacy')}
          >
            <Text>{PRIVACY_POLICY_TITLE}</Text>
          </View>
          <View
            className={tab === 'agreement' ? styles.tabActive : styles.tab}
            onClick={() => setTab('agreement')}
          >
            <Text>{USER_AGREEMENT_TITLE}</Text>
          </View>
        </View>
        <Text className={styles.updated}>更新日期：{LEGAL_UPDATED_AT}</Text>
        {sections.map((section) => (
          <View key={section.title} className={styles.section}>
            <Text className={styles.sectionTitle}>{section.title}</Text>
            {section.paragraphs.map((paragraph) => (
              <Text key={paragraph} className={styles.paragraph}>{paragraph}</Text>
            ))}
          </View>
        ))}
      </View>
    </View>
  )
}
