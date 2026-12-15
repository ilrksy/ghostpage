import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir:'./tests', workers:1, forbidOnly:true, timeout:75_000,
  use:{
    ...devices['Desktop Chrome'],
    baseURL:process.env.GHOST_TEST_URL??process.env.APP_URL??'http://127.0.0.1:18770',
    channel:process.env.GHOST_CHROME_CHANNEL || undefined,
    trace:'retain-on-failure',
  },
});
