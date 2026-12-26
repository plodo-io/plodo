import { createRouter, createWebHashHistory, type RouterHistory } from "vue-router";
import Start from "../views/Start.vue";
import Session from "../views/Session.vue";
import Privacy from "../views/PrivacyPolicy.vue";
import Terms from "../views/Terms.vue";
import { useSessionStore } from "../stores/session";

export function createAppRouter(history: RouterHistory = createWebHashHistory()) {
  const router = createRouter({
    history,
    // A new page starts at the top, and so does a code link opened in a tab that is already on the site (the in-page
    // links scroll by themselves).
    scrollBehavior: (to, from) =>
      to.name !== from.name || (to.params.id && to.params.id !== from.params.id) ? { top: 0 } : false,
    routes: [
      { path: "/start/:id?", name: "Start", component: Start, props: true },
      { path: "/session/:id?", name: "Session", component: Session, props: true },
      { path: "/privacy", name: "Privacy", component: Privacy },
      { path: "/terms", name: "Terms", component: Terms },
      { path: "/:pathMatch(.*)*", redirect: { name: "Start", params: {} } },
    ],
  });

  router.beforeEach((to) => {
    if (to.name !== "Session") return;
    const store = useSessionStore();
    const id = Array.isArray(to.params.id) ? to.params.id[0] : to.params.id;
    // Not joined, or joined to another session than the address names: join that one first.
    if (!store.isAuthenticated || (id && id !== store.session?.id)) return { name: "Start", params: { id } };
  });
  return router;
}
