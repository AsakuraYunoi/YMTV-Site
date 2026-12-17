import type { Config } from 'tailwindcss'

const config: Config = {
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{vue,ts}'],
  theme: {
    extend: {
      colors: {
        pujiang: 'rgb(var(--accent-fill-rgb) / <alpha-value>)',
        'pujiang-light': 'rgb(var(--accent-fill-hover-rgb) / <alpha-value>)',
        'apple-link': 'rgb(var(--accent-text-rgb) / <alpha-value>)',
        butter: 'rgb(var(--butter-rgb) / <alpha-value>)',
        blush: 'rgb(var(--blush-rgb) / <alpha-value>)',
        surface: 'rgb(var(--surface-rgb) / <alpha-value>)',
        canvas: 'rgb(var(--canvas-rgb) / <alpha-value>)',
        mist: 'rgb(var(--mist-rgb) / <alpha-value>)',
        ink: 'rgb(var(--ink-rgb) / <alpha-value>)',
        'ink-inverse': 'rgb(var(--ink-inverse-rgb) / <alpha-value>)',
        muted: 'rgb(var(--muted-rgb) / <alpha-value>)',
        faint: 'rgb(var(--faint-rgb) / <alpha-value>)',
        line: 'rgb(var(--line-rgb) / <alpha-value>)',
        danger: 'rgb(var(--danger-rgb) / <alpha-value>)'
      },
      borderRadius: {
        xs: 'var(--radius-xs)',
        sm: 'var(--radius-sm)',
        md: 'var(--radius-md)',
        lg: 'var(--radius-lg)',
        xl: 'var(--radius-xl)',
        card: 'var(--radius-lg)',
        panel: 'var(--radius-xl)',
        bubble: 'var(--radius-md)',
        inner: 'var(--radius-sm)',
        button: 'var(--radius-pill)',
        label: 'var(--radius-pill)'
      },
      boxShadow: {
        soft: '0 1px 2px rgba(0, 0, 0, 0.04)',
        card: '0 2px 8px rgba(0, 0, 0, 0.06)',
        lift: '0 8px 24px rgba(0, 0, 0, 0.12)'
      },
      transitionDuration: {
        250: '240ms'
      },
      transitionTimingFunction: {
        apple: 'cubic-bezier(0.28, 0.11, 0.32, 1)'
      },
      fontFamily: {
        sans: [
          '-apple-system',
          'BlinkMacSystemFont',
          '"SF Pro Display"',
          '"SF Pro Text"',
          '"PingFang SC"',
          '"Hiragino Sans GB"',
          '"Microsoft YaHei"',
          '"Helvetica Neue"',
          'sans-serif'
        ]
      },
      maxWidth: {
        shell: '1040px'
      }
    }
  },
  plugins: []
}

export default config
