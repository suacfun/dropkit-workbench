import {defineConfig} from '@playwright/test'
export default defineConfig({testDir:'tests/e2e',workers:1,timeout:100000,retries:0,reporter:'line'})
