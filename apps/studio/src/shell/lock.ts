import "./welcome.css";
import { LOCK } from "../components/icon/icon.ts";
import { badge } from "./permissions.ts";
import { button } from "../components/button/button.ts";
import { codeField } from "../components/code/code.ts";
import { element } from "../core/dom.ts";
import { t } from "../core/i18n.ts";
import { login } from "../core/access.ts";
import { Failure } from "../core/http.ts";
import { faultToast } from "../components/toast/toast.ts";

function wrong(failure: unknown): string | null {
  if (!(failure instanceof Failure)) return null;
  if (failure.code === "access_wrong") return t("access.wrong");
  if (failure.code === "access_wait") return t("access.wait");
  return null;
}

/** The screen that asks a client on the network for the access code. The page loads again after the right code. */
export function lock(): void {
  const screen = element("div", "welcome");
  const step = element("div", "welcome-step");
  const content = element("form", "welcome-content");
  const field = codeField(t("access.code"), "one-time-code");
  const message = element("p", "code-error");
  message.setAttribute("role", "alert");
  const go = button(t("access.open"), { primary: true });
  go.type = "submit";
  go.disabled = true;
  field.node.addEventListener("input", () => {
    go.disabled = !field.complete();
    message.textContent = "";
  });
  content.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!field.complete()) return;
    go.disabled = true;
    login(field.value()).then(
      () => {
        location.reload();
      },
      (failure: unknown) => {
        const said = wrong(failure);
        if (said === null) faultToast(failure);
        else message.textContent = said;
        field.clear();
        go.disabled = true;
      },
    );
  });
  const actions = element("div", "welcome-actions");
  actions.append(go);
  content.append(badge(LOCK), element("h1", "welcome-title", t("access.title")), field.node, message, actions);
  step.append(content);
  screen.append(step);
  document.body.append(screen);
  field.focus();
  // The right code needs no click.
  field.node.addEventListener("input", () => {
    if (field.complete()) content.requestSubmit();
  });
}
