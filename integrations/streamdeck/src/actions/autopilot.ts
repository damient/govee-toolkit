import { autopilot, findProgram, isActive } from "../commands/autopilot.ts";
import type { Studio } from "../studio/studio.ts";
import { wrap } from "../title.ts";
import { type Look, StudioKey, wantedOf } from "./base.ts";

interface AutopilotSettings extends Record<string, string> {
  power: string;
  program: string;
  programName: string;
}

export class AutopilotKey extends StudioKey<AutopilotSettings> {
  constructor(studio: Studio) {
    super("autopilot", studio);
  }

  look({ program = "", programName = "" }: Partial<AutopilotSettings>): Look {
    const on = isActive(this.studio, program);
    const title = wrap(findProgram(this.studio, program)?.name ?? programName);
    return { state: on ? 1 : 0, image: title === "" ? null : `imgs/actions/autopilot-${on ? "on" : "off"}-named.svg`, title };
  }

  press({ power, program = "" }: Partial<AutopilotSettings>, desired: 0 | 1 | null): Promise<void> {
    return autopilot(this.studio, program, wantedOf(power, desired));
  }
}
