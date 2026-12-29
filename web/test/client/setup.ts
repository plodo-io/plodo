// jsdom has no scrolling: the router's scrollBehavior would log "Not implemented" in every test that navigates.
window.scrollTo = () => {};

// A tab's session is kept in session storage: each test starts as a new tab.
import { afterEach } from "vitest";
afterEach(() => window.sessionStorage.clear());
