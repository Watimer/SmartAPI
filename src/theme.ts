import type { GlobalThemeOverrides } from 'naive-ui'

export const theme: GlobalThemeOverrides = {
  common: {
    primaryColor: '#0071e3', primaryColorHover: '#1684f0', primaryColorPressed: '#005bb5', primaryColorSuppl: '#0071e3',
    fontFamily: '-apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", sans-serif',
    fontSize: '13px', fontSizeSmall: '12px', borderRadius: '6px',
    heightSmall: '28px', heightMedium: '32px', heightLarge: '38px',
    textColorBase: '#242830', textColor1: '#242830', textColor2: '#535b68', textColor3: '#89919e',
    borderColor: '#e2e5eb', dividerColor: '#edf0f4', bodyColor: '#f6f7f9',
  },
  Button: { fontWeight: '500' },
  Input: { color: '#ffffff', colorFocus: '#ffffff' },
  Card: { borderRadius: '12px', titleFontSizeMedium: '17px', paddingMedium: '20px' },
}
