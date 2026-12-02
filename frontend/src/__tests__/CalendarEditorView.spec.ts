import { describe, it, expect, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createI18n } from 'vue-i18n'
import { createRouter, createMemoryHistory } from 'vue-router'
import { createPinia } from 'pinia'
import CalendarEditorView from '@/components/calendar/CalendarEditorView.vue'
import CalendarEditorViewDesktop from '@/components/calendar/CalendarEditorViewDesktop.vue'
import en from '@/locales/en.json'

const i18n = createI18n({ legacy: false, locale: 'en', messages: { en } })
const router = createRouter({
  history: createMemoryHistory(),
  routes: [{ path: '/', component: CalendarEditorView }],
})
const pinia = createPinia()

describe('CalendarEditorView', () => {
  // The viewport variant is an async component. Wait for its loader to finish
  // inside the test, then unmount: a loader still importing its chain (Desktop →
  // useCalendarSearch → api.ts → axios) at teardown fails the whole Vitest run
  // with EnvironmentTeardownError even though every test passed (CI, 2026-12-02).
  it('renders the viewport variant before the test ends', async () => {
    const wrapper = mount(CalendarEditorView, {
      global: { plugins: [i18n, router, pinia] },
    })
    expect(wrapper.exists()).toBe(true)
    await vi.waitFor(() =>
      expect(wrapper.findComponent(CalendarEditorViewDesktop).exists()).toBe(true),
    )
    wrapper.unmount()
  })
})
