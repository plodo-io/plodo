import { describe, it, expect } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia } from "pinia";
import { createMemoryHistory } from "vue-router";
import App from "../../src/client/App.vue";
import { createAppRouter } from "../../src/client/router";

async function open(path: string) {
  window.scrollTo = () => {};
  const router = createAppRouter(createMemoryHistory());
  await router.push(path);
  const wrapper = mount(App, { global: { plugins: [createPinia(), router] }, attachTo: document.body });
  await flushPromises();
  return { wrapper, router };
}

describe("direct link /start/<code>", () => {
  it("shows only the join card, with the code filled in", async () => {
    const { wrapper } = await open("/start/ABC-DEF");
    expect((wrapper.get(".code-input").element as HTMLInputElement).value).toBe("ABC-DEF");
    expect(wrapper.find("#how").exists()).toBe(false);
    wrapper.unmount();
  });

  it("shows the whole site without a code", async () => {
    const { wrapper } = await open("/start");
    expect(wrapper.find("#how").exists()).toBe(true);
    expect(wrapper.find("#join .code-input").exists()).toBe(true);
    wrapper.unmount();
  });

  it("leaves the join card for the site from a menu link", async () => {
    Element.prototype.scrollIntoView = () => {};
    const { wrapper, router } = await open("/start/ABC-DEF");
    await wrapper.findAll(".nav-link")[0]!.trigger("click");
    await flushPromises();
    expect(router.currentRoute.value.fullPath).toBe("/start");
    expect(wrapper.find("#how").exists()).toBe(true);
    wrapper.unmount();
  });
});
