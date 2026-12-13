import { access, setAccess } from "../../core/access.ts";
import { button } from "../../components/button/button.ts";
import { CHECK, LOCK } from "../../components/icon/icon.ts";
import { codePair } from "../../components/code/pair.ts";
import { element } from "../../core/dom.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { notice } from "../../components/notice/notice.ts";
import { t } from "../../core/i18n.ts";
import { go, pathOf } from "../../core/router.ts";

function finish(): void {
  go(pathOf("home"));
}

/** The last step of the setup: an optional access code. An empty field keeps the code that the server has. */
export function protectStep(): HTMLElement {
  const section = element("section", "scan protect");
  const pair = codePair(t("access.help"));
  const state = element("p", "muted");
  void access().then(
    (now) => {
      state.textContent = now.set ? t("access.kept") : t("access.open.note");
    },
    () => {},
  );
  const skip = button(t("access.skip"));
  skip.addEventListener("click", finish);
  const save = button(t("setup.rooms.finish"), { primary: true, before: CHECK });
  save.disabled = true;
  pair.node.addEventListener("input", () => {
    save.disabled = pair.value() === null;
  });
  save.addEventListener("click", () => {
    const code = pair.value();
    if (code === null) return;
    save.disabled = true;
    setAccess(code).then(finish, (failure: unknown) => {
      save.disabled = false;
      faultToast(failure);
    });
  });
  const card = notice({ icon: LOCK, title: t("access.setup.title"), actions: [pair.node, state], stack: true });
  const buttons = element("div", "buttons end");
  buttons.append(skip, save);
  section.append(card, buttons);
  return section;
}
