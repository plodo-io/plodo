import { reactive } from "vue";
import { ApiError } from "../api/client";

export const DEFAULT_ERROR = "That didn't work. Give it another go.";
const HIDE_AFTER_MS = 4000;

const state = reactive({ message: "", mark: "", visible: false });
let timer: ReturnType<typeof setTimeout> | undefined;

export function useToast() {
  function hide() {
    clearTimeout(timer);
    state.visible = false;
  }
  function show(message: string, mark = "🙈") {
    clearTimeout(timer);
    state.message = message;
    state.mark = mark;
    state.visible = true;
    timer = setTimeout(hide, HIDE_AFTER_MS);
  }
  /** Shows the problem `title` when the error carries one, else the generic message. */
  function showError(error: unknown) {
    show(error instanceof ApiError && error.title ? error.title : DEFAULT_ERROR);
  }
  return { state, show, showError, hide };
}
