// The locked check of ../wish against the machines here. See README.md, "The locked check". Only the addresses are new.
import locked from '../wish/playwright.config.mjs'

export default {
  ...locked,
  testDir: '../wish',
  outputDir: '../wish/test-results',
  projects: [
    { name: 'original', use: { baseURL: 'http://pixelfed.localhost:18081' } },
    { name: 'fork', use: { baseURL: 'http://fork.localhost:18082' } },
    { name: 'plain', use: { baseURL: 'http://plain.localhost:18083' } }, // updated without the wish
  ],
}
