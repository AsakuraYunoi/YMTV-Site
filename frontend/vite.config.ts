import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from 'tailwindcss'
import autoprefixer from 'autoprefixer'
import tailwindConfig from './tailwind.config'

export default defineConfig({
  plugins: [
    vue({
      template: {
        transformAssetUrls: {
          includeAbsolute: false
        }
      }
    })
  ],
  css: {
    postcss: {
      plugins: [tailwindcss(tailwindConfig), autoprefixer()]
    }
  },
  server: {
    port: 5174,
    watch: {
      ignored: ['**/*.tmpdir/**', '**/*.tmp', '**/.*.tmpdir/**']
    },
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8192',
        changeOrigin: true
      },
      '/media': {
        target: 'http://127.0.0.1:8192',
        changeOrigin: true
      }
    }
  },
  build: {
    outDir: 'dist',
    target: ['es2020', 'safari14'],
    rollupOptions: {
      output: {
        manualChunks: {
          'vue-vendor': ['vue', 'vue-router', 'pinia'],
          'icons-vendor': [
            '@fortawesome/fontawesome-svg-core',
            '@fortawesome/free-solid-svg-icons',
            '@fortawesome/vue-fontawesome'
          ]
        }
      }
    }
  }
})
