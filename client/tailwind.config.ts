import { type Config } from "tailwindcss";
import typography from "@tailwindcss/typography";

export default {
  content: ["./src/**/*.{astro,ts,tsx,js,jsx}"],
  theme: {
    extend: {
      typography: {
        DEFAULT: {
          css: {
            // post body images; keep in sync with published post styles
            img: {
              display: "block",
              marginInline: "auto",
              maxHeight: "60vh",
              height: "auto",
              objectFit: "contain",
            },
            "img.size-s": { maxWidth: "33%", maxHeight: "30vh" },
            "img.size-m": { maxWidth: "50%", maxHeight: "45vh" },
            "img.size-l": { maxWidth: "75%", maxHeight: "60vh" },
          },
        },
      },
    },
  },
  plugins: [typography],
} satisfies Config;
