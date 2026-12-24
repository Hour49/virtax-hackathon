// The locked check of ../wish against the machines here. See README.md, "The locked check". Only the addresses are new.
import locked from '../wish/playwright.config.mjs'

// A copy of the fork has the address of the fork, but another port leads to it.
const { COPY_PORT } = process.env
const args = COPY_PORT ? [`--host-resolver-rules=MAP fork.localhost:18082 127.0.0.1:${COPY_PORT}`] : []

export default {
  ...locked,
  testDir: '../wish',
  outputDir: '../wish/test-results',
  projects: [
    { name: 'original', use: { baseURL: 'http://pixelfed.localhost:18081' } },
    { name: 'fork', use: { baseURL: 'http://fork.localhost:18082', launchOptions: { args } } },
    { name: 'plain', use: { baseURL: 'http://plain.localhost:18083' } }, // updated without the wish
  ],
}
