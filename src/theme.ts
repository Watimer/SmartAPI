import type { GlobalThemeOverrides } from 'naive-ui'

export const theme: GlobalThemeOverrides = {
  common: {
    primaryColor: '#007aff', primaryColorHover: '#1684f0', primaryColorPressed: '#0062ce', primaryColorSuppl: '#007aff',
    fontFamily: '-apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", sans-serif',
    fontSize: '13px', fontSizeSmall: '12px', borderRadius: '8px',
    heightSmall: '28px', heightMedium: '32px', heightLarge: '38px',
    textColorBase: '#000000', textColor1: '#000000', textColor2: '#3c3c43ba', textColor3: '#3c3c4399',
    borderColor: '#d1d1d6', dividerColor: '#e5e5ea', bodyColor: '#f2f2f7',
  },
  Button: { fontWeight: '500' },
  Input: { color: '#ffffff', colorFocus: '#ffffff' },
  Card: { borderRadius: '12px', titleFontSizeMedium: '17px', paddingMedium: '20px' },
}

export const darkThemeOverrides: GlobalThemeOverrides = {
  common: {
    primaryColor: '#0a84ff', primaryColorHover: '#409cff', primaryColorPressed: '#0068d7', primaryColorSuppl: '#0a84ff',
    fontFamily: '-apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", sans-serif',
    fontSize: '13px', fontSizeSmall: '12px', borderRadius: '8px',
    heightSmall: '28px', heightMedium: '32px', heightLarge: '38px',
    textColorBase: '#ffffff', textColor1: '#ffffff', textColor2: '#ebebf599', textColor3: '#ebebf599',
    borderColor: '#38383a', dividerColor: '#2c2c2e', bodyColor: '#000000',
  },
  Button: { fontWeight: '500' },
  Input: { color: '#2c2c2e', colorFocus: '#2c2c2e' },
  Card: { borderRadius: '12px', titleFontSizeMedium: '17px', paddingMedium: '20px' },
}
