import { defineUilintConfig } from '@uilint/cli';

export default defineUilintConfig({
  layout: {
    distDir: './build',
    build: 'pnpm build',
    server: {
      host: '127.0.0.1',
      port: 4317
    },
    scenarios: {
      empty: { module: './uilint-specs/scenarios/empty.ts', viewports: ['desktop'] },
      populated: { module: './uilint-specs/scenarios/populated.ts', viewports: ['desktop', 'tablet'] },
      selected: { module: './uilint-specs/scenarios/selected.ts', viewports: ['desktop'] },
      'search-active': {
        module: './uilint-specs/scenarios/search-active.ts',
        viewports: ['desktop']
      }
    }
  }
});
