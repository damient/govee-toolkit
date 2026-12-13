declare const STUDIO_DEV: boolean;
declare const STUDIO_VERSION: string;

/** esbuild writes it from `package.json` at build time. */
export const VERSION: string = STUDIO_VERSION;

/** `true` in the build of `npm run dev`. */
export const DEV: boolean = STUDIO_DEV;

/** The address that the contact links of Studio open. */
export const CONTACT = "contact@gvetk.com";
