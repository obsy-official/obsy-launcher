import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import en from "./locales/en.json";
import ru from "./locales/ru.json";

const resources = {
  en,
  ru,
};

const initialLng =
  typeof localStorage !== "undefined" &&
  localStorage.getItem("obsy:lang") === "ru"
    ? "ru"
    : "en";

i18n.use(initReactI18next).init({
  resources,
  lng: initialLng,
  fallbackLng: "en",
  interpolation: {
    escapeValue: false,
  },
});

export default i18n;
