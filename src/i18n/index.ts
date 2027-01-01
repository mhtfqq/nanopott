// Every text of the UI in English and Indonesian. `id` must have the same shape as `en`, so a
// missing translation is a type error.
import { en, type Text } from "./en";
import { id } from "./id";
import { language, useLanguage, type Language } from "./language";

export { locale, setLanguage, useLanguage, type Language } from "./language";
export type { Text } from "./en";

const TEXTS: Record<Language, Text> = { en, id };

export function useText(): Text {
  return TEXTS[useLanguage()];
}

/** For code outside components; read it again for every message. */
export function text(): Text {
  return TEXTS[language()];
}
