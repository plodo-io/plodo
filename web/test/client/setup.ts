// jsdom has no scrolling: the router's scrollBehavior would log "Not implemented" in every test that navigates.
window.scrollTo = () => {};
