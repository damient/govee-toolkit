// A toast on each page when a change by a user stops the program of Autopilot.

import { listen } from "../core/events.ts";
import { t } from "../core/i18n.ts";
import { toast } from "../components/toast/toast.ts";

export function watchAutopilot(): void {
  listen((event) => {
    if (event.kind === "autopilot" && event.stopped === "manual") toast({ tone: "info", title: t("autopilot.stopped"), body: t("autopilot.stopped.body") });
  });
}
