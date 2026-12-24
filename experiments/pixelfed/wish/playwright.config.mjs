import { defineConfig } from '@playwright/test'

process.loadEnvFile(`${process.env.PIXELFED_LAB ?? '../base/data'}/secrets.env`) // LAB_PASSWORD, from base/lab.sh

export default defineConfig({
  timeout: 60_000,
  fullyParallel: true,
  workers: 4,
  reporter: 'list',
  use: { channel: 'chromium', viewport: { width: 1280, height: 900 }, screenshot: 'only-on-failure' },
  projects: [
    { name: 'old-or-updated', use: { baseURL: 'http://127.0.0.1:8091' } },
    { name: 'new', use: { baseURL: 'http://127.0.0.1:8092' } },
    { name: 'bakery', use: { baseURL: 'http://127.0.0.1:8093' } }, // v0.15.2 with the wish
    { name: 'rebuilt', use: { baseURL: 'http://127.0.0.1:8094' } }, // v0.16.0-beta1 with the wish built again
    { name: 'merged', use: { baseURL: 'http://127.0.0.1:8095' } }, // v0.16.0-beta1 after a plain git merge of the wish
  ],
})
